//! Shared light / dark palette for flyout, chart, toasts, and themed dialogs.
use std::cell::Cell;

use windows::Win32::Foundation::COLORREF;

thread_local! {
    static LIGHT: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub light: bool,
    pub bg: u32,
    pub cascade_bg: u32,
    pub hover: u32,
    pub selected: u32,
    pub border: u32,
    pub divider: u32,
    pub edit_bg: u32,
    pub drag_hole: u32,
    pub drag_float: u32,
    pub button: u32,
    pub text: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub icon: u32,
    pub icon_muted: u32,
    pub plot_bg: u32,
}

pub fn set_light(light: bool) {
    LIGHT.with(|c| c.set(light));
}

pub fn is_light() -> bool {
    LIGHT.with(|c| c.get())
}

pub fn get() -> Palette {
    if is_light() {
        light()
    } else {
        dark()
    }
}

pub fn color(rgb: u32) -> COLORREF {
    COLORREF(rgb)
}

/// UI chrome accent (footer actions, settings values, title bolt, selection).
/// Mint on dark; near-black on light so mint never washes out on white.
pub fn chrome_accent_rgb() -> [u8; 3] {
    if is_light() {
        [0x1a, 0x1a, 0x1a]
    } else {
        [0x77, 0xDD, 0xAA]
    }
}

pub fn chrome_accent() -> COLORREF {
    let [r, g, b] = chrome_accent_rgb();
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

fn dark() -> Palette {
    Palette {
        light: false,
        bg: 0x00_1a_1a_1a,
        cascade_bg: 0x00_22_22_22,
        hover: 0x00_2c_2c_2c,
        selected: 0x00_26_26_26,
        border: 0x00_3a_3a_3a,
        divider: 0x00_2e_2e_2e,
        edit_bg: 0x00_22_22_22,
        drag_hole: 0x00_12_12_12,
        drag_float: 0x00_3a_3a_3a,
        button: 0x00_24_24_24,
        text: 0x00_ff_ff_ff,
        text_secondary: 0x00_bb_bb_bb,
        text_muted: 0x00_88_88_88,
        icon: 0x00_dd_dd_dd,
        icon_muted: 0x00_88_88_88,
        plot_bg: 0x00_1a_1a_1a,
    }
}

fn light() -> Palette {
    Palette {
        light: true,
        bg: 0x00_f5_f5_f5,
        cascade_bg: 0x00_ee_ee_ee,
        hover: 0x00_e4_e4_e4,
        selected: 0x00_e8_f5_ef,
        border: 0x00_cc_cc_cc,
        divider: 0x00_d6_d6_d6,
        edit_bg: 0x00_ff_ff_ff,
        drag_hole: 0x00_e0_e0_e0,
        drag_float: 0x00_ff_ff_ff,
        button: 0x00_ea_ea_ea,
        text: 0x00_1a_1a_1a,
        text_secondary: 0x00_55_55_55,
        text_muted: 0x00_77_77_77,
        icon: 0x00_33_33_33,
        icon_muted: 0x00_88_88_88,
        plot_bg: 0x00_f5_f5_f5,
    }
}
