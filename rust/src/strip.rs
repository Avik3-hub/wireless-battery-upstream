use std::ffi::c_void;
use std::slice;

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::w;

use wireless_battery::device::DeviceStatus;

pub const CAPACITY: usize = 5;

/// Live drag feedback: floating chip follows the cursor while others leave a gap.
pub struct DragPaint {
    pub key: String,
    pub cursor_x: i32,
    pub grab_dx: i32,
    pub phase: u32,
}

pub fn scaled(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}

pub fn label(reading: &DeviceStatus) -> String {
    if reading.percent >= 0 {
        format!("{}%", reading.percent)
    } else {
        reading.level_text.clone()
    }
}

pub fn cell_width(reading: &DeviceStatus, dpi: i32) -> i32 {
    let extra = if reading.percent == 100 { 6 } else if reading.percent < 0 { 26 } else { 0 };
    scaled(66 + if reading.charging { 10 } else { 0 } + extra, dpi)
}

pub fn color(reading: &DeviceStatus) -> [u8; 3] {
    if reading.asleep || !reading.connected {
        [155, 155, 155]
    } else if reading.charging {
        [111, 224, 140]
    } else if (0..=25).contains(&reading.percent) {
        [255, 112, 112]
    } else {
        [255, 255, 255]
    }
}

pub fn render(window: HWND, size: SIZE, dpi: i32, readings: &[DeviceStatus], drag: Option<&DragPaint>) -> bool {
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut data: *mut c_void = std::ptr::null_mut();
        let result = if let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut data, None, 0) {
            let previous = SelectObject(memory, bitmap.into());
            let _ = PatBlt(memory, 0, 0, size.cx, size.cy, BLACKNESS);
            let icon = CreateFontW(-scaled(16, dpi), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe MDL2 Assets"));
            let text = CreateFontW(-scaled(12, dpi), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
            let previous_font = SelectObject(memory, icon.into());
            SetBkMode(memory, TRANSPARENT);
            SetTextColor(memory, COLORREF(0x00ff_ffff));

            let drag_key = drag.map(|d| d.key.as_str());
            let mut boundaries = Vec::new();
            let mut left = 0;
            let mut floating: Option<(&DeviceStatus, i32)> = None;

            for (index, reading) in readings.iter().take(CAPACITY).enumerate() {
                let width = cell_width(reading, dpi);
                if drag_key == Some(reading.key.as_str()) {
                    // Leave a soft gap; the chip is drawn later under the cursor.
                    draw_gap(memory, left, width, size.cy, dpi);
                    floating = Some((reading, width));
                    left += width;
                    boundaries.push((left as usize, [40, 40, 40]));
                    continue;
                }
                let phase = drag.map(|d| d.phase);
                let offset = phase.map_or(0, |phase| if (phase as usize + index) % 2 == 0 { scaled(1, dpi) } else { -scaled(1, dpi) });
                draw_device(memory, icon, text, reading, left, offset, size.cy, dpi);
                left += width;
                boundaries.push((left as usize, color(reading)));
            }

            let _ = GdiFlush();
            let pixels = slice::from_raw_parts_mut(data.cast::<u32>(), (size.cx * size.cy) as usize);
            for row in pixels.chunks_exact_mut(size.cx as usize) {
                let mut start = 0;
                for &(end, tint) in &boundaries {
                    let end = end.min(row.len());
                    for pixel in &mut row[start..end] {
                        *pixel = premultiplied((*pixel & 255) as u8, tint);
                    }
                    start = end;
                }
                row[start..].fill(0x0100_0000);
                let tail = row.len().saturating_sub(scaled(4, dpi) as usize);
                row[tail..].fill(0);
            }

            if let (Some(drag), Some((reading, width))) = (drag, floating) {
                let lift = scaled(5, dpi);
                let float_x = (drag.cursor_x - drag.grab_dx).clamp(0, (size.cx - width).max(0));
                blit_floating_chip(memory, pixels, size, dpi, reading, float_x, lift, width, icon, text);
            }

            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let origin = POINT::default();
            let drawn = pixels.iter().any(|pixel| pixel >> 24 > 1);
            let shown = drawn && UpdateLayeredWindow(window, Some(screen), None, Some(&size), Some(memory), Some(&origin), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok();
            let _ = SelectObject(memory, previous_font);
            let _ = DeleteObject(icon.into());
            let _ = DeleteObject(text.into());
            let _ = SelectObject(memory, previous);
            let _ = DeleteObject(bitmap.into());
            shown
        } else {
            false
        };
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        result
    }
}

unsafe fn draw_device(hdc: HDC, icon: HFONT, text: HFONT, reading: &DeviceStatus, left: i32, offset: i32, height: i32, dpi: i32) {
    unsafe {
        let s = |value| scaled(value, dpi);
        let _ = SelectObject(hdc, icon.into());
        let mut glyph = [0; 2];
        let glyph = reading.kind.glyph().encode_utf16(&mut glyph);
        let _ = TextOutW(hdc, left + s(3), (height - s(16)) / 2 + offset, glyph);
        if reading.charging {
            let bolt_x = left + s(23);
            let bolt_y = (height - s(10)) / 2 + offset;
            let points = [(3, 0), (0, 5), (3, 5), (1, 10), (7, 4), (4, 4), (6, 0)]
                .map(|(x, y)| POINT { x: bolt_x + s(x), y: bolt_y + s(y) });
            let brush = SelectObject(hdc, GetStockObject(WHITE_BRUSH));
            let pen = SelectObject(hdc, GetStockObject(NULL_PEN));
            let _ = Polygon(hdc, &points);
            let _ = SelectObject(hdc, pen);
            let _ = SelectObject(hdc, brush);
        }
        let _ = SelectObject(hdc, text.into());
        let value: Vec<u16> = label(reading).encode_utf16().collect();
        let label_x = if reading.charging { 33 } else { 23 };
        let _ = TextOutW(hdc, left + s(label_x), (height - s(14)) / 2 + offset, &value);
    }
}

unsafe fn draw_gap(hdc: HDC, left: i32, width: i32, height: i32, dpi: i32) {
    unsafe {
        // Dim pill so the empty slot is visible while dragging.
        let pad = scaled(4, dpi);
        let top = scaled(6, dpi);
        let brush = CreateSolidBrush(COLORREF(0x00_28_28_28));
        let previous = SelectObject(hdc, brush.into());
        let pen = SelectObject(hdc, GetStockObject(NULL_PEN));
        let _ = RoundRect(hdc, left + pad, top, left + width - pad, height - top, scaled(8, dpi), scaled(8, dpi));
        let _ = SelectObject(hdc, pen);
        let _ = SelectObject(hdc, previous);
        let _ = DeleteObject(brush.into());
    }
}

unsafe fn blit_floating_chip(
    hdc: HDC,
    pixels: &mut [u32],
    size: SIZE,
    dpi: i32,
    reading: &DeviceStatus,
    float_x: i32,
    lift: i32,
    width: i32,
    icon: HFONT,
    text: HFONT,
) {
    unsafe {
        let chip_h = size.cy;
        let chip_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -chip_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let chip_dc = CreateCompatibleDC(Some(hdc));
        let mut chip_data: *mut c_void = std::ptr::null_mut();
        let Ok(chip_bmp) = CreateDIBSection(Some(chip_dc), &chip_info, DIB_RGB_COLORS, &mut chip_data, None, 0) else {
            let _ = DeleteDC(chip_dc);
            return;
        };
        let prev = SelectObject(chip_dc, chip_bmp.into());
        let _ = PatBlt(chip_dc, 0, 0, width, chip_h, BLACKNESS);
        SetBkMode(chip_dc, TRANSPARENT);
        SetTextColor(chip_dc, COLORREF(0x00ff_ffff));
        // Lift the glyph inside the chip so it reads as “picked up”.
        draw_device(chip_dc, icon, text, reading, 0, -lift / 2, chip_h, dpi);
        let _ = GdiFlush();

        let tint = color(reading);
        let chip_pixels = slice::from_raw_parts_mut(chip_data.cast::<u32>(), (width * chip_h) as usize);
        for pixel in chip_pixels.iter_mut() {
            let coverage = (*pixel & 255) as u8;
            // Slightly stronger alpha so the floating chip stands out.
            let boosted = coverage.saturating_add(coverage / 3).min(255);
            *pixel = premultiplied(boosted, tint);
        }
        // Soft shadow under the chip: darken destination pixels below the float.
        let shadow_y = (lift / 2).max(1);
        for y in 0..chip_h {
            let dest_y = y + shadow_y;
            if dest_y < 0 || dest_y >= size.cy { continue }
            for x in 0..width {
                let dest_x = float_x + x;
                if dest_x < 0 || dest_x >= size.cx { continue }
                let src = chip_pixels[(y * width + x) as usize];
                if src >> 24 <= 1 { continue }
                let di = (dest_y * size.cx + dest_x) as usize;
                if di < pixels.len() {
                    let dest = pixels[di];
                    let da = dest >> 24;
                    pixels[di] = ((da * 5 / 8) << 24)
                        | (((dest >> 16) & 255) * 5 / 8) << 16
                        | (((dest >> 8) & 255) * 5 / 8) << 8
                        | ((dest & 255) * 5 / 8);
                }
            }
        }
        // Overwrite with the floating chip (lifted up).
        for y in 0..chip_h {
            let dest_y = y - lift / 2;
            if dest_y < 0 || dest_y >= size.cy { continue }
            for x in 0..width {
                let dest_x = float_x + x;
                if dest_x < 0 || dest_x >= size.cx { continue }
                let src = chip_pixels[(y * width + x) as usize];
                if src >> 24 <= 1 { continue }
                let di = (dest_y * size.cx + dest_x) as usize;
                if di < pixels.len() {
                    pixels[di] = src;
                }
            }
        }

        let _ = SelectObject(chip_dc, prev);
        let _ = DeleteObject(chip_bmp.into());
        let _ = DeleteDC(chip_dc);
    }
}

fn premultiplied(alpha: u8, [red, green, blue]: [u8; 3]) -> u32 {
    let a = u32::from(alpha);
    let scale = |channel: u8| u32::from(channel) * a / 255;
    // Windows ignores mouse input over fully transparent pixels in a layered window.
    (a.max(1) << 24) | (scale(red) << 16) | (scale(green) << 8) | scale(blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_charging_green_and_low_battery_red() {
        let mut reading = DeviceStatus { percent: 25, ..Default::default() };
        assert_eq!(color(&reading), [255, 112, 112]);
        let width = cell_width(&reading, 96);
        reading.charging = true;
        assert_eq!(color(&reading), [111, 224, 140]);
        assert_eq!(cell_width(&reading, 96), width + 10);
        assert_eq!(premultiplied(0, color(&reading)), 0x0100_0000);
    }
}
