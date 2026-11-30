//! Tintable SVG icon masks (pre-rasterized `*.alpha`) drawn via GDI AlphaBlend.
//!
//! Each `.alpha` is little-endian `u32 width`, `u32 height`, then raw 8-bit coverage
//! (white-on-transparent SVG raster). Call sites pick a COLORREF tint at draw time.

use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::{
    AlphaBlend, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject, HDC,
};
use windows::Win32::Graphics::Gdi::BLENDFUNCTION;

use crate::device::DeviceKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Mouse,
    Keyboard,
    Headset,
    Earbuds,
    Speaker,
    Gamepad,
    Phone,
    Microphone,
    Monitor,
    Battery,
    BatteryLow,
    BatteryFull,
    Battery75,
    Battery50,
    Battery25,
    Bolt,
    Pen,
    Eye,
    EyeOff,
    Close,
    Refresh,
    Plus,
    Settings,
    Check,
    ChevronDown,
    ChevronRight,
    Drag,
    Warning,
    Info,
    History,
    Chart,
    Download,
    PinOn,
    PinOff,
    NotificationOn,
    NotificationOff,
}

impl Icon {
    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Mouse => include_bytes!("../res/icons/mouse.alpha"),
            Icon::Keyboard => include_bytes!("../res/icons/keyboard.alpha"),
            Icon::Headset => include_bytes!("../res/icons/headset.alpha"),
            Icon::Earbuds => include_bytes!("../res/icons/earbuds.alpha"),
            Icon::Speaker => include_bytes!("../res/icons/speaker.alpha"),
            Icon::Gamepad => include_bytes!("../res/icons/gamepad.alpha"),
            Icon::Phone => include_bytes!("../res/icons/phone.alpha"),
            Icon::Microphone => include_bytes!("../res/icons/microphone.alpha"),
            Icon::Monitor => include_bytes!("../res/icons/monitor.alpha"),
            Icon::Battery => include_bytes!("../res/icons/battery.alpha"),
            Icon::BatteryLow => include_bytes!("../res/icons/battery-low.alpha"),
            Icon::BatteryFull => include_bytes!("../res/icons/battery-full.alpha"),
            Icon::Battery75 => include_bytes!("../res/icons/battery-75.alpha"),
            Icon::Battery50 => include_bytes!("../res/icons/battery-50.alpha"),
            Icon::Battery25 => include_bytes!("../res/icons/battery-25.alpha"),
            Icon::Bolt => include_bytes!("../res/icons/bolt.alpha"),
            Icon::Pen => include_bytes!("../res/icons/pen.alpha"),
            Icon::Eye => include_bytes!("../res/icons/eye.alpha"),
            Icon::EyeOff => include_bytes!("../res/icons/eye-off.alpha"),
            Icon::Close => include_bytes!("../res/icons/close.alpha"),
            Icon::Refresh => include_bytes!("../res/icons/refresh.alpha"),
            Icon::Plus => include_bytes!("../res/icons/plus.alpha"),
            Icon::Settings => include_bytes!("../res/icons/settings.alpha"),
            Icon::Check => include_bytes!("../res/icons/check.alpha"),
            Icon::ChevronDown => include_bytes!("../res/icons/chevron-down.alpha"),
            Icon::ChevronRight => include_bytes!("../res/icons/chevron-right.alpha"),
            Icon::Drag => include_bytes!("../res/icons/drag.alpha"),
            Icon::Warning => include_bytes!("../res/icons/warning.alpha"),
            Icon::Info => include_bytes!("../res/icons/info.alpha"),
            Icon::History => include_bytes!("../res/icons/history.alpha"),
            Icon::Chart => include_bytes!("../res/icons/chart.alpha"),
            Icon::Download => include_bytes!("../res/icons/download.alpha"),
            Icon::PinOn => include_bytes!("../res/icons/pin-on.alpha"),
            Icon::PinOff => include_bytes!("../res/icons/pin-off.alpha"),
            Icon::NotificationOn => include_bytes!("../res/icons/notification-on.alpha"),
            Icon::NotificationOff => include_bytes!("../res/icons/notification-off.alpha"),
        }
    }
}

impl DeviceKind {
    /// SVG silhouette for this device kind (earbuds get their own glyph).
    pub fn icon(self) -> Icon {
        match self {
            DeviceKind::Mouse => Icon::Mouse,
            DeviceKind::Keyboard => Icon::Keyboard,
            DeviceKind::Headset => Icon::Headset,
            DeviceKind::Earbuds => Icon::Earbuds,
            DeviceKind::Speaker => Icon::Speaker,
            DeviceKind::Gamepad => Icon::Gamepad,
            DeviceKind::Phone => Icon::Phone,
            DeviceKind::Microphone => Icon::Microphone,
            DeviceKind::Other => Icon::Monitor,
        }
    }
}

/// Draw a tinted icon into `hdc` at `(x, y)` sized to `size`×`size` CSS pixels.
pub fn draw(hdc: HDC, icon: Icon, x: i32, y: i32, size: i32, color: COLORREF) {
    if size <= 0 {
        return;
    }
    let raw = icon.bytes();
    if raw.len() < 8 {
        return;
    }
    let width = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as i32;
    let height = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as i32;
    if width <= 0 || height <= 0 {
        return;
    }
    let alpha = &raw[8..];
    let expected = (width as usize).saturating_mul(height as usize);
    if alpha.len() < expected {
        return;
    }

    let cr = color.0;
    let red = (cr & 0xff) as u8;
    let green = ((cr >> 8) & 0xff) as u8;
    let blue = ((cr >> 16) & 0xff) as u8;

    unsafe {
        let mem = CreateCompatibleDC(Some(hdc));
        if mem.is_invalid() {
            return;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(mem);
            return;
        };
        if bits.is_null() {
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(mem);
            return;
        }

        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), expected);
        for (i, &a) in alpha.iter().take(expected).enumerate() {
            if a == 0 {
                pixels[i] = 0;
                continue;
            }
            // Premultiplied BGRA for AlphaBlend (AC_SRC_OVER + AC_SRC_ALPHA).
            let r = (u16::from(red) * u16::from(a) / 255) as u32;
            let g = (u16::from(green) * u16::from(a) / 255) as u32;
            let b = (u16::from(blue) * u16::from(a) / 255) as u32;
            pixels[i] = (u32::from(a) << 24) | (r << 16) | (g << 8) | b;
        }

        let previous = SelectObject(mem, bitmap.into());
        let blend = BLENDFUNCTION {
            BlendOp: 0, // AC_SRC_OVER
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1, // AC_SRC_ALPHA
        };
        let _ = AlphaBlend(hdc, x, y, size, size, mem, 0, 0, width, height, blend);
        let _ = SelectObject(mem, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(mem);
    }
}
