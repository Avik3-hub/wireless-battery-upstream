use std::ffi::c_void;
use std::slice;

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::w;

use wireless_battery::device::DeviceStatus;

pub const CAPACITY: usize = 5;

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

pub fn render(window: HWND, size: SIZE, dpi: i32, readings: &[DeviceStatus], jiggle_phase: Option<u32>) -> bool {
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
            // Draw glyphs into a black mask, then use their grayscale coverage as alpha.
            let mut boundaries = Vec::new();
            let mut left = 0;
            for (index, reading) in readings.iter().take(CAPACITY).enumerate() {
                let s = |value| scaled(value, dpi);
                let offset = jiggle_phase.map_or(0, |phase| if (phase as usize + index) % 2 == 0 { s(1) } else { -s(1) });
                let _ = SelectObject(memory, icon.into());
                let mut glyph = [0; 2];
                let glyph = reading.kind.glyph().encode_utf16(&mut glyph);
                let _ = TextOutW(memory, left + s(3), (size.cy - s(16)) / 2 + offset, glyph);
                if reading.charging {
                    let bolt_x = left + s(23);
                    let bolt_y = (size.cy - s(10)) / 2 + offset;
                    let points = [(3, 0), (0, 5), (3, 5), (1, 10), (7, 4), (4, 4), (6, 0)]
                        .map(|(x, y)| POINT { x: bolt_x + s(x), y: bolt_y + s(y) });
                    let brush = SelectObject(memory, GetStockObject(WHITE_BRUSH));
                    let pen = SelectObject(memory, GetStockObject(NULL_PEN));
                    let _ = Polygon(memory, &points);
                    let _ = SelectObject(memory, pen);
                    let _ = SelectObject(memory, brush);
                }
                let _ = SelectObject(memory, text.into());
                let value: Vec<u16> = label(reading).encode_utf16().collect();
                let label_x = if reading.charging { 33 } else { 23 };
                let _ = TextOutW(memory, left + s(label_x), (size.cy - s(14)) / 2 + offset, &value);
                left += cell_width(reading, dpi);
                boundaries.push((left as usize, color(reading)));
            }
            let _ = GdiFlush();
            let pixels = slice::from_raw_parts_mut(data.cast::<u32>(), (size.cx * size.cy) as usize);
            for row in pixels.chunks_exact_mut(size.cx as usize) {
                let mut start = 0;
                for &(end, tint) in &boundaries {
                    for pixel in &mut row[start..end] {
                        *pixel = premultiplied((*pixel & 255) as u8, tint);
                    }
                    start = end;
                }
                row[start..].fill(0x0100_0000);
                let tail = row.len() - scaled(4, dpi) as usize;
                row[tail..].fill(0);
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
