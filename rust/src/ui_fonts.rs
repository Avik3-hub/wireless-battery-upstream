//! Process-private UI fonts (Inter) + icon font.
//!
//! Inter is loaded with [`AddFontMemResourceEx`] (no user install).
//! Icons use **Segoe MDL2 Assets** (system) until the embedded Font Awesome subset is
//! proven stable end-to-end — FA PUA codepoints against a fallback face produce tofu boxes.
//! The FA subset remains embedded for licensing / a future switch (`fa-solid-subset.ttf`).

use std::sync::OnceLock;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{
    AddFontMemResourceEx, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
    FONT_QUALITY, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::core::w;

const INTER_REGULAR: &[u8] = include_bytes!("../res/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../res/fonts/Inter-SemiBold.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../res/fonts/Inter-Bold.ttf");
// Kept embedded (license + future FA path). Not selected for GDI draw until face+glyph
// verification is wired through every call site without FA/MDL2 codepoint mismatch.
const _FA_SOLID: &[u8] = include_bytes!("../res/fonts/fa-solid-subset.ttf");

/// Process-private font handles from AddFontMemResourceEx (never shared across processes).
struct FontHandles(#[allow(dead_code)] Vec<HANDLE>);
// SAFETY: handles are process-owned and only used on the UI thread after init.
unsafe impl Send for FontHandles {}
unsafe impl Sync for FontHandles {}

static LOADED: OnceLock<FontHandles> = OnceLock::new();

/// Register bundled fonts for this process. Safe to call repeatedly.
pub fn init() {
    LOADED.get_or_init(|| {
        let mut handles = Vec::with_capacity(3);
        for bytes in [INTER_REGULAR, INTER_SEMIBOLD, INTER_BOLD] {
            let mut count = 0u32;
            let handle = unsafe {
                AddFontMemResourceEx(bytes.as_ptr().cast(), bytes.len() as u32, None, &mut count)
            };
            if !handle.is_invalid() && count > 0 {
                handles.push(handle);
            }
        }
        // Register FA privately so a later switch can CreateFont("Font Awesome 6 Free Solid").
        let mut count = 0u32;
        let handle = unsafe {
            AddFontMemResourceEx(_FA_SOLID.as_ptr().cast(), _FA_SOLID.len() as u32, None, &mut count)
        };
        if !handle.is_invalid() && count > 0 {
            handles.push(handle);
        }
        FontHandles(handles)
    });
}

fn ensure() {
    init();
}

/// Inter UI text. `height` is the negative lfHeight CreateFont convention (e.g. `-13`).
pub fn ui(height: i32, weight: i32) -> HFONT {
    ui_quality(height, weight, CLEARTYPE_QUALITY)
}

/// Inter UI text with an explicit GDI quality flag (strip uses antialiased).
pub fn ui_quality(height: i32, weight: i32, quality: FONT_QUALITY) -> HFONT {
    ensure();
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            quality,
            0,
            w!("Inter"),
        )
    }
}

pub fn ui_regular(height: i32) -> HFONT {
    ui(height, FW_NORMAL.0 as i32)
}

pub fn ui_semibold(height: i32) -> HFONT {
    ui(height, FW_SEMIBOLD.0 as i32)
}

pub fn ui_bold(height: i32) -> HFONT {
    ui(height, FW_BOLD.0 as i32)
}

/// Segoe MDL2 Assets — system icon font; never shows FA tofu boxes.
pub fn icons(height: i32) -> HFONT {
    icons_quality(height, CLEARTYPE_QUALITY)
}

pub fn icons_quality(height: i32, quality: FONT_QUALITY) -> HFONT {
    ensure();
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            quality,
            0,
            w!("Segoe MDL2 Assets"),
        )
    }
}

// Segoe MDL2 Assets codepoints (match the previous working draw path).
pub const WIFI: char = '\u{E701}';
pub const MOUSE: char = '\u{E962}';
pub const KEYBOARD: char = '\u{E765}';
pub const HEADSET: char = '\u{E7F6}';
pub const HEADPHONES: char = '\u{E7F6}';
pub const PENCIL: char = '\u{E70F}';
pub const PEN: char = '\u{E70F}';
pub const EYE: char = '\u{E7B3}';
pub const EYE_SLASH: char = '\u{ED1A}';
pub const PIN: char = '\u{E718}';
pub const PIN_FILL: char = '\u{E840}';
pub const XMARK: char = '\u{E8BB}';
pub const PLUS: char = '\u{E710}';
pub const GEAR: char = '\u{E713}';
pub const ROTATE: char = '\u{E72C}';
pub const CHECK: char = '\u{E73E}';
pub const GAMEPAD: char = '\u{E7FC}';
pub const MOBILE: char = '\u{E8EA}';
pub const MICROPHONE: char = '\u{E720}';
pub const VOLUME: char = '\u{E7F5}';
pub const CHEVRON_DOWN: char = '\u{E70D}';
pub const CHEVRON_UP: char = '\u{E70E}';
pub const CUBE: char = '\u{E83F}';
