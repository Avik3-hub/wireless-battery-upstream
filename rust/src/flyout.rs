//! Tray/taskbar flyout (left or right click): mockup chrome, device rows, Settings cascade.
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_ENABLED, DWMNCRENDERINGPOLICY, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, w};

use wireless_battery::device::DeviceStatus;
use wireless_battery::i18n::{tr, trf};
use wireless_battery::icons::{self, Icon};
use wireless_battery::ui_fonts;
use wireless_battery::util::wide;

use crate::{chart, dpi, estimate, history, preferences::DisplayPlacement, setup, soft_shadow, strip};

const CLASS: PCWSTR = w!("WirelessBatteryFlyout");
const SETTINGS_CLASS: PCWSTR = w!("WirelessBatteryFlyoutSettings");
const MONITORS_CLASS: PCWSTR = w!("WirelessBatteryFlyoutMonitors");
const LANGUAGES_CLASS: PCWSTR = w!("WirelessBatteryFlyoutLanguages");
const SETUP_DIALOG_CLASS: PCWSTR = w!("WirelessBatterySetupDialog");
const SETUP_PROGRESS_CLASS: PCWSTR = w!("WirelessBatterySetupProgress");
const SETUP_PERCENT_CLASS: PCWSTR = w!("WirelessBatterySetupPercent");
const WM_SETUP_PROGRESS: u32 = WM_APP + 50;
const WM_SETUP_DONE: u32 = WM_APP + 51;
const SETUP_EDIT_ID: isize = 2001;
const DIALOG_BTN_H: i32 = 32;
const DIALOG_BTN_W: i32 = 88;
const ROW: i32 = 62;
const ACTION: i32 = 42;
const HEADER: i32 = 46;
const FOOTER: i32 = 46;
const PAD: i32 = 12;
const MIN_WIDTH: i32 = 320;
const ICON_COL: i32 = 28;
/// Drawn battery glyph (right-aligned action cluster).
const BATTERY_SIZE: i32 = 23;
const EYE_SIZE: i32 = 16;
/// Equal gap between pencil · eye · battery in the right-aligned action cluster.
const EYE_GAP: i32 = 8;
/// Footer: space between SVG glyph and label (icon is 16px).
const ICON_TEXT_GAP: i32 = 8;
/// Footer: left inset before the SVG glyph inside a segment.
const FOOTER_ICON_LEFT: i32 = 10;
const CORNER: i32 = 14;
const SETTINGS_WIDTH: i32 = 280;
/// Minimum equal width for each Left / Right / Off place cell (logical px).
const PLACE_CELL_W: i32 = 56;
/// Reserved width for the "Display N" label column (before the three place cells).
const PLACE_LABEL_MIN: i32 = 88;
/// Trailing inset after the Off column.
const PLACE_RIGHT_PAD: i32 = 6;
/// Gap between place label and ✓ inside a cell.
const PLACE_CHECK_GAP: i32 = 4;
/// Optical ink width of ✓ (glyph advance is wider than the visible mark).
const PLACE_CHECK_W: i32 = 9;
/// Gap between flyout ↔ settings ↔ monitors so each window's drop shadow can show.
const CASCADE_GAP: i32 = 4;
const OUTSIDE_TIMER: usize = 1;
const SETTINGS_HOVER_TIMER: usize = 2;
const SETTINGS_CLOSE_TIMER: usize = 3;
const MONITORS_HOVER_TIMER: usize = 4;
const LANGUAGES_HOVER_TIMER: usize = 5;
const SETTINGS_HOVER_MS: u32 = 160;
const SETTINGS_CLOSE_MS: u32 = 220;
/// Soft feather radius (logical px) for elevated cards.
const SHADOW_FEATHER: i32 = soft_shadow::FEATHER_LOGICAL;
const MINT: [u8; 3] = [0x77, 0xDD, 0xAA];
/// Slightly deeper mint for the 75% tier — still vivid, same family as healthy %.
const MINT_DEEP: [u8; 3] = [0x5C, 0xD0, 0x98];
/// Saturated warm amber for the 50% tier (not pastel).
const AMBER: [u8; 3] = [0xFF, 0xA8, 0x1F];
const CORAL: [u8; 3] = [0xFF, 0x6B, 0x6B];
const CHARGING_RGB: [u8; 3] = [0x6F, 0xE0, 0x8C];
const EDIT_ID: isize = 1001;
const WM_EDIT_SAVE: u32 = WM_APP + 40;
const WM_EDIT_CANCEL: u32 = WM_APP + 41;
const DRAG_THRESHOLD: i32 = 6;

#[derive(Clone, PartialEq, Eq)]
pub enum Action {
    Refresh,
    SetupDevice,
    CycleLowBattery,
    ToggleStartup,
    ToggleLight,
    ToggleWidget,
    /// Per-monitor strip placement (Left / Right / Off).
    SetMonitorPlacement { index: u16, place: DisplayPlacement },
    /// Settings → Language side list (index into [`wireless_battery::i18n::language_menu_choices`]).
    SetLanguage { index: u16 },
    /// Toggle taskbar-strip visibility for this device key (persisted in preferences.hidden).
    ToggleVisibility(String),
    /// Persist a custom display name (empty string clears the override).
    RenameDevice { key: String, name: String },
    /// Replace preferences.order after a flyout drag-reorder (top = leftmost strip).
    Reorder(Vec<String>),
    /// Copy the diagnostic device report to the clipboard.
    CopyDeviceReport,
    /// Manual update check, or install when a release is already queued.
    CheckUpdates,
    Exit,
}

#[derive(Clone)]
pub struct MonitorChoice {
    pub id: String,
    pub label: String,
    pub placement: DisplayPlacement,
    pub connected: bool,
}

#[derive(Clone)]
pub struct SettingsState {
    pub widget: bool,
    pub startup: bool,
    pub light: bool,
    /// Saved language choice: `"auto"` or a language code.
    pub language: String,
    pub monitors: Vec<MonitorChoice>,
    /// Open cascades to the right of the parent (strip is on the left of its monitor).
    pub cascade_open_right: bool,
    /// True when an update is ready to install (label → "Install update").
    pub update_ready: bool,
    /// Background job running — grays Copy / Check updates.
    pub busy: bool,
}

#[derive(Clone)]
struct RowHit {
    top: i32,
    bottom: i32,
    /// Horizontal bounds (footer segments / header buttons). Full width when right <= 0.
    left: i32,
    right: i32,
    action: Option<Action>,
    device_key: Option<String>,
    /// Hit target for the strip-visibility eye (or ✗ cancel while renaming).
    eye: Option<RECT>,
    /// Hit target for pencil / ✓ save while renaming.
    pencil: Option<RECT>,
    /// Header close / pin (handled without Action enum).
    chrome: Option<ChromeHit>,
    hoverable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChromeHit {
    Close,
    Pin,
}

struct EditState {
    key: String,
    hwnd: HWND,
    font: HFONT,
}

struct RowDrag {
    key: String,
    origin: POINT,
    cursor: POINT,
    started: Instant,
    /// None until movement threshold — then live reorder is active.
    active: bool,
    /// Cursor Y − row top at press; keeps the grab point under the pointer while floating.
    grab_offset_y: i32,
}

#[derive(Clone)]
struct ChartHit {
    rect: RECT,
    key: String,
    tip: String,
}

/// Hover tip for a flyout hit rect (eye, pencil, ✓/✗, chrome).
#[derive(Clone)]
struct TipHit {
    rect: RECT,
    tip: String,
}

#[derive(Clone)]
struct View {
    readings: Vec<DeviceStatus>,
    /// Preference `hidden` set (plus PC-battery opt-in key) — drives open/closed eye.
    hidden: BTreeSet<String>,
    low_battery: i32,
    settings: SettingsState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsItem {
    ShowWidgetOn,
    ToggleWidget,
    ToggleStartup,
    ToggleLight,
    ShowLanguage,
    CycleLowBattery,
    CopyDeviceReport,
    CheckUpdates,
    /// Quit the process (tray icon + strips).
    Exit,
    /// Grid cell: monitor row × Left / Right / Off.
    MonitorPlace { index: u16, place: DisplayPlacement },
    /// Side list: Automatic / language name.
    LanguagePick { index: u16 },
}

#[derive(Clone)]
struct SettingsHit {
    top: i32,
    bottom: i32,
    /// Horizontal bounds for grid cells; full width when right <= 0.
    left: i32,
    right: i32,
    item: SettingsItem,
    expandable: bool,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static SETTINGS_HWND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static MONITORS_HWND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static LANGUAGES_HWND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static DPI: Cell<i32> = const { Cell::new(96) };
    static HITS: Cell<Vec<RowHit>> = const { Cell::new(Vec::new()) };
    static SETTINGS_HITS: Cell<Vec<SettingsHit>> = const { Cell::new(Vec::new()) };
    static MONITOR_HITS: Cell<Vec<SettingsHit>> = const { Cell::new(Vec::new()) };
    static LANGUAGE_HITS: Cell<Vec<SettingsHit>> = const { Cell::new(Vec::new()) };
    static CHART_HITS: Cell<Vec<ChartHit>> = const { Cell::new(Vec::new()) };
    static ACTION_TX: Cell<Option<mpsc::Sender<Action>>> = const { Cell::new(None) };
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    static TIP: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static TIP_TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    static HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static SETTINGS_HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static MONITOR_HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static LANGUAGE_HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static SETTINGS_ARMED: Cell<bool> = const { Cell::new(false) };
    static SETTINGS_ROW_TOP: Cell<i32> = const { Cell::new(0) };
    static LANGUAGE_ROW_TOP: Cell<i32> = const { Cell::new(0) };
    static SETTINGS_EXPANDED: Cell<bool> = const { Cell::new(false) };
    static EDIT: RefCell<Option<EditState>> = const { RefCell::new(None) };
    static EDIT_PREV: Cell<isize> = const { Cell::new(0) };
    static EDIT_BRUSH: Cell<HBRUSH> = const { Cell::new(HBRUSH(std::ptr::null_mut())) };
    static ROW_DRAG: RefCell<Option<RowDrag>> = const { RefCell::new(None) };
    static INSERT_Y: Cell<i32> = const { Cell::new(-1) };
    static PINNED: Cell<bool> = const { Cell::new(false) };
}

fn s(v: i32) -> i32 { strip::scaled(v, DPI.get()) }

pub fn is_open() -> bool {
    let hwnd = WINDOW.get();
    !hwnd.is_invalid() && unsafe { IsWindow(Some(hwnd)).as_bool() }
}

fn settings_is_open() -> bool {
    let hwnd = SETTINGS_HWND.get();
    !hwnd.is_invalid() && unsafe { IsWindow(Some(hwnd)).as_bool() }
}

fn monitors_is_open() -> bool {
    let hwnd = MONITORS_HWND.get();
    !hwnd.is_invalid() && unsafe { IsWindow(Some(hwnd)).as_bool() }
}

fn languages_is_open() -> bool {
    let hwnd = LANGUAGES_HWND.get();
    !hwnd.is_invalid() && unsafe { IsWindow(Some(hwnd)).as_bool() }
}

fn cascade_is_open() -> bool {
    monitors_is_open() || languages_is_open()
}

fn destroy_tip() {
    let tip = TIP.get();
    if !tip.is_invalid() {
        unsafe { let _ = DestroyWindow(tip); }
        TIP.set(HWND(std::ptr::null_mut()));
    }
}

fn close_monitors_panel() {
    let hwnd = MONITORS_HWND.get();
    if !hwnd.is_invalid() {
        unsafe { let _ = DestroyWindow(hwnd); }
        MONITORS_HWND.set(HWND(std::ptr::null_mut()));
    }
    MONITOR_HOVER.set(usize::MAX);
    MONITOR_HITS.set(Vec::new());
    if !languages_is_open() {
        SETTINGS_EXPANDED.set(false);
    }
}

fn close_languages_panel() {
    let hwnd = LANGUAGES_HWND.get();
    if !hwnd.is_invalid() {
        unsafe { let _ = DestroyWindow(hwnd); }
        LANGUAGES_HWND.set(HWND(std::ptr::null_mut()));
    }
    LANGUAGE_HOVER.set(usize::MAX);
    LANGUAGE_HITS.set(Vec::new());
    if !monitors_is_open() {
        SETTINGS_EXPANDED.set(false);
    }
}

fn close_settings_panel() {
    close_monitors_panel();
    close_languages_panel();
    let hwnd = SETTINGS_HWND.get();
    if !hwnd.is_invalid() {
        unsafe {
            let _ = KillTimer(Some(hwnd), MONITORS_HOVER_TIMER);
            let _ = KillTimer(Some(hwnd), LANGUAGES_HOVER_TIMER);
            let _ = DestroyWindow(hwnd);
        }
        SETTINGS_HWND.set(HWND(std::ptr::null_mut()));
    }
    SETTINGS_HOVER.set(usize::MAX);
    SETTINGS_HITS.set(Vec::new());
    SETTINGS_ARMED.set(false);
    let parent = WINDOW.get();
    if !parent.is_invalid() {
        unsafe {
            let _ = KillTimer(Some(parent), SETTINGS_HOVER_TIMER);
            let _ = KillTimer(Some(parent), SETTINGS_CLOSE_TIMER);
            let _ = SetCapture(parent);
        }
    }
}

pub fn close() {
    let hwnd = WINDOW.get();
    if !hwnd.is_invalid() {
        destroy_edit(false);
        ROW_DRAG.with(|d| *d.borrow_mut() = None);
        INSERT_Y.set(-1);
        close_settings_panel();
        unsafe {
            let _ = KillTimer(Some(hwnd), OUTSIDE_TIMER);
            let _ = KillTimer(Some(hwnd), SETTINGS_HOVER_TIMER);
            let _ = KillTimer(Some(hwnd), SETTINGS_CLOSE_TIMER);
            if GetCapture() == hwnd { let _ = ReleaseCapture(); }
            destroy_tip();
            let _ = DestroyWindow(hwnd);
        }
        WINDOW.set(HWND(std::ptr::null_mut()));
        HOVER.set(usize::MAX);
        ACTION_TX.set(None);
        VIEW.with(|view| *view.borrow_mut() = None);
        CHART_HITS.set(Vec::new());
        HITS.set(Vec::new());
    }
}

pub fn toggle(
    owner: HWND,
    anchor: POINT,
    readings: &[DeviceStatus],
    hidden: &BTreeSet<String>,
    low_battery: i32,
    settings: SettingsState,
    actions: mpsc::Sender<Action>,
) {
    if is_open() {
        close();
        return;
    }
    open(owner, anchor, readings, hidden, low_battery, settings, actions);
}

fn open(
    owner: HWND,
    anchor: POINT,
    readings: &[DeviceStatus],
    hidden: &BTreeSet<String>,
    low_battery: i32,
    settings: SettingsState,
    actions: mpsc::Sender<Action>,
) {
    unsafe {
        let instance = GetModuleHandleW(None).ok();
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let brand = crate::app_icon::load();
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(flyout_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&class);
        let settings_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(settings_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: SETTINGS_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&settings_class);
        let monitors_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(monitors_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: MONITORS_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&monitors_class);
        let languages_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(languages_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: LANGUAGES_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&languages_class);
        // Strip anchor monitor — not the 0×0 controller HWND (wrong display on multi-mon).
        let dpi = dpi::effective_at_point(anchor);
        DPI.set(dpi);
        ACTION_TX.set(Some(actions));
        // Widget on the left → flyout opens rightward; on the right → leftward (tray side).
        let open_right = settings.cascade_open_right;
        VIEW.with(|view| {
            *view.borrow_mut() = Some(View {
                readings: readings.to_vec(),
                hidden: hidden.clone(),
                low_battery,
                settings,
            })
        });
        let client_h = content_height(readings.len());
        let client_w = content_width(anchor, readings);
        let width = client_w;
        let height = client_h;
        let (x, y) = place_on_monitor(anchor, width, height, open_right);
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS, None, WS_POPUP,
            x, y, width, height,
            Some(owner), None, instance.map(|h| h.into()), None,
        ) else { return };
        WINDOW.set(window);
        crate::app_icon::apply_to_window(window);
        apply_round_corners(window, width, height);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(window);
        let _ = SetCapture(window);
        let _ = SetTimer(Some(window), OUTSIDE_TIMER, 50, None);
        let _ = InvalidateRect(Some(window), None, false);
    }
}

fn content_height(device_count: usize) -> i32 {
    let devices = device_count.max(1) as i32;
    s(HEADER) + devices * s(ROW) + s(FOOTER)
}

fn strip_shown(hidden: &BTreeSet<String>, key: &str) -> bool {
    if key == "system:battery" {
        hidden.contains("system:battery-opt-in")
    } else {
        !hidden.contains(key)
    }
}

fn content_width(anchor: POINT, readings: &[DeviceStatus]) -> i32 {
    let area = work_area_at(anchor);
    let max_client = ((area.right - area.left) - 24).max(s(MIN_WIDTH));
    // Left pad + icon | name… pencil · eye · battery (equal gaps) + right pad
    let fixed = s(PAD) + s(ICON_COL)
        + s(EYE_GAP) // after left column rule
        + s(EYE_GAP) + s(EYE_SIZE) // pencil
        + s(EYE_GAP) + s(EYE_SIZE) // eye
        + s(EYE_GAP) + s(BATTERY_SIZE) + s(PAD);
    let footer_glyph = s(FOOTER_ICON_LEFT) + s(16) + s(ICON_TEXT_GAP);
    unsafe {
        let hdc = GetDC(None);
        // Match paint() fonts: title for device names, body for footer labels.
        let title = ui_fonts::ui_semibold(-s(15));
        let body = ui_fonts::ui_regular(-s(13));
        let _ = SelectObject(hdc, title.into());
        let mut device_longest = measure_text(hdc, "Wireless Battery");
        for reading in readings {
            // Small breathing room only — LOW chip uses name budget / ellipsis when present.
            device_longest = device_longest.max(measure_text(hdc, &reading.name) + s(8));
        }
        // Footer segments are painted side-by-side with unclipped glyphs; width must
        // cover the full label sum or mint text overlaps across segment dividers.
        let _ = SelectObject(hdc, body.into());
        let footer_labels = [
            tr("Refresh devices"),
            tr("Add wireless device"),
            tr("Settings"),
        ];
        let mut footer_need = 0;
        for label in &footer_labels {
            footer_need += measure_text(hdc, label) + footer_glyph + s(10);
        }
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        let _ = ReleaseDC(None, hdc);
        let device_need = fixed + device_longest;
        let want = device_need.max(footer_need).max(s(MIN_WIDTH));
        want.min(max_client).max(s(280))
    }
}

fn measure_text(hdc: HDC, text: &str) -> i32 {
    unsafe {
        let wide_text = wide(text);
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &wide_text, &mut size);
        size.cx
    }
}

/// Round corners via DWM and enable system drop shadow.
/// Avoid `SetWindowRgn` — it suppresses DWM/CS soft shadows on the popup.
fn apply_round_corners(window: HWND, _width: i32, _height: i32) {
    unsafe {
        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const DWM_WINDOW_CORNER_PREFERENCE as *const _,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let policy = DWMNCRP_ENABLED;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_NCRENDERING_POLICY,
            &policy as *const DWMNCRENDERINGPOLICY as *const _,
            std::mem::size_of::<DWMNCRENDERINGPOLICY>() as u32,
        );
        // Clear any prior region clip so the system shadow can show.
        let _ = SetWindowRgn(window, None, true);
    }
}

/// Start a standard caption drag (title-bar move) for borderless popups.
fn begin_caption_drag(window: HWND) {
    unsafe {
        let _ = ReleaseCapture();
        let _ = SendMessageW(window, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
    }
}

fn point_in_header(point: POINT) -> bool {
    point.y >= 0 && point.y < s(HEADER)
}

fn is_low(reading: &DeviceStatus, threshold: i32) -> bool {
    reading.connected
        && !reading.asleep
        && !reading.charging
        && reading.percent >= 0
        && reading.percent <= threshold.max(25)
}

fn percent_color(reading: &DeviceStatus, low: bool) -> [u8; 3] {
    if reading.asleep || !reading.connected {
        [155, 155, 155]
    } else if reading.charging {
        CHARGING_RGB
    } else if low {
        CORAL
    } else {
        battery_tier_color(reading.percent)
    }
}

/// Map live percent → discrete flyout battery glyph: 76–100 / 51–75 / 26–50 / 1–25.
fn battery_tier_icon(percent: i32) -> Icon {
    match percent {
        76..=100 => Icon::BatteryFull,
        51..=75 => Icon::Battery75,
        26..=50 => Icon::Battery50,
        _ => Icon::Battery25,
    }
}

fn battery_tier_color(percent: i32) -> [u8; 3] {
    match percent {
        76..=100 => MINT,
        51..=75 => MINT_DEEP,
        26..=50 => AMBER,
        _ => CORAL,
    }
}

fn status_line(reading: &DeviceStatus, low: bool) -> String {
    let hist = history::load(&reading.key);
    let eta = estimate::time_left_label(
        &hist,
        reading.percent,
        reading.charging || reading.full,
        reading.connected,
        reading.asleep,
    );
    if reading.charging || reading.full {
        return eta; // "Charging"
    }
    if !reading.connected && !reading.asleep {
        return eta; // "disconnected"
    }
    if reading.asleep {
        return eta;
    }
    let base = if low { tr("Low battery") } else { tr("On battery") };
    if eta == tr("Need more for runtime") {
        format!("{base} · {eta}")
    } else {
        format!("{base} · {eta}")
    }
}

fn icon_font(size: i32) -> HFONT {
    // Kept for call-site compatibility; drawing uses embedded SVG masks via `icons::draw`.
    ui_fonts::icons(-size)
}

fn fit_name(hdc: HDC, name: &str, max_w: i32) -> String {
    if max_w <= 0 {
        return String::new();
    }
    unsafe {
        let full = wide(name);
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &full, &mut size);
        if size.cx <= max_w {
            return name.to_owned();
        }
        let chars: Vec<char> = name.chars().collect();
        let mut lo = 0usize;
        let mut hi = chars.len();
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            let candidate = format!("{}…", chars[..mid].iter().collect::<String>());
            let text = wide(&candidate);
            let mut measured = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &text, &mut measured);
            if measured.cx <= max_w {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        if lo == 0 {
            "…".into()
        } else {
            format!("{}…", chars[..lo].iter().collect::<String>())
        }
    }
}

/// Work area of the monitor that contains `point` (not primary-only SPI_GETWORKAREA).
fn work_area_at(point: POINT) -> RECT {
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            return info.rcWork;
        }
        let mut area = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&mut area as *mut RECT).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        area
    }
}

/// Place a popup entirely inside the anchor monitor work area.
/// `open_right`: grow to the right of the strip (widget on left); otherwise grow left (tray side).
fn place_on_monitor(anchor: POINT, width: i32, height: i32, open_right: bool) -> (i32, i32) {
    let area = work_area_at(anchor);
    let margin = 8;
    let max_x = (area.right - margin - width).max(area.left + margin);
    let max_y = (area.bottom - margin - height).max(area.top + margin);
    let mut x = if open_right {
        anchor.x - s(40)
    } else {
        anchor.x - width + s(40)
    };
    let mut y = anchor.y - height - s(8);
    // Flip horizontally when the preferred side would leave the work area.
    if open_right && x + width > area.right - margin {
        x = anchor.x - width + s(40);
    } else if !open_right && x < area.left + margin {
        x = anchor.x - s(40);
    }
    x = x.clamp(area.left + margin, max_x);
    y = y.clamp(area.top + margin, max_y);
    (x, y)
}

/// Place a cascade beside `parent`. Prefer right when the strip is on the left (and vice versa).
/// Keep fully inside that monitor's work area — never spill off-screen.
fn place_beside(parent: RECT, width: i32, height: i32, align_y: i32, prefer_right: bool) -> (i32, i32) {
    let area = work_area_at(POINT {
        x: (parent.left + parent.right) / 2,
        y: (parent.top + parent.bottom) / 2,
    });
    let margin = 8;
    let gap = s(CASCADE_GAP);
    let max_x = (area.right - margin - width).max(area.left + margin);
    let max_y = (area.bottom - margin - height).max(area.top + margin);
    // Leave a real gap so CS_DROPSHADOW / elevation can separate panels (no 1px overlap).
    let left_of = parent.left - width - gap;
    let right_of = parent.right + gap;
    let mut x = if prefer_right { right_of } else { left_of };
    let fits = |candidate: i32| candidate >= area.left + margin && candidate + width <= area.right - margin;
    if !fits(x) {
        let alt = if prefer_right { left_of } else { right_of };
        if fits(alt) {
            x = alt;
        }
    }
    x = x.clamp(area.left + margin, max_x);
    // Keep the cascade top-aligned with the trigger row; only shift up if it would spill past the work area.
    let mut y = align_y;
    if y + height > area.bottom - margin {
        y = area.bottom - margin - height;
    }
    y = y.clamp(area.top + margin, max_y);
    (x, y)
}

fn cascade_prefer_right() -> bool {
    VIEW.with(|v| v.borrow().as_ref().map(|view| view.settings.cascade_open_right).unwrap_or(false))
}

/// Soft perimeter so cascade panels separate from the flyout without a harsh stroke.
fn draw_soft_edge(hdc: HDC, client: RECT) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, COLORREF(crate::theme::get().border));
        let old = SelectObject(hdc, pen.into());
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let _ = Rectangle(hdc, client.left, client.top, client.right, client.bottom);
        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old);
        let _ = DeleteObject(pen.into());
    }
}

fn settings_panel_height() -> i32 {
    // Widget/monitors/startup/light/language/low-battery + Copy report / Updates / Exit.
    // Rows sit flush with the panel edges (no extra top/bottom pad).
    9 * s(ACTION)
}

fn monitors_panel_height(monitor_count: usize) -> i32 {
    // One grid row per display (Display N | Left | Right | None).
    monitor_count.max(1) as i32 * s(ACTION)
}

fn monitors_panel_width() -> i32 {
    // Label column + three equal place cells (min) + trailing inset.
    // Keep at least as wide as the prior cascade so the panel does not shrink.
    (s(PLACE_LABEL_MIN) + s(PLACE_CELL_W) * 3 + s(PLACE_RIGHT_PAD)).max(s(SETTINGS_WIDTH + 36))
}

fn languages_panel_height(choice_count: usize) -> i32 {
    choice_count.max(1) as i32 * s(ACTION)
}

fn languages_panel_width() -> i32 {
    s(SETTINGS_WIDTH)
}

fn paint(window: HWND, readings: &[DeviceStatus], hidden: &BTreeSet<String>, low_battery: i32, _settings: &SettingsState) {
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() { return }
        let hdc = GetDC(Some(window));
        let memory = CreateCompatibleDC(Some(hdc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: client.right,
                biHeight: -client.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = ReleaseDC(Some(window), hdc);
            return;
        };
        let previous = SelectObject(memory, bitmap.into());
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());

        let title = ui_fonts::ui_semibold(-s(15));
        let body = ui_fonts::ui_regular(-s(13));
        let pct_font = ui_fonts::ui_bold(-s(20));
        let chip_font = ui_fonts::ui_semibold(-s(11));
        let icons = icon_font(s(16));
        let icons_sm = icon_font(s(14));
        SetBkMode(memory, TRANSPARENT);

        let mut hits = Vec::new();
        let mut tips = Vec::new();
        let hover = HOVER.get();
        let editing_key = EDIT.with(|e| e.borrow().as_ref().map(|edit| edit.key.clone()));
        let active_drag = ROW_DRAG.with(|d| {
            d.borrow().as_ref().filter(|drag| drag.active).map(|drag| {
                (drag.key.clone(), drag.cursor, drag.grab_offset_y)
            })
        });
        let drag_key = active_drag.as_ref().map(|(key, _, _)| key.clone());

        draw_header(memory, title, icons, client.right, &mut hits, &mut tips);

        let mut y = s(HEADER);
        let list_top = y;
        let mut drag_reading: Option<(DeviceStatus, bool, bool)> = None;
        if readings.is_empty() {
            let _ = SelectObject(memory, body.into());
            SetTextColor(memory, COLORREF(theme().text_muted));
            let text = wide(&tr("No devices found"));
            let _ = TextOutW(memory, s(PAD), y + (s(ROW) - s(12)) / 2, &text);
            hits.push(RowHit {
                top: y, bottom: y + s(ROW), left: 0, right: 0,
                action: None, device_key: None, eye: None, pencil: None, chrome: None, hoverable: false,
            });
            draw_row_divider(memory, y + s(ROW) - 1, client.right);
            y += s(ROW);
        }
        for (index, reading) in readings.iter().enumerate() {
            let row_index = hits.len();
            let is_edit = editing_key.as_ref() == Some(&reading.key);
            let is_drag = drag_key.as_ref() == Some(&reading.key);
            let shown = strip_shown(hidden, &reading.key);
            let low = is_low(reading, low_battery);
            let (eye, pencil, battery_tip) = if is_drag {
                // Leave a dim insert hole; the real row is painted floating under the cursor.
                fill_drag_placeholder(memory, y, s(ROW), client.right);
                drag_reading = Some((reading.clone(), shown, low));
                (None, None, None)
            } else {
                if hover == row_index {
                    fill_hover(memory, y, s(ROW), client.right);
                }
                draw_device(
                    memory, title, body, pct_font, chip_font, icons, icons_sm,
                    y, client.right, reading, shown, is_edit, low,
                )
            };
            if let Some(rect) = pencil {
                tips.push(TipHit {
                    rect,
                    tip: if is_edit { tr("Save") } else { tr("Rename") },
                });
            }
            if let Some(rect) = eye {
                tips.push(TipHit {
                    rect,
                    tip: if is_edit {
                        tr("Cancel")
                    } else if shown {
                        tr("Hide from taskbar")
                    } else {
                        tr("Show on taskbar")
                    },
                });
            }
            if let Some((rect, tip)) = battery_tip {
                tips.push(TipHit { rect, tip });
            }
            hits.push(RowHit {
                top: y,
                bottom: y + s(ROW),
                left: 0,
                right: 0,
                action: None,
                device_key: Some(reading.key.clone()),
                eye,
                pencil,
                chrome: None,
                hoverable: !is_drag,
            });
            if index + 1 < readings.len() || readings.is_empty() {
                draw_row_divider(memory, y + s(ROW) - 1, client.right);
            }
            y += s(ROW);
        }
        let list_bottom = y;

        draw_footer(memory, body, icons_sm, y, client.right, &mut hits, hover);

        // Floating lifted row follows the pointer (taskbar-style drag).
        if let (Some((_, cursor, grab_offset)), Some((reading, shown, low))) =
            (active_drag.as_ref(), drag_reading.as_ref())
        {
            let row_h = s(ROW);
            let max_y = (list_bottom - row_h).max(list_top);
            let float_y = (cursor.y - grab_offset).clamp(list_top, max_y);
            draw_floating_drag_row(
                memory, title, body, pct_font, chip_font, icons, icons_sm,
                float_y, client.right, reading, *shown, *low,
            );
        }

        // No perimeter stroke — elevation comes from CS_DROPSHADOW / DWM shadow.

        HITS.set(hits);
        sync_tips(window, &tips);
        CHART_HITS.set(Vec::new());

        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteObject(pct_font.into());
        let _ = DeleteObject(chip_font.into());
        let _ = DeleteObject(icons.into());
        let _ = DeleteObject(icons_sm.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

fn draw_row_divider(hdc: HDC, y: i32, width: i32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, COLORREF(theme().divider));
        let old = SelectObject(hdc, pen.into());
        let _ = MoveToEx(hdc, s(PAD), y, None);
        let _ = LineTo(hdc, width - s(PAD), y);
        let _ = SelectObject(hdc, old);
        let _ = DeleteObject(pen.into());
    }
}

/// Faint vertical rule after the device-kind icon (no rule beside pencil/eye/battery).
fn draw_left_column_rule(hdc: HDC, y: i32, row_h: i32, left_x: i32) {
    unsafe {
        let inset = s(10);
        let top = y + inset;
        let bottom = y + row_h - inset;
        if bottom <= top {
            return;
        }
        let pen = CreatePen(PS_SOLID, 1, COLORREF(theme().divider));
        let old = SelectObject(hdc, pen.into());
        let _ = MoveToEx(hdc, left_x, top, None);
        let _ = LineTo(hdc, left_x, bottom);
        let _ = SelectObject(hdc, old);
        let _ = DeleteObject(pen.into());
    }
}

/// Right-aligned action cluster: pencil · eye · battery with equal gaps.
/// Returns `(pencil_x, eye_x, batt_x, text_right)`.
fn action_cluster_x(client_w: i32) -> (i32, i32, i32, i32) {
    let gap = s(EYE_GAP);
    let btn = s(EYE_SIZE);
    let batt = s(BATTERY_SIZE);
    let batt_x = client_w - s(PAD) - batt;
    let eye_x = batt_x - gap - btn;
    let pencil_x = eye_x - gap - btn;
    let text_right = pencil_x - gap;
    (pencil_x, eye_x, batt_x, text_right)
}

fn draw_header(
    hdc: HDC,
    title: HFONT,
    _icons: HFONT,
    width: i32,
    hits: &mut Vec<RowHit>,
    tips: &mut Vec<TipHit>,
) {
    unsafe {
        let header_h = s(HEADER);
        draw_row_divider(hdc, header_h - 1, width);

        let brand = s(16);
        crate::app_icon::draw(hdc, s(PAD), (header_h - brand) / 2, brand);

        let _ = SelectObject(hdc, title.into());
        SetTextColor(hdc, COLORREF(theme().text));
        let label = wide("Wireless Battery");
        let _ = TextOutW(hdc, s(PAD) + s(ICON_COL), (header_h - s(14)) / 2, &label);

        let btn = s(28);
        let gap = s(4);
        let close = RECT {
            left: width - s(PAD) - btn,
            top: (header_h - btn) / 2,
            right: width - s(PAD),
            bottom: (header_h - btn) / 2 + btn,
        };
        let pin = RECT {
            left: close.left - gap - btn,
            top: close.top,
            right: close.left - gap,
            bottom: close.bottom,
        };
        // pin-on.svg / pin-off.svg — no MDL2 rotation hacks.
        let pinned = PINNED.get();
        let pin_icon = if pinned { Icon::PinOn } else { Icon::PinOff };
        let pin_color = if pinned { crate::theme::chrome_accent() } else { COLORREF(theme().icon_muted) };
        icons::draw(hdc, pin_icon, pin.left + s(6), pin.top + s(6), s(16), pin_color);
        icons::draw(hdc, Icon::Close, close.left + s(6), close.top + s(6), s(16), COLORREF(theme().icon));

        hits.push(RowHit {
            top: 0, bottom: header_h, left: pin.left, right: pin.right,
            action: None, device_key: None, eye: None, pencil: None,
            chrome: Some(ChromeHit::Pin), hoverable: true,
        });
        hits.push(RowHit {
            top: 0, bottom: header_h, left: close.left, right: close.right,
            action: None, device_key: None, eye: None, pencil: None,
            chrome: Some(ChromeHit::Close), hoverable: true,
        });
        tips.push(TipHit {
            rect: pin,
            tip: if PINNED.get() { tr("Unpin") } else { tr("Pin") },
        });
        tips.push(TipHit { rect: close, tip: tr("Close") });
    }
}

fn draw_footer(
    hdc: HDC,
    body: HFONT,
    _icons: HFONT,
    y: i32,
    width: i32,
    hits: &mut Vec<RowHit>,
    hover: usize,
) {
    unsafe {
        draw_row_divider(hdc, y, width);
        let footer_h = s(FOOTER);
        let segments: [(Option<Action>, Icon, String, bool); 3] = [
            (Some(Action::Refresh), Icon::Refresh, tr("Refresh devices"), false),
            (Some(Action::SetupDevice), Icon::Plus, tr("Add wireless device"), false),
            (None, Icon::Settings, tr("Settings"), true),
        ];
        // Bold labels in light mode so near-black chrome stays crisp on white.
        let footer_font = if crate::theme::is_light() {
            ui_fonts::ui_semibold(-s(13))
        } else {
            body
        };
        // Proportional segments from label width — avoids equal thirds stretching the flyout.
        let _ = SelectObject(hdc, footer_font.into());
        let glyph_col = s(FOOTER_ICON_LEFT) + s(16) + s(ICON_TEXT_GAP);
        let mut weights = [0i32; 3];
        for (i, (_, _, label, _)) in segments.iter().enumerate() {
            weights[i] = (measure_text(hdc, label) + glyph_col + s(10)).max(s(48));
        }
        let weight_sum = weights.iter().sum::<i32>().max(1);
        let mut edges = [0i32; 4];
        edges[0] = 0;
        edges[3] = width;
        let mut acc = 0;
        for i in 0..2 {
            acc += weights[i];
            edges[i + 1] = (acc * width) / weight_sum;
        }
        for (i, (action, icon, label, submenu)) in segments.into_iter().enumerate() {
            let left = edges[i];
            let right = edges[i + 1];
            let row_index = hits.len();
            if hover == row_index {
                let brush = CreateSolidBrush(COLORREF(theme().hover));
                let rect = RECT { left, top: y, right, bottom: y + footer_h };
                let _ = FillRect(hdc, &rect, brush);
                let _ = DeleteObject(brush.into());
            }
            if i > 0 {
                let pen = CreatePen(PS_SOLID, 1, COLORREF(theme().divider));
                let old = SelectObject(hdc, pen.into());
                let _ = MoveToEx(hdc, left, y + s(10), None);
                let _ = LineTo(hdc, left, y + footer_h - s(10));
                let _ = SelectObject(hdc, old);
                let _ = DeleteObject(pen.into());
            }
            let color = crate::theme::chrome_accent();
            let icon_x = left + s(FOOTER_ICON_LEFT);
            let text_x = icon_x + s(16) + s(ICON_TEXT_GAP);
            icons::draw(hdc, icon, icon_x, y + (footer_h - s(16)) / 2, s(16), color);
            let _ = SelectObject(hdc, footer_font.into());
            SetTextColor(hdc, color);
            // Clip label to this segment so a tight monitor never paints into neighbors.
            let text = wide(&label);
            let saved = SaveDC(hdc);
            let _ = IntersectClipRect(hdc, text_x, y, right - s(4), y + footer_h);
            let _ = TextOutW(hdc, text_x, y + (footer_h - s(13)) / 2, &text);
            let _ = RestoreDC(hdc, saved);
            if submenu {
                SETTINGS_ROW_TOP.set(y);
            }
            hits.push(RowHit {
                top: y,
                bottom: y + footer_h,
                left,
                right,
                action,
                device_key: None,
                eye: None,
                pencil: None,
                chrome: None,
                hoverable: true,
            });
        }
        if crate::theme::is_light() {
            let _ = DeleteObject(footer_font.into());
        }
    }
}

fn draw_low_chip(hdc: HDC, font: HFONT, x: i32, y: i32) -> i32 {
    unsafe {
        let label = tr("LOW");
        let text = wide(&label);
        let _ = SelectObject(hdc, font.into());
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &text, &mut size);
        let pad_x = s(6);
        let pad_y = s(2);
        let w = size.cx + pad_x * 2;
        let h = size.cy + pad_y * 2;
        let rect = RECT { left: x, top: y, right: x + w, bottom: y + h };
        let brush = CreateSolidBrush(colorref(CORAL));
        let pen = CreatePen(PS_SOLID, 1, colorref(CORAL));
        let old_brush = SelectObject(hdc, brush.into());
        let old_pen = SelectObject(hdc, pen.into());
        let _ = RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, s(10), s(10));
        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old_pen);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());
        SetTextColor(hdc, COLORREF(0x00_12_12_12));
        let _ = TextOutW(hdc, x + pad_x, y + pad_y, &text);
        w + s(6)
    }
}

fn draw_device(
    hdc: HDC,
    title: HFONT,
    body: HFONT,
    _pct_font: HFONT,
    chip_font: HFONT,
    _icons: HFONT,
    _icons_sm: HFONT,
    y: i32,
    client_w: i32,
    reading: &DeviceStatus,
    strip_visible: bool,
    editing: bool,
    low: bool,
) -> (Option<RECT>, Option<RECT>, Option<(RECT, String)>) {
    unsafe {
        let row_h = s(ROW);
        // Photoshop-like Auto leading: ~1.35× name size between baselines + air before status.
        let name_px = s(14);
        let status_px = s(12);
        let name_lead = (name_px * 135 + 50) / 100;
        let gap = s(6);
        let block_h = name_lead + gap + status_px;
        let text_top = y + (row_h - block_h) / 2;
        let icon_h = s(16);
        let icon_top = y + (row_h - icon_h) / 2;

        let btn = s(EYE_SIZE);
        let btn_gap = s(EYE_GAP);
        // [icon] | name…  pencil · eye · battery (right-aligned, equal gaps)
        let left_rule = s(PAD) + s(ICON_COL);
        let (pencil_x, eye_x, batt_x, text_right) = action_cluster_x(client_w);
        let text_left = left_rule + btn_gap;
        let text_max = (text_right - text_left).max(s(24));

        draw_left_column_rule(hdc, y, row_h, left_rule);

        let icon_color = if low {
            colorref(CORAL)
        } else if reading.charging {
            colorref(CHARGING_RGB)
        } else if reading.asleep || !reading.connected {
            COLORREF(theme().icon_muted)
        } else {
            COLORREF(theme().icon)
        };
        icons::draw(hdc, reading.kind.icon(), s(PAD), icon_top, s(16), icon_color);

        if !editing {
            let _ = SelectObject(hdc, title.into());
            SetTextColor(hdc, COLORREF(theme().text));
            let name_budget = text_max;
            let fitted = fit_name(hdc, &reading.name, if low { (name_budget - s(40)).max(s(24)) } else { name_budget });
            let name = wide(&fitted);
            let mut name_size = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &name, &mut name_size);
            let _ = TextOutW(hdc, text_left, text_top, &name);
            if low {
                let _ = draw_low_chip(hdc, chip_font, text_left + name_size.cx + s(8), text_top - s(1));
            }
        }

        let detail = status_line(reading, low);
        let _ = SelectObject(hdc, body.into());
        SetTextColor(hdc, if low { colorref(CORAL) } else { COLORREF(theme().text_secondary) });
        let detail_w = wide(&fit_name(hdc, &detail, text_max));
        let _ = TextOutW(hdc, text_left, text_top + name_lead + gap, &detail_w);

        let btn_y = y + (row_h - btn) / 2;
        let hit_pad = s(4);
        let pencil_rect = RECT {
            left: pencil_x - hit_pad,
            top: btn_y - hit_pad,
            right: pencil_x + btn + hit_pad,
            bottom: btn_y + btn + hit_pad,
        };
        let eye_rect = RECT {
            left: eye_x - hit_pad,
            top: btn_y - hit_pad,
            right: eye_x + btn + hit_pad,
            bottom: btn_y + btn + hit_pad,
        };
        if editing {
            icons::draw(hdc, Icon::Check, pencil_x, btn_y, s(14), crate::theme::chrome_accent());
            icons::draw(hdc, Icon::Close, eye_x, btn_y, s(14), colorref(CORAL));
        } else {
            icons::draw(hdc, Icon::Pen, pencil_x, btn_y, s(14), COLORREF(theme().icon));
            let eye = if strip_visible { Icon::Eye } else { Icon::EyeOff };
            let eye_color = if strip_visible { COLORREF(theme().icon) } else { COLORREF(theme().icon_muted) };
            icons::draw(hdc, eye, eye_x, btn_y, s(14), eye_color);
        }

        // Tiered battery glyph, right-aligned with the action cluster (exact % on tooltip).
        let batt = s(BATTERY_SIZE);
        let batt_y = y + (row_h - batt) / 2;
        let batt_icon = battery_tier_icon(reading.percent);
        let batt_color = colorref(percent_color(reading, low));
        icons::draw(hdc, batt_icon, batt_x, batt_y, batt, batt_color);
        if reading.charging && reading.percent >= 0 {
            let bolt = (batt * 10 / 23).max(s(10));
            icons::draw(
                hdc,
                Icon::Bolt,
                batt_x + (batt - bolt) / 2,
                batt_y + (batt - bolt) / 2,
                bolt,
                COLORREF(theme().text),
            );
        }
        let tip_label = if reading.percent >= 0 {
            format!("{}%", reading.percent)
        } else if !reading.level_text.is_empty() {
            reading.level_text.clone()
        } else {
            "–".into()
        };
        let batt_rect = RECT {
            left: batt_x - s(2),
            top: y,
            right: client_w - s(PAD) + s(2),
            bottom: y + row_h,
        };

        (Some(eye_rect), Some(pencil_rect), Some((batt_rect, tip_label)))
    }
}

fn sync_tips(owner: HWND, tips: &[TipHit]) {
    unsafe {
        destroy_tip();
        if tips.is_empty() { return }
        let class = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES,
        };
        let _ = InitCommonControlsEx(&class);
        let Ok(tip) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            TOOLTIPS_CLASSW,
            None,
            WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
            0, 0, 0, 0,
            Some(owner), None, None, None,
        ) else { return };
        TIP.set(tip);
        SendMessageW(tip, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(320)));
        SendMessageW(tip, TTM_SETDELAYTIME, Some(WPARAM(TTDT_INITIAL as usize)), Some(LPARAM(400)));
        TIP_TEXT.with(|slot| {
            let mut store = Vec::new();
            let mut ranges = Vec::new();
            for hit in tips {
                let start = store.len();
                store.extend(wide(&hit.tip));
                store.push(0);
                ranges.push((start, hit.rect));
            }
            *slot.borrow_mut() = store;
            let store = slot.borrow();
            for (index, (start, rect)) in ranges.into_iter().enumerate() {
                let tool = TTTOOLINFOW {
                    cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32,
                    hwnd: owner,
                    uId: index + 1,
                    uFlags: TTF_SUBCLASS,
                    rect,
                    lpszText: PWSTR((store.as_ptr() as *mut u16).wrapping_add(start)),
                    ..Default::default()
                };
                SendMessageW(tip, TTM_ADDTOOLW, None, Some(LPARAM((&tool as *const TTTOOLINFOW) as isize)));
            }
        });
    }
}

fn colorref(rgb: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16))
}

fn theme() -> crate::theme::Palette {
    crate::theme::get()
}

fn soft_fill(rgb: [u8; 3]) -> [u8; 3] {
    let base = if crate::theme::is_light() { 0xf0u16 } else { 0x1eu16 };
    let mix = |c: u8| ((u16::from(c) * 5 + base * 11) / 16) as u8;
    [mix(rgb[0]), mix(rgb[1]), mix(rgb[2])]
}

fn reset_edit_brush() {
    let brush = EDIT_BRUSH.get();
    if brush.is_invalid() { return }
    unsafe { let _ = DeleteObject(brush.into()); }
    EDIT_BRUSH.set(HBRUSH(std::ptr::null_mut()));
}

fn draw_sparkline(hdc: HDC, x: i32, y: i32, width: i32, height: i32, points: &[i32], color: [u8; 3]) {
    if points.len() < 3 { return }
    unsafe {
        let inset = 2.max(height / 12);
        let chart_x = x + inset;
        let chart_y = y + inset;
        let chart_w = (width - inset * 2).max(4);
        let chart_h = (height - inset * 2).max(4);
        let bottom = chart_y + chart_h - 1;
        let stroke_w = s(1).max(1);

        let frame_pen = CreatePen(PS_SOLID, 1, COLORREF(theme().border));
        let null_brush = GetStockObject(NULL_BRUSH);
        let null_pen = GetStockObject(NULL_PEN);
        let old_pen = SelectObject(hdc, frame_pen.into());
        let old_brush = SelectObject(hdc, null_brush);
        let _ = Rectangle(hdc, x, y, x + width, y + height);

        let base_pen = CreatePen(PS_SOLID, 1, COLORREF(theme().divider));
        let _ = SelectObject(hdc, base_pen.into());
        let _ = MoveToEx(hdc, chart_x, bottom, None);
        let _ = LineTo(hdc, chart_x + chart_w - 1, bottom);

        let n = points.len() as i32;
        let mut curve = Vec::with_capacity(points.len());
        for (index, value) in points.iter().enumerate() {
            let px = chart_x + (index as i32 * (chart_w - 1)) / (n - 1);
            let level = (*value).clamp(0, 100);
            let py = bottom - (level * (chart_h - 1)) / 100;
            curve.push(POINT { x: px, y: py });
        }
        let first = curve[0];
        let last = *curve.last().unwrap();

        let mut area = curve.clone();
        area.push(POINT { x: last.x, y: bottom });
        area.push(POINT { x: first.x, y: bottom });
        let fill_brush = CreateSolidBrush(colorref(soft_fill(color)));
        let _ = SelectObject(hdc, fill_brush.into());
        let _ = SelectObject(hdc, null_pen);
        let _ = Polygon(hdc, &area);

        let stroke = CreatePen(PS_SOLID, stroke_w, colorref(color));
        let _ = SelectObject(hdc, stroke.into());
        let _ = SelectObject(hdc, null_brush);
        let _ = Polyline(hdc, &curve);

        let radius = (chart_h / 9).clamp(2, 3);
        let tip = CreateSolidBrush(colorref(color));
        let _ = SelectObject(hdc, tip.into());
        let _ = SelectObject(hdc, null_pen);
        let _ = Ellipse(hdc, last.x - radius, last.y - radius, last.x + radius + 1, last.y + radius + 1);

        let _ = SelectObject(hdc, old_pen);
        let _ = SelectObject(hdc, old_brush);
        let _ = DeleteObject(frame_pen.into());
        let _ = DeleteObject(base_pen.into());
        let _ = DeleteObject(fill_brush.into());
        let _ = DeleteObject(stroke.into());
        let _ = DeleteObject(tip.into());
    }
}

fn draw_action(hdc: HDC, font: HFONT, y: i32, label: &str, submenu: bool, width: i32) {
    unsafe {
        let _ = SelectObject(hdc, font.into());
        SetTextColor(hdc, COLORREF(theme().text));
        let text_y = y + (s(ACTION) - s(13)) / 2;
        let text = wide(label);
        let _ = TextOutW(hdc, s(PAD), text_y, &text);
        if submenu {
            let arrow = wide(">");
            let _ = TextOutW(hdc, width - s(PAD) - s(10), text_y, &arrow);
        }
    }
}

fn fill_hover(hdc: HDC, y: i32, height: i32, width: i32) {
    fill_row_bg(hdc, y, height, width, theme().hover);
}

fn fill_selected(hdc: HDC, y: i32, height: i32, width: i32) {
    fill_row_bg(hdc, y, height, width, theme().selected);
}

fn fill_row_bg(hdc: HDC, y: i32, height: i32, width: i32, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(color));
        let rect = RECT { left: 0, top: y, right: width, bottom: y + height };
        let _ = FillRect(hdc, &rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

/// Dim insert hole where the dragged row currently belongs in the live order.
fn fill_drag_placeholder(hdc: HDC, y: i32, height: i32, width: i32) {
    unsafe {
        let inset = s(6);
        let hole = RECT {
            left: inset,
            top: y + s(4),
            right: width - inset,
            bottom: y + height - s(4),
        };
        let brush = CreateSolidBrush(COLORREF(theme().drag_hole));
        let pen = CreatePen(PS_SOLID, 1, COLORREF(theme().drag_hole));
        let old_brush = SelectObject(hdc, brush.into());
        let old_pen = SelectObject(hdc, pen.into());
        let radius = s(10).max(2);
        let _ = RoundRect(hdc, hole.left, hole.top, hole.right, hole.bottom, radius, radius);
        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old_pen);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());
    }
}

/// Soft transparent feathered shadow (alpha-blended — never an opaque slab).
fn fill_soft_drop_shadow(hdc: HDC, card: RECT, radius: i32) {
    soft_shadow::draw(hdc, card, radius, s(SHADOW_FEATHER), s(4));
}

/// Elevated row that tracks the cursor during reorder.
fn draw_floating_drag_row(
    hdc: HDC,
    title: HFONT,
    body: HFONT,
    pct_font: HFONT,
    chip_font: HFONT,
    icons: HFONT,
    icons_sm: HFONT,
    y: i32,
    client_w: i32,
    reading: &DeviceStatus,
    strip_visible: bool,
    low: bool,
) {
    unsafe {
        let row_h = s(ROW);
        let inset = s(4);
        let card = RECT {
            left: inset,
            top: y,
            right: client_w - inset,
            bottom: y + row_h,
        };
        let radius = s(12).max(2);
        // Soft transparent feathered shadow — never an opaque slab.
        fill_soft_drop_shadow(hdc, card, radius);

        let card_brush = CreateSolidBrush(COLORREF(theme().drag_float));
        let card_pen = CreatePen(PS_SOLID, 1, COLORREF(theme().drag_float));
        let old_brush = SelectObject(hdc, card_brush.into());
        let old_pen = SelectObject(hdc, card_pen.into());
        let _ = RoundRect(hdc, card.left, card.top, card.right, card.bottom, radius, radius);
        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old_pen);
        let _ = DeleteObject(card_brush.into());
        let _ = DeleteObject(card_pen.into());

        let _ = draw_device(
            hdc, title, body, pct_font, chip_font, icons, icons_sm,
            y, client_w, reading, strip_visible, false, low,
        ); // floating drag: tips unused
    }
}

fn point_in_rect(point: POINT, rect: RECT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

fn emit(action: Action) {
    if let Some(tx) = ACTION_TX.take() {
        let _ = tx.send(action);
        ACTION_TX.set(Some(tx));
    }
}

fn client_point(lparam: LPARAM) -> POINT {
    POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: (lparam.0 >> 16) as i16 as i32 }
}

fn editing() -> bool {
    EDIT.with(|e| e.borrow().is_some())
}

fn edit_brush() -> HBRUSH {
    let brush = EDIT_BRUSH.get();
    if !brush.is_invalid() { return brush }
    let created = unsafe { CreateSolidBrush(COLORREF(theme().edit_bg)) };
    EDIT_BRUSH.set(created);
    created
}

fn destroy_edit(_emit_cancel: bool) {
    let state = EDIT.with(|e| e.borrow_mut().take());
    let Some(state) = state else { return };
    unsafe {
        if !state.hwnd.is_invalid() {
            let prev = EDIT_PREV.get();
            if prev != 0 {
                let _ = SetWindowLongPtrW(state.hwnd, GWLP_WNDPROC, prev);
                EDIT_PREV.set(0);
            }
            let _ = DestroyWindow(state.hwnd);
        }
        let _ = DeleteObject(state.font.into());
    }
    let parent = WINDOW.get();
    if !parent.is_invalid() {
        unsafe {
            let _ = InvalidateRect(Some(parent), None, false);
            if !settings_is_open() && !cascade_is_open() {
                let _ = SetCapture(parent);
            }
        }
    }
}

fn read_edit_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 { return String::new() }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n <= 0 { return String::new() }
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

fn save_edit() {
    let (key, name) = EDIT.with(|e| {
        let state = e.borrow();
        let Some(state) = state.as_ref() else { return (None, String::new()) };
        (Some(state.key.clone()), read_edit_text(state.hwnd))
    });
    let Some(key) = key else { return };
    destroy_edit(false);
    emit(Action::RenameDevice { key, name });
}

fn cancel_edit() {
    destroy_edit(false);
}

fn name_edit_rect(row_top: i32, client_w: i32) -> RECT {
    let row_h = s(ROW);
    let name_px = s(14);
    let status_px = s(12);
    let name_lead = (name_px * 135 + 50) / 100;
    let gap = s(6);
    let block_h = name_lead + gap + status_px;
    let text_top = row_top + (row_h - block_h) / 2;
    let btn_gap = s(EYE_GAP);
    let left_rule = s(PAD) + s(ICON_COL);
    let (_, _, _, text_right) = action_cluster_x(client_w);
    let text_left = left_rule + btn_gap;
    let text_max = (text_right - text_left).max(s(24));
    RECT {
        left: text_left,
        top: text_top - s(3),
        right: text_left + text_max,
        bottom: text_top + name_lead + s(6),
    }
}

fn begin_edit(window: HWND, key: &str, name: &str, row_top: i32) {
    cancel_edit();
    close_settings_panel();
    ROW_DRAG.with(|d| *d.borrow_mut() = None);
    INSERT_Y.set(-1);
    unsafe {
        if GetCapture() == window { let _ = ReleaseCapture(); }
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() { return }
        let rect = name_edit_rect(row_top, client.right);
        let instance = GetModuleHandleW(None).ok();
        let font = ui_fonts::ui_semibold(-s(14));
        let style = WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | ES_AUTOHSCROLL as u32 | ES_LEFT as u32);
        let Ok(edit) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            WC_EDITW,
            None,
            style,
            rect.left,
            rect.top,
            (rect.right - rect.left).max(s(40)),
            (rect.bottom - rect.top).max(s(18)),
            Some(window),
            Some(HMENU(EDIT_ID as *mut _)),
            instance.map(|h| h.into()),
            None,
        ) else {
            let _ = DeleteObject(font.into());
            return;
        };
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        let text = wide(name);
        let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        let prev = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_subclass as *const () as usize as isize);
        EDIT_PREV.set(prev);
        EDIT.with(|e| *e.borrow_mut() = Some(EditState {
            key: key.to_owned(),
            hwnd: edit,
            font,
        }));
        let _ = SetFocus(Some(edit));
        let _ = InvalidateRect(Some(window), None, false);
    }
}

unsafe extern "system" fn edit_subclass(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_KEYDOWN if wparam.0 == VK_RETURN.0 as usize => {
                if let Ok(parent) = GetParent(hwnd) {
                    let _ = PostMessageW(Some(parent), WM_EDIT_SAVE, WPARAM(0), LPARAM(0));
                }
                return LRESULT(0);
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                if let Ok(parent) = GetParent(hwnd) {
                    let _ = PostMessageW(Some(parent), WM_EDIT_CANCEL, WPARAM(0), LPARAM(0));
                }
                return LRESULT(0);
            }
            WM_GETDLGCODE => {
                return LRESULT((DLGC_WANTALLKEYS | DLGC_WANTCHARS | DLGC_WANTARROWS) as isize);
            }
            WM_CHAR if wparam.0 == VK_RETURN.0 as usize || wparam.0 == VK_ESCAPE.0 as usize => {
                return LRESULT(0);
            }
            _ => {}
        }
        let prev = EDIT_PREV.get();
        if prev != 0 {
            let proc: WNDPROC = Some(std::mem::transmute(prev));
            CallWindowProcW(proc, hwnd, message, wparam, lparam)
        } else {
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
    }
}

fn device_index_at(y: i32) -> Option<usize> {
    // Return ordinal among device rows only (skip header/footer chrome hits).
    let hits = HITS.take();
    let mut device_i = 0usize;
    let mut found = None;
    for hit in &hits {
        if hit.device_key.is_some() {
            if y >= hit.top && y < hit.bottom {
                found = Some(device_i);
                break;
            }
            device_i += 1;
        }
    }
    HITS.set(hits);
    found
}

fn device_hit_at(index: usize) -> Option<RowHit> {
    let hits = HITS.take();
    let hit = hits.iter().filter(|h| h.device_key.is_some()).nth(index).cloned();
    HITS.set(hits);
    hit
}

fn dragging_row() -> bool {
    ROW_DRAG.with(|d| d.borrow().is_some())
}

fn begin_row_drag(key: String, point: POINT, row_top: i32) {
    ROW_DRAG.with(|d| *d.borrow_mut() = Some(RowDrag {
        key,
        origin: point,
        cursor: point,
        started: Instant::now(),
        active: false,
        grab_offset_y: point.y - row_top,
    }));
}

fn update_row_drag(window: HWND, point: POINT) -> bool {
    let activated = ROW_DRAG.with(|state| {
        let mut state = state.borrow_mut();
        let Some(drag) = state.as_mut() else { return false };
        drag.cursor = point;
        if !drag.active {
            let dx = (point.x - drag.origin.x).abs();
            let dy = (point.y - drag.origin.y).abs();
            if dx >= DRAG_THRESHOLD || dy >= DRAG_THRESHOLD || drag.started.elapsed() >= Duration::from_millis(450) {
                drag.active = true;
            }
        }
        drag.active
    });
    if !activated { return false }
    if editing() { cancel_edit(); }
    let key = ROW_DRAG.with(|d| d.borrow().as_ref().map(|drag| drag.key.clone())).unwrap_or_default();
    let Some(from) = VIEW.with(|v| {
        v.borrow().as_ref().and_then(|view| view.readings.iter().position(|r| r.key == key))
    }) else { return true };
    let count = VIEW.with(|v| v.borrow().as_ref().map(|view| view.readings.len()).unwrap_or(0));
    if count == 0 { return true }
    // Aim insert by the floating row's vertical center so the hole tracks the lift.
    let grab = ROW_DRAG.with(|d| d.borrow().as_ref().map(|drag| drag.grab_offset_y).unwrap_or(s(ROW) / 2));
    let aim_y = point.y - grab + s(ROW) / 2;
    let to = device_index_at(aim_y).unwrap_or_else(|| {
        // Past first/last row: clamp to ends so drop still works at edges.
        let first_top = device_hit_at(0).map(|h| h.top).unwrap_or(0);
        if aim_y < first_top { 0 } else { count - 1 }
    });
    if from != to {
        VIEW.with(|v| {
            let mut slot = v.borrow_mut();
            let Some(view) = slot.as_mut() else { return };
            if from >= view.readings.len() || to >= view.readings.len() { return }
            let item = view.readings.remove(from);
            view.readings.insert(to, item);
        });
    }
    // Placeholder at the live slot replaces the old mint insert-line marker.
    INSERT_Y.set(-1);
    unsafe { let _ = InvalidateRect(Some(window), None, false); }
    true
}

fn finish_row_drag(window: HWND) -> Option<String> {
    let drag = ROW_DRAG.with(|d| d.borrow_mut().take());
    INSERT_Y.set(-1);
    let Some(drag) = drag else { return None };
    if !drag.active {
        return Some(drag.key);
    }
    let order = VIEW.with(|v| {
        v.borrow().as_ref().map(|view| view.readings.iter().map(|r| r.key.clone()).collect::<Vec<_>>())
    }).unwrap_or_default();
    if !order.is_empty() {
        emit(Action::Reorder(order));
    }
    unsafe {
        let _ = InvalidateRect(Some(window), None, false);
        if !settings_is_open() && !cascade_is_open() && !editing() {
            let _ = SetCapture(window);
        }
    }
    None
}

fn point_in_hwnd(hwnd: HWND, screen: POINT) -> bool {
    if hwnd.is_invalid() { return false }
    let mut rect = RECT::default();
    unsafe {
        if GetWindowRect(hwnd, &mut rect).is_err() { return false }
    }
    screen.x >= rect.left && screen.x < rect.right && screen.y >= rect.top && screen.y < rect.bottom
}

fn point_inside_ui(screen: POINT) -> bool {
    point_in_hwnd(WINDOW.get(), screen)
        || point_in_hwnd(SETTINGS_HWND.get(), screen)
        || point_in_hwnd(MONITORS_HWND.get(), screen)
        || point_in_hwnd(LANGUAGES_HWND.get(), screen)
}

fn modal_keep_open() -> bool {
    unsafe {
        if chart::is_open() { return true }
        let foreground = GetForegroundWindow();
        if foreground.is_invalid() { return false }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(foreground, &mut buf);
        let class = String::from_utf16_lossy(&buf[..n as usize]);
        class == "#32770"
            || class == "WirelessBatteryHistoryChart"
            || class == "WirelessBatterySetupProgress"
            || class == "WirelessBatterySetupPercent"
    }
}

fn close_if_clicked_outside() {
    unsafe {
        // Left or right button down outside the flyout (and settings/monitors) dismisses —
        // same as click-away; covers empty taskbar right-click while SetCapture is held.
        let left = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16) & 0x8000 != 0;
        let right = (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16) & 0x8000 != 0;
        if !left && !right { return }
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor).is_err() { return }
        if point_inside_ui(cursor) { return }
        if modal_keep_open() { return }
        // Never dismiss mid-reorder — cursor often leaves the card while dragging.
        if dragging_row() { return }
        if editing() {
            cancel_edit();
            return;
        }
        if PINNED.get() { return }
        close();
    }
}

fn hit_covers(hit: &RowHit, point: POINT) -> bool {
    if point.y < hit.top || point.y >= hit.bottom {
        return false;
    }
    if hit.right > hit.left {
        point.x >= hit.left && point.x < hit.right
    } else {
        true
    }
}

fn hover_row_at(point: POINT) -> usize {
    let hits = HITS.take();
    let index = hits.iter().position(|hit| hit.hoverable && hit_covers(hit, point)).unwrap_or(usize::MAX);
    HITS.set(hits);
    index
}

fn hit_row(point: POINT) -> Option<RowHit> {
    let hits = HITS.take();
    // Prefer the most specific (narrow) hit when header/footer segments overlap a full-width row.
    let hit = hits.iter()
        .filter(|hit| hit_covers(hit, point))
        .min_by_key(|hit| {
            let w = if hit.right > hit.left { hit.right - hit.left } else { i32::MAX / 4 };
            w
        })
        .cloned();
    HITS.set(hits);
    hit
}

fn is_settings_row(point: POINT) -> bool {
    hit_row(point).is_some_and(|hit| {
        hit.action.is_none()
            && hit.device_key.is_none()
            && hit.chrome.is_none()
            && hit.hoverable
            && point.y >= SETTINGS_ROW_TOP.get()
    })
}

fn update_hover(window: HWND, point: POINT) {
    let next = hover_row_at(point);
    let on_settings = is_settings_row(point);
    unsafe {
        if on_settings {
            let _ = KillTimer(Some(window), SETTINGS_CLOSE_TIMER);
            if !SETTINGS_ARMED.get() && !settings_is_open() {
                SETTINGS_ARMED.set(true);
                let _ = SetTimer(Some(window), SETTINGS_HOVER_TIMER, SETTINGS_HOVER_MS, None);
            }
        } else if !settings_is_open() {
            SETTINGS_ARMED.set(false);
            let _ = KillTimer(Some(window), SETTINGS_HOVER_TIMER);
        } else if !point_inside_ui({
            let mut c = POINT::default();
            let _ = GetCursorPos(&mut c);
            c
        }) {
            let _ = SetTimer(Some(window), SETTINGS_CLOSE_TIMER, SETTINGS_CLOSE_MS, None);
        }
    }
    if HOVER.get() == next { return }
    HOVER.set(next);
    unsafe { let _ = InvalidateRect(Some(window), None, false); }
}

fn open_settings_panel() {
    if settings_is_open() { return }
    let parent = WINDOW.get();
    if parent.is_invalid() { return }
    let Some(_view) = VIEW.with(|v| v.borrow().clone()) else { return };
    unsafe {
        // Cascades must receive their own mouse input — never keep capture on the flyout.
        if GetCapture() == parent { let _ = ReleaseCapture(); }
        let mut parent_rect = RECT::default();
        if GetWindowRect(parent, &mut parent_rect).is_err() { return }
        let mut anchor = POINT { x: 0, y: SETTINGS_ROW_TOP.get() };
        let _ = ClientToScreen(parent, &mut anchor);
        let client_w = s(SETTINGS_WIDTH);
        let client_h = settings_panel_height();
        let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
        let _ = AdjustWindowRectEx(&mut outer, WS_POPUP, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
        let width = outer.right - outer.left;
        let height = outer.bottom - outer.top;
        let (x, y) = place_beside(parent_rect, width, height, anchor.y, cascade_prefer_right());
        let instance = GetModuleHandleW(None).ok();
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            SETTINGS_CLASS, None, WS_POPUP,
            x, y, width, height,
            Some(parent), None, instance.map(|h| h.into()), None,
        ) else { return };
        SETTINGS_HWND.set(window);
        SETTINGS_EXPANDED.set(false);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(window), None, false);
    }
}

fn open_monitors_panel() {
    if monitors_is_open() { return }
    close_languages_panel();
    let settings = SETTINGS_HWND.get();
    if settings.is_invalid() { return }
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    unsafe {
        if GetCapture() == WINDOW.get() { let _ = ReleaseCapture(); }
        let mut parent_rect = RECT::default();
        if GetWindowRect(settings, &mut parent_rect).is_err() { return }
        // Top-align with the settings panel / "Show widget on" first row (flush at y=0).
        let align_y = parent_rect.top;
        let client_w = monitors_panel_width();
        let client_h = monitors_panel_height(view.settings.monitors.len());
        let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
        let _ = AdjustWindowRectEx(&mut outer, WS_POPUP, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
        let width = outer.right - outer.left;
        let height = outer.bottom - outer.top;
        let (x, y) = place_beside(parent_rect, width, height, align_y, cascade_prefer_right());
        let instance = GetModuleHandleW(None).ok();
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            MONITORS_CLASS, None, WS_POPUP,
            x, y, width, height,
            Some(settings), None, instance.map(|h| h.into()), None,
        ) else { return };
        MONITORS_HWND.set(window);
        SETTINGS_EXPANDED.set(true);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(window), None, false);
        let _ = InvalidateRect(Some(settings), None, false);
    }
}

fn toggle_monitors_panel() {
    if monitors_is_open() {
        close_monitors_panel();
        let settings = SETTINGS_HWND.get();
        if !settings.is_invalid() {
            unsafe { let _ = InvalidateRect(Some(settings), None, false); }
        }
    } else {
        open_monitors_panel();
    }
}

fn open_languages_panel() {
    if languages_is_open() { return }
    close_monitors_panel();
    let settings = SETTINGS_HWND.get();
    if settings.is_invalid() { return }
    let choices = wireless_battery::i18n::language_menu_choices();
    unsafe {
        if GetCapture() == WINDOW.get() { let _ = ReleaseCapture(); }
        let mut parent_rect = RECT::default();
        if GetWindowRect(settings, &mut parent_rect).is_err() { return }
        let mut anchor = POINT { x: 0, y: LANGUAGE_ROW_TOP.get() };
        let _ = ClientToScreen(settings, &mut anchor);
        let client_w = languages_panel_width();
        let client_h = languages_panel_height(choices.len());
        let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
        let _ = AdjustWindowRectEx(&mut outer, WS_POPUP, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
        let width = outer.right - outer.left;
        let height = outer.bottom - outer.top;
        let (x, y) = place_beside(parent_rect, width, height, anchor.y, cascade_prefer_right());
        let instance = GetModuleHandleW(None).ok();
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            LANGUAGES_CLASS, None, WS_POPUP,
            x, y, width, height,
            Some(settings), None, instance.map(|h| h.into()), None,
        ) else { return };
        LANGUAGES_HWND.set(window);
        SETTINGS_EXPANDED.set(true);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(window), None, false);
        let _ = InvalidateRect(Some(settings), None, false);
    }
}

fn toggle_languages_panel() {
    if languages_is_open() {
        close_languages_panel();
        let settings = SETTINGS_HWND.get();
        if !settings.is_invalid() {
            unsafe { let _ = InvalidateRect(Some(settings), None, false); }
        }
    } else {
        open_languages_panel();
    }
}

fn paint_settings(window: HWND) {
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    let settings = &view.settings;
    let expanded = SETTINGS_EXPANDED.get();
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() { return }
        let hdc = GetDC(Some(window));
        let memory = CreateCompatibleDC(Some(hdc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: client.right,
                biHeight: -client.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = ReleaseDC(Some(window), hdc);
            return;
        };
        let previous = SelectObject(memory, bitmap.into());
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());
        let body = ui_fonts::ui_regular(-s(13));
        SetBkMode(memory, TRANSPARENT);

        let mut hits = Vec::new();
        let mut y = 0;
        let hover = SETTINGS_HOVER.get();
        let _ = expanded;
        let low_label = format!("{}: {}%", tr("Low Battery Notification"), view.low_battery);
        let update_label = if settings.update_ready {
            tr("Install update")
        } else {
            tr("Check for updates...")
        };
        // item, label, checked, expandable, is_check, enabled, accent (mint)
        let rows = [
            (SettingsItem::ShowWidgetOn, tr("Show widget on"), false, true, false, true, false),
            (SettingsItem::ToggleWidget, tr("Show on the taskbar"), settings.widget, false, true, true, false),
            (SettingsItem::ToggleStartup, tr("Start with Windows"), settings.startup, false, true, true, false),
            (SettingsItem::ToggleLight, tr("Light mode"), settings.light, false, true, true, false),
            (SettingsItem::CycleLowBattery, low_label, false, false, false, true, true),
            (SettingsItem::CopyDeviceReport, tr("Copy device report"), false, false, false, !settings.busy, false),
            (SettingsItem::ShowLanguage, tr("Language"), false, true, false, true, false),
            (SettingsItem::CheckUpdates, update_label, false, false, false, !settings.busy, false),
            (SettingsItem::Exit, tr("Exit"), false, false, false, true, false),
        ];
        // Shared ✓ column: after the longest toggle label (+ one space), so checks line up.
        let check_x = check_column_x(
            memory,
            body,
            rows.iter().filter(|(_, _, _, expandable, is_check, ..)| !*expandable && *is_check).map(|(_, label, ..)| label.as_str()),
        );
        let cascade_right = settings.cascade_open_right;
        for (index, (item, label, checked, expandable, is_check, enabled, accent)) in rows.into_iter().enumerate() {
            if matches!(item, SettingsItem::ShowLanguage) {
                LANGUAGE_ROW_TOP.set(y);
            }
            if hover == index && enabled {
                fill_hover(memory, y, s(ACTION), client.right);
            }
            if is_check || expandable {
                let side_open = match item {
                    SettingsItem::ShowWidgetOn => monitors_is_open(),
                    SettingsItem::ShowLanguage => languages_is_open(),
                    _ => false,
                };
                draw_settings_row(
                    memory, body, y, &label, checked, expandable, client.right,
                    side_open, cascade_right, check_x,
                );
            } else {
                let _ = SelectObject(memory, body.into());
                let accent_font = if accent && enabled && crate::theme::is_light() {
                    ui_fonts::ui_semibold(-s(13))
                } else {
                    body
                };
                let _ = SelectObject(memory, accent_font.into());
                SetTextColor(memory, if !enabled {
                    COLORREF(theme().text_muted)
                } else if accent {
                    crate::theme::chrome_accent()
                } else {
                    COLORREF(theme().text)
                });
                let text_y = y + (s(ACTION) - s(13)) / 2;
                let text = wide(&label);
                let _ = TextOutW(memory, s(PAD), text_y, &text);
                if accent && enabled && crate::theme::is_light() {
                    let _ = DeleteObject(accent_font.into());
                }
            }
            hits.push(SettingsHit {
                top: y,
                bottom: y + s(ACTION),
                left: 0,
                right: 0,
                item,
                expandable,
            });
            y += s(ACTION);
        }
        SETTINGS_HITS.set(hits);
        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

/// X for the ✓ column: `PAD + max(toggle label widths) + one space`.
fn check_column_x<'a>(hdc: HDC, font: HFONT, toggle_labels: impl IntoIterator<Item = &'a str>) -> i32 {
    unsafe {
        let _ = SelectObject(hdc, font.into());
        let mut max_cx = 0i32;
        for label in toggle_labels {
            let text = wide(label);
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &text, &mut size);
            max_cx = max_cx.max(size.cx);
        }
        let space = wide(" ");
        let mut space_size = SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &space, &mut space_size);
        s(PAD) + max_cx + space_size.cx
    }
}

fn draw_settings_row(
    hdc: HDC,
    font: HFONT,
    y: i32,
    label: &str,
    checked: bool,
    expandable: bool,
    width: i32,
    open_side: bool,
    cascade_right: bool,
    check_x: i32,
) {
    unsafe {
        let _ = SelectObject(hdc, font.into());
        SetTextColor(hdc, COLORREF(theme().text));
        let text_y = y + (s(ACTION) - s(13)) / 2;
        // Label fixed at PAD; ✓ at shared check_x (max toggle label + space); chevron far-right.
        let text = wide(label);
        let _ = TextOutW(hdc, s(PAD), text_y, &text);
        if checked {
            let mark = wide("✓");
            let _ = TextOutW(hdc, check_x, text_y, &mark);
        }
        if expandable {
            // Point toward the cascade side (right when strip is left, left when strip is right).
            let arrow = wide(if cascade_right {
                if open_side { ">" } else { ">" }
            } else if open_side {
                "<"
            } else {
                ">"
            });
            let _ = TextOutW(hdc, width - s(PAD) - s(12), text_y, &arrow);
        }
    }
}

fn settings_hit_at(y: i32) -> Option<SettingsHit> {
    let hits = SETTINGS_HITS.take();
    let hit = hits.iter().find(|hit| y >= hit.top && y < hit.bottom).cloned();
    SETTINGS_HITS.set(hits);
    hit
}

fn apply_settings_item(item: SettingsItem) {
    let busy = VIEW.with(|v| v.borrow().as_ref().map(|view| view.settings.busy).unwrap_or(false));
    match item {
        SettingsItem::ShowWidgetOn => toggle_monitors_panel(),
        SettingsItem::ShowLanguage => toggle_languages_panel(),
        SettingsItem::ToggleWidget => emit(Action::ToggleWidget),
        SettingsItem::ToggleStartup => emit(Action::ToggleStartup),
        SettingsItem::ToggleLight => emit(Action::ToggleLight),
        SettingsItem::CycleLowBattery => emit(Action::CycleLowBattery),
        SettingsItem::CopyDeviceReport if !busy => {
            emit(Action::CopyDeviceReport);
            close();
        }
        SettingsItem::CheckUpdates if !busy => {
            emit(Action::CheckUpdates);
            close();
        }
        SettingsItem::Exit => {
            emit(Action::Exit);
            close();
        }
        SettingsItem::MonitorPlace { index, place } => {
            emit(Action::SetMonitorPlacement { index, place });
        }
        SettingsItem::LanguagePick { index } => {
            emit(Action::SetLanguage { index });
        }
        SettingsItem::CopyDeviceReport | SettingsItem::CheckUpdates => {}
    }
}
fn update_settings_hover(window: HWND, y: i32) {
    let hits = SETTINGS_HITS.take();
    let next = hits.iter().position(|hit| y >= hit.top && y < hit.bottom).unwrap_or(usize::MAX);
    let on_show_widget = hits.get(next).is_some_and(|hit| matches!(hit.item, SettingsItem::ShowWidgetOn));
    let on_language = hits.get(next).is_some_and(|hit| matches!(hit.item, SettingsItem::ShowLanguage));
    SETTINGS_HITS.set(hits);
    if SETTINGS_HOVER.get() != next {
        SETTINGS_HOVER.set(next);
        unsafe { let _ = InvalidateRect(Some(window), None, false); }
    }
    unsafe {
        let parent = WINDOW.get();
        if on_show_widget {
            if !parent.is_invalid() { let _ = KillTimer(Some(parent), SETTINGS_CLOSE_TIMER); }
            let _ = KillTimer(Some(window), LANGUAGES_HOVER_TIMER);
            if !point_in_hwnd(LANGUAGES_HWND.get(), {
                let mut cursor = POINT::default();
                let _ = GetCursorPos(&mut cursor);
                cursor
            }) {
                close_languages_panel();
            }
            if !monitors_is_open() {
                let _ = SetTimer(Some(window), MONITORS_HOVER_TIMER, SETTINGS_HOVER_MS, None);
            }
        } else if on_language {
            if !parent.is_invalid() { let _ = KillTimer(Some(parent), SETTINGS_CLOSE_TIMER); }
            let _ = KillTimer(Some(window), MONITORS_HOVER_TIMER);
            if !point_in_hwnd(MONITORS_HWND.get(), {
                let mut cursor = POINT::default();
                let _ = GetCursorPos(&mut cursor);
                cursor
            }) {
                close_monitors_panel();
            }
            if !languages_is_open() {
                let _ = SetTimer(Some(window), LANGUAGES_HOVER_TIMER, SETTINGS_HOVER_MS, None);
            }
        } else {
            let _ = KillTimer(Some(window), MONITORS_HOVER_TIMER);
            let _ = KillTimer(Some(window), LANGUAGES_HOVER_TIMER);
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).is_ok() {
                if !point_in_hwnd(MONITORS_HWND.get(), cursor) {
                    close_monitors_panel();
                }
                if !point_in_hwnd(LANGUAGES_HWND.get(), cursor) {
                    close_languages_panel();
                }
                let _ = InvalidateRect(Some(window), None, false);
            }
        }
    }
}

unsafe extern "system" fn settings_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint_settings(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let point = client_point(lparam);
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                let parent = WINDOW.get();
                if !parent.is_invalid() { let _ = KillTimer(Some(parent), SETTINGS_CLOSE_TIMER); }
                update_settings_hover(window, point.y);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == MONITORS_HOVER_TIMER => {
                let _ = KillTimer(Some(window), MONITORS_HOVER_TIMER);
                let hits = SETTINGS_HITS.take();
                let on_show = hits.get(SETTINGS_HOVER.get()).is_some_and(|hit| matches!(hit.item, SettingsItem::ShowWidgetOn));
                SETTINGS_HITS.set(hits);
                if on_show {
                    open_monitors_panel();
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == LANGUAGES_HOVER_TIMER => {
                let _ = KillTimer(Some(window), LANGUAGES_HOVER_TIMER);
                let hits = SETTINGS_HITS.take();
                let on_language = hits.get(SETTINGS_HOVER.get()).is_some_and(|hit| matches!(hit.item, SettingsItem::ShowLanguage));
                SETTINGS_HITS.set(hits);
                if on_language {
                    open_languages_panel();
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                let _ = KillTimer(Some(window), MONITORS_HOVER_TIMER);
                let _ = KillTimer(Some(window), LANGUAGES_HOVER_TIMER);
                SETTINGS_HOVER.set(usize::MAX);
                let _ = InvalidateRect(Some(window), None, false);
                let parent = WINDOW.get();
                if !parent.is_invalid() {
                    let _ = SetTimer(Some(parent), SETTINGS_CLOSE_TIMER, SETTINGS_CLOSE_MS, None);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let point = client_point(lparam);
                if let Some(hit) = settings_hit_at(point.y) {
                    apply_settings_item(hit.item);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = KillTimer(Some(window), MONITORS_HOVER_TIMER);
                let _ = KillTimer(Some(window), LANGUAGES_HOVER_TIMER);
                if SETTINGS_HWND.get() == window {
                    SETTINGS_HWND.set(HWND(std::ptr::null_mut()));
                }
                close_monitors_panel();
                close_languages_panel();
                SETTINGS_HOVER.set(usize::MAX);
                SETTINGS_HITS.set(Vec::new());
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// Shared geometry for the monitors cascade: one horizontal row per display,
/// equal-width Left/Right/Off columns (shared X across every row).
struct MonitorPlaceGrid {
    row_h: i32,
    /// Equal width for Left / Right / Off (same for every row).
    cell_w: i32,
    /// Left edge of the Left / Right / Off columns.
    col_x: [i32; 3],
}

impl MonitorPlaceGrid {
    fn new(client_right: i32) -> Self {
        let row_h = s(ACTION);
        let label_col = s(PLACE_LABEL_MIN);
        let trailing = s(PLACE_RIGHT_PAD);
        let avail = (client_right - label_col - trailing).max(s(PLACE_CELL_W) * 3);
        // Identical integer widths for all three choice columns.
        let cell_w = avail / 3;
        let col0 = label_col;
        Self {
            row_h,
            cell_w,
            col_x: [col0, col0 + cell_w, col0 + cell_w * 2],
        }
    }

    fn row_top(&self, index: usize) -> i32 {
        index as i32 * self.row_h
    }

    fn cell_rect(&self, row: usize, col: usize) -> RECT {
        let top = self.row_top(row);
        let left = self.col_x[col];
        RECT {
            left,
            top,
            right: left + self.cell_w,
            bottom: top + self.row_h,
        }
    }
}

fn paint_monitors(window: HWND) {
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    let settings = &view.settings;
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() { return }
        let hdc = GetDC(Some(window));
        let memory = CreateCompatibleDC(Some(hdc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: client.right,
                biHeight: -client.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = ReleaseDC(Some(window), hdc);
            return;
        };
        let previous = SelectObject(memory, bitmap.into());
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());
        let body = ui_fonts::ui_regular(-s(12));
        SetBkMode(memory, TRANSPARENT);

        let grid = MonitorPlaceGrid::new(client.right);
        let mut hits = Vec::new();
        let hover = MONITOR_HOVER.get();
        let choices = [
            (DisplayPlacement::Left, tr("Left")),
            (DisplayPlacement::Right, tr("Right")),
            (DisplayPlacement::Off, tr("Off")),
        ];

        if settings.monitors.is_empty() {
            let _ = SelectObject(memory, body.into());
            SetTextColor(memory, COLORREF(theme().icon_muted));
            let text = wide(&tr("All monitors"));
            let _ = TextOutW(memory, s(PAD), (grid.row_h - s(12)) / 2, &text);
        }

        for (index, monitor) in settings.monitors.iter().enumerate() {
            let row_top = grid.row_top(index);
            let row_bottom = row_top + grid.row_h;

            let mut label = monitor.label.clone();
            if !monitor.connected {
                label.push_str(&format!(" ({})", tr("disconnected")));
            }
            let _ = SelectObject(memory, body.into());
            SetTextColor(memory, COLORREF(theme().text));
            let mut label_size = SIZE::default();
            let label_wide = wide(&label);
            let _ = GetTextExtentPoint32W(memory, &label_wide, &mut label_size);
            let label_y = row_top + (grid.row_h - label_size.cy).max(0) / 2;
            let _ = TextOutW(memory, s(PAD), label_y, &label_wide);

            for (col, (place, cell_label)) in choices.iter().enumerate() {
                let rect = grid.cell_rect(index, col);
                let item = SettingsItem::MonitorPlace { index: index as u16, place: *place };
                let hit_index = hits.len();
                let active = monitor.placement == *place;
                // Paint every cell chrome so columns stay a visible aligned grid
                // (selected-only fills read as a diagonal staircase across rows).
                let fill = if hover == hit_index {
                    theme().hover
                } else if active {
                    theme().selected
                } else {
                    theme().cascade_bg
                };
                fill_cell(memory, rect.left, rect.top, rect.right, rect.bottom, fill);
                draw_place_cell(memory, body, &rect, cell_label, active);
                hits.push(SettingsHit {
                    top: row_top,
                    bottom: row_bottom,
                    left: rect.left,
                    right: rect.right,
                    item,
                    expandable: false,
                });
            }
        }

        MONITOR_HITS.set(hits);
        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

fn fill_cell(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(color));
        let rect = RECT { left, top, right, bottom };
        let _ = FillRect(hdc, &rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

fn draw_place_cell(hdc: HDC, font: HFONT, cell: &RECT, label: &str, active: bool) {
    unsafe {
        let _ = SelectObject(hdc, font.into());
        SetTextColor(hdc, if active { crate::theme::chrome_accent() } else { COLORREF(theme().text_secondary) });
        // Center label (+ optical ✓) manually: Unicode check advance is wider than its
        // ink, so measuring the glyph left-biases the visible mark inside the cell.
        let label_wide = wide(label);
        let mut label_size = SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &label_wide, &mut label_size);
        let check_gap = s(PLACE_CHECK_GAP);
        let check_w = s(PLACE_CHECK_W);
        let content_w = if active {
            label_size.cx + check_gap + check_w
        } else {
            label_size.cx
        };
        let cell_w = (cell.right - cell.left).max(0);
        let cell_h = (cell.bottom - cell.top).max(0);
        let x = cell.left + (cell_w - content_w).max(0) / 2;
        let y = cell.top + (cell_h - label_size.cy).max(0) / 2;
        let _ = TextOutW(hdc, x, y, &label_wide);
        if active {
            let mark = wide("✓");
            let _ = TextOutW(hdc, x + label_size.cx + check_gap, y, &mark);
        }
    }
}

fn monitors_hit_at(x: i32, y: i32) -> Option<SettingsHit> {
    let hits = MONITOR_HITS.take();
    let hit = hits.iter().find(|hit| {
        y >= hit.top && y < hit.bottom
            && (hit.right <= 0 || (x >= hit.left && x < hit.right))
    }).cloned();
    MONITOR_HITS.set(hits);
    hit
}

fn update_monitors_hover(window: HWND, x: i32, y: i32) {
    let hits = MONITOR_HITS.take();
    let next = hits.iter().position(|hit| {
        y >= hit.top && y < hit.bottom
            && (hit.right <= 0 || (x >= hit.left && x < hit.right))
    }).unwrap_or(usize::MAX);
    MONITOR_HITS.set(hits);
    if MONITOR_HOVER.get() == next { return }
    MONITOR_HOVER.set(next);
    unsafe { let _ = InvalidateRect(Some(window), None, false); }
}

unsafe extern "system" fn monitors_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint_monitors(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let point = client_point(lparam);
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                let parent = WINDOW.get();
                if !parent.is_invalid() { let _ = KillTimer(Some(parent), SETTINGS_CLOSE_TIMER); }
                update_monitors_hover(window, point.x, point.y);
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                MONITOR_HOVER.set(usize::MAX);
                let _ = InvalidateRect(Some(window), None, false);
                let parent = WINDOW.get();
                if !parent.is_invalid() {
                    let _ = SetTimer(Some(parent), SETTINGS_CLOSE_TIMER, SETTINGS_CLOSE_MS, None);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let point = client_point(lparam);
                if let Some(hit) = monitors_hit_at(point.x, point.y) {
                    apply_settings_item(hit.item);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                if MONITORS_HWND.get() == window {
                    MONITORS_HWND.set(HWND(std::ptr::null_mut()));
                }
                MONITOR_HOVER.set(usize::MAX);
                MONITOR_HITS.set(Vec::new());
                if !languages_is_open() {
                    SETTINGS_EXPANDED.set(false);
                }
                let settings = SETTINGS_HWND.get();
                if !settings.is_invalid() {
                    let _ = InvalidateRect(Some(settings), None, false);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

fn paint_languages(window: HWND) {
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    let selected = view.settings.language.clone();
    let choices = wireless_battery::i18n::language_menu_choices();
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() { return }
        let hdc = GetDC(Some(window));
        let memory = CreateCompatibleDC(Some(hdc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: client.right,
                biHeight: -client.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = ReleaseDC(Some(window), hdc);
            return;
        };
        let previous = SelectObject(memory, bitmap.into());
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());
        let body = ui_fonts::ui_regular(-s(13));
        SetBkMode(memory, TRANSPARENT);
        let mut hits = Vec::new();
        let hover = LANGUAGE_HOVER.get();
        let check_x = check_column_x(memory, body, choices.iter().map(|(_, name)| name.as_str()));
        for (index, (code, name)) in choices.into_iter().enumerate() {
            let y = index as i32 * s(ACTION);
            let active = code.eq_ignore_ascii_case(selected.trim())
                || (code == "auto" && wireless_battery::i18n::is_auto_choice(&selected));
            if hover == index {
                fill_hover(memory, y, s(ACTION), client.right);
            } else if active {
                fill_cell(memory, 0, y, client.right, y + s(ACTION), theme().selected);
            }
            draw_settings_row(
                memory, body, y, &name, active, false, client.right,
                false, false, check_x,
            );
            hits.push(SettingsHit {
                top: y,
                bottom: y + s(ACTION),
                left: 0,
                right: 0,
                item: SettingsItem::LanguagePick { index: index as u16 },
                expandable: false,
            });
        }
        LANGUAGE_HITS.set(hits);
        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

fn languages_hit_at(y: i32) -> Option<SettingsHit> {
    let hits = LANGUAGE_HITS.take();
    let hit = hits.iter().find(|hit| y >= hit.top && y < hit.bottom).cloned();
    LANGUAGE_HITS.set(hits);
    hit
}

fn update_languages_hover(window: HWND, y: i32) {
    let hits = LANGUAGE_HITS.take();
    let next = hits.iter().position(|hit| y >= hit.top && y < hit.bottom).unwrap_or(usize::MAX);
    LANGUAGE_HITS.set(hits);
    if LANGUAGE_HOVER.get() == next { return }
    LANGUAGE_HOVER.set(next);
    unsafe { let _ = InvalidateRect(Some(window), None, false); }
}

unsafe extern "system" fn languages_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint_languages(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let point = client_point(lparam);
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                let parent = WINDOW.get();
                if !parent.is_invalid() { let _ = KillTimer(Some(parent), SETTINGS_CLOSE_TIMER); }
                update_languages_hover(window, point.y);
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                LANGUAGE_HOVER.set(usize::MAX);
                let _ = InvalidateRect(Some(window), None, false);
                let parent = WINDOW.get();
                if !parent.is_invalid() {
                    let _ = SetTimer(Some(parent), SETTINGS_CLOSE_TIMER, SETTINGS_CLOSE_MS, None);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let point = client_point(lparam);
                if let Some(hit) = languages_hit_at(point.y) {
                    apply_settings_item(hit.item);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                if LANGUAGES_HWND.get() == window {
                    LANGUAGES_HWND.set(HWND(std::ptr::null_mut()));
                }
                LANGUAGE_HOVER.set(usize::MAX);
                LANGUAGE_HITS.set(Vec::new());
                if !monitors_is_open() {
                    SETTINGS_EXPANDED.set(false);
                }
                let settings = SETTINGS_HWND.get();
                if !settings.is_invalid() {
                    let _ = InvalidateRect(Some(settings), None, false);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

unsafe extern "system" fn flyout_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                if let Some(view) = VIEW.with(|v| v.borrow().clone()) {
                    paint(window, &view.readings, &view.hidden, view.low_battery, &view.settings);
                }
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => {
                let hdc = HDC(wparam.0 as *mut _);
                SetTextColor(hdc, COLORREF(theme().text));
                SetBkColor(hdc, COLORREF(theme().edit_bg));
                LRESULT(edit_brush().0 as isize)
            }
            WM_EDIT_SAVE => {
                save_edit();
                LRESULT(0)
            }
            WM_EDIT_CANCEL => {
                cancel_edit();
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == OUTSIDE_TIMER => {
                close_if_clicked_outside();
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == SETTINGS_HOVER_TIMER => {
                let _ = KillTimer(Some(window), SETTINGS_HOVER_TIMER);
                if SETTINGS_ARMED.get() {
                    open_settings_panel();
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == SETTINGS_CLOSE_TIMER => {
                let _ = KillTimer(Some(window), SETTINGS_CLOSE_TIMER);
                let mut cursor = POINT::default();
                let _ = GetCursorPos(&mut cursor);
                let on_settings_row = is_settings_row({
                    let mut client = cursor;
                    let _ = ScreenToClient(window, &mut client);
                    client
                });
                if !point_inside_ui(cursor)
                    || (!on_settings_row
                        && !point_in_hwnd(SETTINGS_HWND.get(), cursor)
                        && !point_in_hwnd(MONITORS_HWND.get(), cursor)
                        && !point_in_hwnd(LANGUAGES_HWND.get(), cursor))
                {
                    close_settings_panel();
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let point = client_point(lparam);
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                if ROW_DRAG.with(|d| d.borrow().is_some()) {
                    let _ = update_row_drag(window, point);
                } else {
                    update_hover(window, point);
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                if HOVER.get() != usize::MAX {
                    HOVER.set(usize::MAX);
                    let _ = InvalidateRect(Some(window), None, false);
                }
                if settings_is_open() {
                    let _ = SetTimer(Some(window), SETTINGS_CLOSE_TIMER, SETTINGS_CLOSE_MS, None);
                } else {
                    SETTINGS_ARMED.set(false);
                    let _ = KillTimer(Some(window), SETTINGS_HOVER_TIMER);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let point = client_point(lparam);
                if editing() {
                    // Save/cancel run on button-up only. Ending edit here would clear
                    // EDIT before WM_LBUTTONUP, and the same click would then hit the
                    // idle pencil/eye handlers (re-open rename / toggle visibility).
                    LRESULT(0)
                } else if let Some(row) = hit_row(point) {
                    if row.chrome.is_some() {
                        LRESULT(0)
                    } else {
                        let on_pencil = row.pencil.is_some_and(|r| point_in_rect(point, r));
                        let on_eye = row.eye.is_some_and(|r| point_in_rect(point, r));
                        if let Some(key) = row.device_key.clone() {
                            if on_pencil || on_eye {
                                // Handled on button-up so click stays precise.
                                LRESULT(0)
                            } else {
                                begin_row_drag(key, point, row.top);
                                let _ = SetCapture(window);
                                LRESULT(0)
                            }
                        } else {
                            LRESULT(0)
                        }
                    }
                } else {
                    LRESULT(0)
                }
            }
            WM_RBUTTONUP => {
                // Capture routes outside right-clicks here; dismiss like left-click away
                // without touching an in-progress row reorder (left-button drag).
                let point = client_point(lparam);
                let mut client = RECT::default();
                let _ = GetClientRect(window, &mut client);
                if point.x < 0 || point.y < 0 || point.x >= client.right || point.y >= client.bottom {
                    if dragging_row() {
                        return LRESULT(0);
                    }
                    if !point_inside_ui({
                        let mut screen = point;
                        let _ = ClientToScreen(window, &mut screen);
                        screen
                    }) {
                        if editing() {
                            cancel_edit();
                        } else if !PINNED.get() {
                            close();
                        }
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let point = client_point(lparam);
                let mut client = RECT::default();
                let _ = GetClientRect(window, &mut client);
                if point.x < 0 || point.y < 0 || point.x >= client.right || point.y >= client.bottom {
                    // Commit reorder even if the pointer is released slightly outside the card.
                    if ROW_DRAG.with(|d| d.borrow().as_ref().is_some_and(|drag| drag.active)) {
                        let _ = finish_row_drag(window);
                        LRESULT(0)
                    } else {
                        ROW_DRAG.with(|d| *d.borrow_mut() = None);
                        INSERT_Y.set(-1);
                        if !point_inside_ui({
                            let mut screen = point;
                            let _ = ClientToScreen(window, &mut screen);
                            screen
                        }) {
                            if editing() {
                                cancel_edit();
                            } else if !PINNED.get() {
                                close();
                            }
                        }
                        LRESULT(0)
                    }
                } else if let Some(ChromeHit::Close) = hit_row(point).and_then(|r| r.chrome) {
                    close();
                    LRESULT(0)
                } else if let Some(ChromeHit::Pin) = hit_row(point).and_then(|r| r.chrome) {
                    PINNED.set(!PINNED.get());
                    let _ = InvalidateRect(Some(window), None, false);
                    LRESULT(0)
                } else if editing() {
                    // ✓ / ✗ (and click-away) while renaming — consume this up fully so
                    // idle pencil/eye dispatch below never sees the same click.
                    if let Some(row) = hit_row(point) {
                        let on_pencil = row.pencil.is_some_and(|r| point_in_rect(point, r));
                        let on_eye = row.eye.is_some_and(|r| point_in_rect(point, r));
                        let edit_hwnd = EDIT.with(|e| e.borrow().as_ref().map(|s| s.hwnd));
                        let on_edit = edit_hwnd.is_some_and(|hwnd| {
                            let mut rect = RECT::default();
                            GetClientRect(hwnd, &mut rect).is_ok() && {
                                let mut tl = POINT { x: rect.left, y: rect.top };
                                let mut br = POINT { x: rect.right, y: rect.bottom };
                                let _ = ClientToScreen(hwnd, &mut tl);
                                let _ = ClientToScreen(hwnd, &mut br);
                                let mut screen = point;
                                let _ = ClientToScreen(window, &mut screen);
                                screen.x >= tl.x && screen.x < br.x && screen.y >= tl.y && screen.y < br.y
                            }
                        });
                        if on_pencil {
                            save_edit();
                        } else if on_eye || !on_edit {
                            cancel_edit();
                        }
                    } else {
                        cancel_edit();
                    }
                    LRESULT(0)
                } else if dragging_row() {
                    match finish_row_drag(window) {
                        Some(click_key) => {
                            // Click without drag movement — open chart, unless eye/pencil.
                            if let Some(row) = hit_row(point) {
                                if row.pencil.is_some_and(|r| point_in_rect(point, r)) {
                                    let name = VIEW.with(|v| {
                                        v.borrow().as_ref()
                                            .and_then(|view| view.readings.iter().find(|r| r.key == click_key))
                                            .map(|r| r.name.clone())
                                            .unwrap_or_default()
                                    });
                                    begin_edit(window, &click_key, &name, row.top);
                                    LRESULT(0)
                                } else if row.eye.is_some_and(|r| point_in_rect(point, r)) {
                                    emit(Action::ToggleVisibility(click_key));
                                    if !settings_is_open() && !cascade_is_open() {
                                        let _ = SetCapture(window);
                                    }
                                    LRESULT(0)
                                } else {
                                    let owner = GetWindow(window, GW_OWNER).unwrap_or(window);
                                    let devices = VIEW.with(|v| v.borrow().as_ref().map(|view| view.readings.clone()).unwrap_or_default());
                                    close();
                                    chart::open(owner, &click_key, &devices);
                                    LRESULT(0)
                                }
                            } else {
                                LRESULT(0)
                            }
                        }
                        None => {
                            // Active reorder committed — do not also fire footer actions under the cursor.
                            LRESULT(0)
                        }
                    }
                } else if ROW_DRAG.with(|d| d.borrow().is_none()) {
                    // No pending drag — handle footer / non-device rows.
                    if let Some(row) = hit_row(point) {
                        if row.pencil.is_some_and(|r| point_in_rect(point, r)) {
                            if let Some(key) = row.device_key.clone() {
                                let name = VIEW.with(|v| {
                                    v.borrow().as_ref()
                                        .and_then(|view| view.readings.iter().find(|r| r.key == key))
                                        .map(|r| r.name.clone())
                                        .unwrap_or_default()
                                });
                                begin_edit(window, &key, &name, row.top);
                            }
                            LRESULT(0)
                        } else if row.eye.is_some_and(|eye| point_in_rect(point, eye)) {
                            if let Some(key) = row.device_key {
                                emit(Action::ToggleVisibility(key));
                                if !settings_is_open() && !cascade_is_open() {
                                    let _ = SetCapture(window);
                                }
                            }
                            LRESULT(0)
                        } else if row.action.is_none() && is_settings_row(point) {
                            SETTINGS_ARMED.set(true);
                            open_settings_panel();
                            LRESULT(0)
                        } else if let Some(action) = row.action {
                            let keep_open = matches!(
                                action,
                                Action::Refresh
                                    | Action::CycleLowBattery
                                    | Action::ToggleStartup
                                    | Action::ToggleLight
                                    | Action::ToggleWidget
                                    | Action::SetMonitorPlacement { .. }
                                    | Action::SetLanguage { .. }
                                    | Action::ToggleVisibility(_)
                                    | Action::RenameDevice { .. }
                                    | Action::Reorder(_)
                            );
                            emit(action);
                            if keep_open {
                                if !settings_is_open() && !cascade_is_open() {
                                    let _ = SetCapture(window);
                                }
                            } else {
                                close();
                            }
                            LRESULT(0)
                        } else {
                            LRESULT(0)
                        }
                    } else {
                        LRESULT(0)
                    }
                } else {
                    LRESULT(0)
                }
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                if editing() {
                    cancel_edit();
                } else if settings_is_open() {
                    close_settings_panel();
                } else {
                    close();
                }
                LRESULT(0)
            }
            WM_ACTIVATE if wparam.0 as u32 & 0xffff == WA_INACTIVE => {
                if editing() {
                    // Keep flyout open while the child EDIT holds focus transitions.
                } else if PINNED.get() {
                    // Pinned flyout stays open on outside focus loss.
                } else if !modal_keep_open() && !settings_is_open() {
                    close();
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                destroy_edit(false);
                ROW_DRAG.with(|d| *d.borrow_mut() = None);
                INSERT_Y.set(-1);
                let _ = KillTimer(Some(window), OUTSIDE_TIMER);
                let _ = KillTimer(Some(window), SETTINGS_HOVER_TIMER);
                let _ = KillTimer(Some(window), SETTINGS_CLOSE_TIMER);
                if GetCapture() == window { let _ = ReleaseCapture(); }
                destroy_tip();
                close_settings_panel();
                WINDOW.set(HWND(std::ptr::null_mut()));
                HOVER.set(usize::MAX);
                ACTION_TX.set(None);
                VIEW.with(|view| *view.borrow_mut() = None);
                CHART_HITS.set(Vec::new());
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// Cursor point, or (0,0) if unavailable — used so setup UI lands on the active monitor.
fn setup_anchor_point() -> POINT {
    let mut cursor = POINT::default();
    unsafe {
        if GetCursorPos(&mut cursor).is_ok() {
            return cursor;
        }
    }
    POINT { x: 0, y: 0 }
}

/// Center a `width`×`height` window in the work area of the monitor under the cursor.
fn center_on_cursor_monitor(width: i32, height: i32) -> (i32, i32) {
    let area = work_area_at(setup_anchor_point());
    let margin = 8;
    let x = ((area.left + area.right) - width) / 2;
    let y = ((area.top + area.bottom) - height) / 2;
    let max_x = (area.right - margin - width).max(area.left + margin);
    let max_y = (area.bottom - margin - height).max(area.top + margin);
    (x.clamp(area.left + margin, max_x), y.clamp(area.top + margin, max_y))
}

fn dpi_at_cursor() -> i32 {
    dpi::effective_at_point(setup_anchor_point())
}

/// Tiny host on the cursor's monitor (legacy owner for setup modal EnableWindow).
fn setup_message_host() -> Option<HWND> {
    unsafe {
        let (x, y) = center_on_cursor_monitor(8, 8);
        let instance = GetModuleHandleW(None).ok();
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("STATIC"),
            None,
            WS_POPUP,
            x, y, 8, 8,
            None, None, instance.map(|h| h.into()), None,
        )
        .ok()
    }
}

fn destroy_setup_host(host: Option<HWND>) {
    if let Some(hwnd) = host.filter(|h| !h.is_invalid()) {
        unsafe {
            if IsWindow(Some(hwnd)).as_bool() {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

/// Guided setup: intro → unplug → plug → listen → exact percent 1–100 → save profile.
pub fn run_setup_wizard(_owner: HWND) -> Option<String> {
    // Close the flyout first so it doesn't steal focus from the guided dialogs.
    close();
    let host = setup_message_host();
    let owner = host.unwrap_or_default();
    let result = (|| {
        if !setup_ask_ok(owner, &tr("This guided setup finds a battery report for an unsupported device.\n\nMake sure the device is connected now.\n\nClick OK to continue.")) {
            return None;
        }
        if !setup_ask_ok(owner, &tr("Unplug the device (or remove the dongle).\n\nWhen it is unplugged, click OK.")) {
            return None;
        }
        if !setup_ask_ok(owner, &tr("Plug the device or dongle back in.\n\nWhen it is connected, click OK.")) {
            return None;
        }

        let frames = capture_with_progress(owner);
        if frames.is_empty() {
            setup_info(owner, &tr("No device signal was found.\nTry again with the device powered and the dongle plugged in."));
            return None;
        }

        // Pick the strongest candidate quietly — never show raw HID/hex to the user.
        let pick = frames.first()?.clone();
        let percent = prompt_percent(owner)?;
        let suggestions = setup::suggest_offsets(&pick, percent);
        let (offset, scale) = suggestions.first().copied().unwrap_or((pick.bytes.len().saturating_sub(1).min(6), 1.0));
        let name = format!("{:04X}:{:04X}", pick.vid, pick.pid);
        let profile = setup::profile_from_frame(&pick, &name, offset, scale);
        if setup::upsert_profile(profile.clone()) {
            Some(format!("{} · {}%", tr("Device added"), percent))
        } else {
            None
        }
    })();
    destroy_setup_host(host);
    result
}

/// Dark flyout-styled OK dialog, centered on the cursor monitor.
pub fn show_info_dialog(message: &str) {
    let _ = themed_dialog(message, DialogButtons::Ok);
}

/// Dark flyout-styled OK/Cancel dialog. Returns true when OK is chosen.
pub fn show_confirm_dialog(message: &str) -> bool {
    themed_dialog(message, DialogButtons::OkCancel)
}

fn setup_ask_ok(_owner: HWND, message: &str) -> bool {
    themed_dialog(message, DialogButtons::OkCancel)
}

fn setup_info(_owner: HWND, message: &str) {
    let _ = themed_dialog(message, DialogButtons::Ok);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogButtons {
    Ok,
    OkCancel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogHover {
    None,
    Primary,
    Secondary,
    Close,
}

#[derive(Clone)]
struct ThemedDialogState {
    message: String,
    buttons: DialogButtons,
    hover: DialogHover,
    primary: RECT,
    secondary: RECT,
    close: RECT,
    accepted: bool,
    done: bool,
}

thread_local! {
    static THEMED: RefCell<Option<ThemedDialogState>> = const { RefCell::new(None) };
    static PROGRESS_LABEL: RefCell<String> = const { RefCell::new(String::new()) };
    static PROGRESS_ELAPSED: Cell<u32> = const { Cell::new(0) };
    static PROGRESS_TOTAL: Cell<u32> = const { Cell::new(1) };
    static PERCENT_HOVER: Cell<u8> = const { Cell::new(0) };
    static PERCENT_OK_R: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static PERCENT_CANCEL_R: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static PERCENT_CLOSE_R: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
}

fn empty_rect() -> RECT {
    RECT { left: 0, top: 0, right: 0, bottom: 0 }
}

fn dialog_face_font(size: i32, weight: i32) -> HFONT {
    ui_fonts::ui(-size, weight)
}

fn text_metrics_height(hdc: HDC) -> i32 {
    unsafe {
        let mut tm = TEXTMETRICW::default();
        if GetTextMetricsW(hdc, &mut tm).as_bool() {
            tm.tmHeight.max(1)
        } else {
            s(14)
        }
    }
}

fn auto_line_height(hdc: HDC) -> i32 {
    let h = text_metrics_height(hdc);
    (h * 135 + 50) / 100
}

fn wrap_lines(hdc: HDC, text: &str, max_w: i32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            out.push(String::new());
            continue;
        }
        let words: Vec<&str> = paragraph.split_whitespace().collect();
        if words.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in words {
            let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if measure_text(hdc, &candidate) <= max_w || line.is_empty() {
                line = candidate;
            } else {
                out.push(line);
                line = word.to_owned();
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

fn measure_wrapped(hdc: HDC, text: &str, max_w: i32) -> i32 {
    let lines = wrap_lines(hdc, text, max_w);
    if lines.is_empty() { return 0; }
    let lh = auto_line_height(hdc);
    let para_gap = lh / 4;
    let mut h = 0;
    for (i, line) in lines.iter().enumerate() {
        if i > 0 && line.is_empty() {
            h += para_gap;
        }
        h += lh;
    }
    h
}

fn draw_wrapped(hdc: HDC, text: &str, rc: RECT) {
    unsafe {
        let max_w = (rc.right - rc.left).max(1);
        let lines = wrap_lines(hdc, text, max_w);
        let lh = auto_line_height(hdc);
        let para_gap = lh / 4;
        let mut y = rc.top;
        for (i, line) in lines.iter().enumerate() {
            if i > 0 && line.is_empty() {
                y += para_gap;
                continue;
            }
            if y + lh > rc.bottom { break; }
            if !line.is_empty() {
                let w = wide(line);
                let _ = TextOutW(hdc, rc.left, y, &w);
            }
            y += lh;
        }
    }
}

fn fill_round_rect(hdc: HDC, rc: RECT, radius: i32, fill: COLORREF, border: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, 1, border);
        let old_brush = SelectObject(hdc, brush.into());
        let old_pen = SelectObject(hdc, pen.into());
        let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old_pen);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());
    }
}

fn draw_mint_button(hdc: HDC, font: HFONT, rc: RECT, label: &str, primary: bool, hovered: bool) {
    unsafe {
        let radius = s(10).max(2);
        let (fill, border, text_color) = if primary {
            let mint = colorref(MINT);
            let fill = if hovered {
                colorref([0x88, 0xE8, 0xBB])
            } else {
                mint
            };
            (fill, fill, COLORREF(0x00_12_12_12))
        } else {
            let fill = if hovered { COLORREF(theme().hover) } else { COLORREF(theme().button) };
            (fill, COLORREF(theme().border), COLORREF(theme().icon_muted))
        };
        fill_round_rect(hdc, rc, radius, fill, border);
        let _ = SelectObject(hdc, font.into());
        SetTextColor(hdc, text_color);
        SetBkMode(hdc, TRANSPARENT);
        let text = wide(label);
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(hdc, &text, &mut size);
        let x = rc.left + ((rc.right - rc.left) - size.cx) / 2;
        let y = rc.top + ((rc.bottom - rc.top) - size.cy) / 2;
        let _ = TextOutW(hdc, x, y, &text);
    }
}

fn draw_dialog_chrome(
    hdc: HDC,
    client: RECT,
    title_font: HFONT,
    body_font: HFONT,
    _icons: HFONT,
    message: &str,
    buttons: DialogButtons,
    hover: DialogHover,
) -> (RECT, RECT, RECT) {
    unsafe {
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let _ = FillRect(hdc, &client, bg);
        let _ = DeleteObject(bg.into());
        SetBkMode(hdc, TRANSPARENT);

        let header_h = s(HEADER);
        draw_row_divider(hdc, header_h - 1, client.right);

        let brand = s(16);
        crate::app_icon::draw(hdc, s(PAD), (header_h - brand) / 2, brand);
        let _ = SelectObject(hdc, title_font.into());
        SetTextColor(hdc, COLORREF(theme().text));
        let title = wide("Wireless Battery");
        let _ = TextOutW(hdc, s(PAD) + s(ICON_COL), (header_h - s(13)) / 2, &title);

        let btn = s(28);
        let close = RECT {
            left: client.right - s(PAD) - btn,
            top: (header_h - btn) / 2,
            right: client.right - s(PAD),
            bottom: (header_h - btn) / 2 + btn,
        };
        let close_color = if hover == DialogHover::Close {
            colorref(CORAL)
        } else {
            COLORREF(theme().icon_muted)
        };
        icons::draw(hdc, Icon::Close, close.left + (btn - s(16)) / 2, close.top + (btn - s(16)) / 2, s(16), close_color);

        let msg_left = s(PAD);
        let msg_top = header_h + s(PAD);
        let msg_right = client.right - s(PAD);
        let msg_bottom = client.bottom - s(PAD) - s(DIALOG_BTN_H) - s(PAD);
        let _ = SelectObject(hdc, body_font.into());
        SetTextColor(hdc, COLORREF(theme().icon));
        draw_wrapped(hdc, message, RECT { left: msg_left, top: msg_top, right: msg_right, bottom: msg_bottom });

        let btn_w = s(DIALOG_BTN_W);
        let btn_h = s(DIALOG_BTN_H);
        let btn_y = client.bottom - s(PAD) - btn_h;
        let primary = RECT {
            left: client.right - s(PAD) - btn_w,
            top: btn_y,
            right: client.right - s(PAD),
            bottom: btn_y + btn_h,
        };
        let secondary = if buttons == DialogButtons::OkCancel {
            RECT {
                left: primary.left - s(8) - btn_w,
                top: btn_y,
                right: primary.left - s(8),
                bottom: btn_y + btn_h,
            }
        } else {
            empty_rect()
        };

        draw_mint_button(hdc, body_font, primary, "OK", true, hover == DialogHover::Primary);
        if buttons == DialogButtons::OkCancel {
            draw_mint_button(
                hdc,
                body_font,
                secondary,
                &tr("Cancel"),
                false,
                hover == DialogHover::Secondary,
            );
        }

        // No perimeter stroke — CS_DROPSHADOW / DWM lift the dialog.

        (primary, secondary, close)
    }
}

fn paint_themed_dialog(window: HWND) {
    let Some(state) = THEMED.with(|t| t.borrow().clone()) else { return };
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() {
            return;
        }
        let hdc = GetDC(Some(window));
        let memory = CreateCompatibleDC(Some(hdc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: client.right,
                biHeight: -client.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = ReleaseDC(Some(window), hdc);
            return;
        };
        let previous = SelectObject(memory, bitmap.into());
        let title = dialog_face_font(s(15), FW_SEMIBOLD.0 as i32);
        let body = dialog_face_font(s(14), FW_NORMAL.0 as i32);
        let icons = icon_font(s(16));
        let (primary, secondary, close) = draw_dialog_chrome(
            memory, client, title, body, icons, &state.message, state.buttons, state.hover,
        );
        THEMED.with(|t| {
            if let Some(st) = t.borrow_mut().as_mut() {
                st.primary = primary;
                st.secondary = secondary;
                st.close = close;
            }
        });
        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteObject(icons.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

fn themed_dialog_hit(point: POINT) -> DialogHover {
    THEMED.with(|t| {
        let slot = t.borrow();
        let Some(st) = slot.as_ref() else { return DialogHover::None };
        if point_in_rect(point, st.close) {
            DialogHover::Close
        } else if point_in_rect(point, st.primary) {
            DialogHover::Primary
        } else if st.buttons == DialogButtons::OkCancel && point_in_rect(point, st.secondary) {
            DialogHover::Secondary
        } else {
            DialogHover::None
        }
    })
}

fn finish_themed_dialog(window: HWND, accepted: bool) {
    THEMED.with(|t| {
        if let Some(st) = t.borrow_mut().as_mut() {
            st.accepted = accepted;
            st.done = true;
        }
    });
    unsafe {
        let _ = DestroyWindow(window);
    }
}

fn themed_dialog(message: &str, buttons: DialogButtons) -> bool {
    unsafe {
        let prev_dpi = DPI.replace(dpi_at_cursor());
        THEMED.with(|t| {
            *t.borrow_mut() = Some(ThemedDialogState {
                message: message.to_owned(),
                buttons,
                hover: DialogHover::None,
                primary: empty_rect(),
                secondary: empty_rect(),
                close: empty_rect(),
                accepted: false,
                done: false,
            });
        });

        let instance = GetModuleHandleW(None).ok();
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let brand = crate::app_icon::load();
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS | CS_DROPSHADOW,
            lpfnWndProc: Some(themed_dialog_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: SETUP_DIALOG_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&class);

        let body = dialog_face_font(s(14), FW_NORMAL.0 as i32);
        let hdc = GetDC(None);
        let _ = SelectObject(hdc, body.into());
        let width = s(420);
        let text_w = width - s(PAD) * 2;
        let text_h = measure_wrapped(hdc, message, text_w).max(s(48));
        let _ = ReleaseDC(None, hdc);
        let _ = DeleteObject(body.into());
        let height = s(HEADER) + s(PAD) + text_h + s(PAD) + s(DIALOG_BTN_H) + s(PAD);
        let (x, y) = center_on_cursor_monitor(width, height);

        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            SETUP_DIALOG_CLASS,
            None,
            WS_POPUP,
            x, y, width, height,
            None, None, instance.map(|h| h.into()), None,
        ) else {
            DPI.set(prev_dpi);
            THEMED.with(|t| *t.borrow_mut() = None);
            return false;
        };
        apply_round_corners(window, width, height);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), x, y, width, height, SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(window);
        let _ = InvalidateRect(Some(window), None, false);

        let mut message_msg = MSG::default();
        while THEMED.with(|t| t.borrow().as_ref().is_some_and(|st| !st.done))
            && GetMessageW(&mut message_msg, None, 0, 0).0 > 0
        {
            let _ = TranslateMessage(&message_msg);
            DispatchMessageW(&message_msg);
            if !IsWindow(Some(window)).as_bool() {
                break;
            }
        }

        if IsWindow(Some(window)).as_bool() {
            let _ = DestroyWindow(window);
        }
        let accepted = THEMED.with(|t| t.borrow().as_ref().is_some_and(|st| st.accepted));
        THEMED.with(|t| *t.borrow_mut() = None);
        DPI.set(prev_dpi);
        accepted
    }
}

unsafe extern "system" fn themed_dialog_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint_themed_dialog(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let point = client_point(lparam);
                let hit = themed_dialog_hit(point);
                let changed = THEMED.with(|t| {
                    if let Some(st) = t.borrow_mut().as_mut() {
                        if st.hover != hit {
                            st.hover = hit;
                            return true;
                        }
                    }
                    false
                });
                if changed {
                    let _ = InvalidateRect(Some(window), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let point = client_point(lparam);
                let close = THEMED.with(|t| {
                    t.borrow().as_ref().map(|st| st.close).unwrap_or_else(empty_rect)
                });
                if point_in_header(point) && !point_in_rect(point, close) {
                    begin_caption_drag(window);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                match themed_dialog_hit(client_point(lparam)) {
                    DialogHover::Primary => finish_themed_dialog(window, true),
                    DialogHover::Secondary | DialogHover::Close => finish_themed_dialog(window, false),
                    DialogHover::None => {}
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_RETURN.0 as usize => {
                finish_themed_dialog(window, true);
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                let cancelable = THEMED.with(|t| {
                    t.borrow().as_ref().is_some_and(|st| st.buttons == DialogButtons::OkCancel)
                });
                finish_themed_dialog(window, !cancelable);
                LRESULT(0)
            }
            WM_CLOSE => {
                finish_themed_dialog(window, false);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

fn capture_with_progress(owner: HWND) -> Vec<setup::CapturedFrame> {
    use std::sync::{Arc, Mutex};

    unsafe {
        let prev_dpi = DPI.replace(dpi_at_cursor());
        let instance = GetModuleHandleW(None).ok();
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let brand = crate::app_icon::load();
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(setup_progress_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: SETUP_PROGRESS_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&class);

        let total = setup::CAPTURE_SECS as u32;
        PROGRESS_TOTAL.set(total.max(1));
        PROGRESS_ELAPSED.set(0);
        PROGRESS_LABEL.with(|t| {
            *t.borrow_mut() = trf(
                "Listening for battery reports... {elapsed}/{total} s",
                &[("elapsed", "0"), ("total", &total.to_string())],
            );
        });

        let width = s(420);
        let height = s(HEADER) + s(96);
        let (x, y) = center_on_cursor_monitor(width, height);
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            SETUP_PROGRESS_CLASS,
            None,
            WS_POPUP,
            x, y, width, height,
            None, None, instance.map(|h| h.into()), None,
        ) else {
            DPI.set(prev_dpi);
            return setup::capture(None);
        };
        apply_round_corners(window, width, height);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), x, y, width, height, SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(window);
        let _ = EnableWindow(owner, false);

        let frames_slot: Arc<Mutex<Option<Vec<setup::CapturedFrame>>>> = Arc::new(Mutex::new(None));
        let frames_worker = Arc::clone(&frames_slot);
        let progress_hwnd = window.0 as usize;
        std::thread::spawn(move || {
            let hwnd = HWND(progress_hwnd as *mut _);
            let frames = setup::capture(Some(&|elapsed| {
                let _ = PostMessageW(Some(hwnd), WM_SETUP_PROGRESS, WPARAM(elapsed as usize), LPARAM(0));
            }));
            if let Ok(mut slot) = frames_worker.lock() {
                *slot = Some(frames);
            }
            let _ = PostMessageW(Some(hwnd), WM_SETUP_DONE, WPARAM(0), LPARAM(0));
        });

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_SETUP_DONE {
                break;
            }
            if message.message == WM_SETUP_PROGRESS {
                let elapsed = message.wParam.0 as u32;
                PROGRESS_ELAPSED.set(elapsed);
                PROGRESS_LABEL.with(|t| {
                    *t.borrow_mut() = trf(
                        "Listening for battery reports... {elapsed}/{total} s",
                        &[("elapsed", &elapsed.to_string()), ("total", &total.to_string())],
                    );
                });
                let _ = InvalidateRect(Some(window), None, false);
                continue;
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
            if !IsWindow(Some(window)).as_bool() {
                break;
            }
        }

        let _ = EnableWindow(owner, true);
        let _ = SetForegroundWindow(owner);
        if IsWindow(Some(window)).as_bool() {
            let _ = DestroyWindow(window);
        }
        DPI.set(prev_dpi);
        frames_slot.lock().ok().and_then(|mut g| g.take()).unwrap_or_default()
    }
}

fn paint_setup_progress(window: HWND) {
    let label = PROGRESS_LABEL.with(|t| t.borrow().clone());
    let elapsed = PROGRESS_ELAPSED.get();
    let total = PROGRESS_TOTAL.get().max(1);
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() {
            return;
        }
        let hdc = GetDC(Some(window));
        let memory = CreateCompatibleDC(Some(hdc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: client.right,
                biHeight: -client.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = ReleaseDC(Some(window), hdc);
            return;
        };
        let previous = SelectObject(memory, bitmap.into());
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());
        SetBkMode(memory, TRANSPARENT);

        let title = dialog_face_font(s(15), FW_SEMIBOLD.0 as i32);
        let body = dialog_face_font(s(14), FW_NORMAL.0 as i32);
        let icons = icon_font(s(16));
        let header_h = s(HEADER);
        draw_row_divider(memory, header_h - 1, client.right);
        let brand = s(16);
        crate::app_icon::draw(memory, s(PAD), (header_h - brand) / 2, brand);
        let _ = SelectObject(memory, title.into());
        SetTextColor(memory, COLORREF(theme().text));
        let heading = wide("Wireless Battery");
        let _ = TextOutW(memory, s(PAD) + s(ICON_COL), (header_h - s(13)) / 2, &heading);

        let _ = SelectObject(memory, body.into());
        SetTextColor(memory, COLORREF(theme().icon));
        let text = wide(&label);
        let _ = TextOutW(memory, s(PAD), header_h + s(18), &text);

        let bar = RECT {
            left: s(PAD),
            top: header_h + s(48),
            right: client.right - s(PAD),
            bottom: header_h + s(48) + s(8),
        };
        fill_round_rect(memory, bar, s(8), COLORREF(theme().edit_bg), COLORREF(theme().border));
        let fill_w = ((bar.right - bar.left) as i64 * elapsed as i64 / total as i64) as i32;
        if fill_w > 0 {
            let filled = RECT {
                left: bar.left,
                top: bar.top,
                right: (bar.left + fill_w).min(bar.right),
                bottom: bar.bottom,
            };
            fill_round_rect(memory, filled, s(8), colorref(MINT), colorref(MINT));
        }

        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteObject(icons.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

unsafe extern "system" fn setup_progress_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint_setup_progress(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                if point_in_header(client_point(lparam)) {
                    begin_caption_drag(window);
                }
                LRESULT(0)
            }
            WM_CLOSE => LRESULT(0), // ignore while listening
            WM_ERASEBKGND => LRESULT(1),
            WM_SETUP_PROGRESS | WM_SETUP_DONE => LRESULT(0),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

thread_local! {
    static PERCENT_RESULT: Cell<Option<i32>> = const { Cell::new(None) };
    static PERCENT_EDIT: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static PERCENT_DONE: Cell<bool> = const { Cell::new(false) };
}

fn prompt_percent(owner: HWND) -> Option<i32> {
    loop {
        match prompt_percent_once(owner) {
            PromptOutcome::Ok(value) => return Some(value),
            PromptOutcome::Cancel => return None,
            PromptOutcome::Invalid => {
                setup_info(owner, &tr("Enter a whole number from 1 to 100."));
            }
        }
    }
}

enum PromptOutcome {
    Ok(i32),
    Cancel,
    Invalid,
}

fn prompt_percent_once(_owner: HWND) -> PromptOutcome {
    unsafe {
        PERCENT_RESULT.set(None);
        PERCENT_DONE.set(false);
        PERCENT_HOVER.set(0);
        let prev_dpi = DPI.replace(dpi_at_cursor());
        let instance = GetModuleHandleW(None).ok();
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let brand = crate::app_icon::load();
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(setup_percent_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: SETUP_PERCENT_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&class);

        let width = s(420);
        let height = s(HEADER) + s(188);
        let (x, y) = center_on_cursor_monitor(width, height);
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            SETUP_PERCENT_CLASS,
            None,
            WS_POPUP,
            x, y, width, height,
            None, None, instance.map(|h| h.into()), None,
        ) else {
            DPI.set(prev_dpi);
            return PromptOutcome::Cancel;
        };
        apply_round_corners(window, width, height);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), x, y, width, height, SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(window);

        let edit_w = s(84);
        let edit_h = s(34);
        // Center the input row (edit + % + label) in the dialog.
        let unit_w = s(140);
        let row_w = edit_w + s(12) + unit_w;
        let edit_x = ((width - row_w) / 2).max(s(PAD));
        let edit_y = s(HEADER) + s(88);
        let edit_style = WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | ES_NUMBER as u32 | ES_CENTER as u32);
        let Ok(edit) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            WC_EDITW,
            w!("50"),
            edit_style,
            edit_x, edit_y, edit_w, edit_h,
            Some(window),
            Some(HMENU(SETUP_EDIT_ID as *mut _)),
            instance.map(|h| h.into()),
            None,
        ) else {
            let _ = DestroyWindow(window);
            DPI.set(prev_dpi);
            return PromptOutcome::Cancel;
        };
        let font = dialog_face_font(s(16), FW_SEMIBOLD.0 as i32);
        SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        PERCENT_EDIT.set(edit);
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(3)), Some(LPARAM(0)));

        let btn_w = s(DIALOG_BTN_W);
        let btn_h = s(DIALOG_BTN_H);
        let btn_y = height - s(PAD) - btn_h;
        PERCENT_OK_R.set(RECT {
            left: width - s(PAD) - btn_w,
            top: btn_y,
            right: width - s(PAD),
            bottom: btn_y + btn_h,
        });
        PERCENT_CANCEL_R.set(RECT {
            left: width - s(PAD) - btn_w * 2 - s(8),
            top: btn_y,
            right: width - s(PAD) - btn_w - s(8),
            bottom: btn_y + btn_h,
        });
        let close_btn = s(28);
        PERCENT_CLOSE_R.set(RECT {
            left: width - s(PAD) - close_btn,
            top: (s(HEADER) - close_btn) / 2,
            right: width - s(PAD),
            bottom: (s(HEADER) - close_btn) / 2 + close_btn,
        });

        let _ = SetFocus(Some(edit));
        let _ = InvalidateRect(Some(window), None, false);

        let mut message = MSG::default();
        while !PERCENT_DONE.get() && GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            if !IsWindow(Some(window)).as_bool() {
                break;
            }
        }

        if IsWindow(Some(window)).as_bool() {
            let _ = DestroyWindow(window);
        }
        let _ = DeleteObject(font.into());
        PERCENT_EDIT.set(HWND(std::ptr::null_mut()));
        DPI.set(prev_dpi);

        match PERCENT_RESULT.get() {
            Some(v) if (1..=100).contains(&v) => PromptOutcome::Ok(v),
            Some(_) => PromptOutcome::Invalid,
            None => PromptOutcome::Cancel,
        }
    }
}

fn read_percent_edit() -> Option<i32> {
    unsafe {
        let edit = PERCENT_EDIT.get();
        if edit.is_invalid() { return None }
        let len = GetWindowTextLengthW(edit);
        if len <= 0 { return None }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(edit, &mut buf);
        if n <= 0 { return None }
        let text = String::from_utf16_lossy(&buf[..n as usize]);
        text.trim().parse().ok()
    }
}

fn paint_setup_percent(window: HWND) {
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(window, &mut client).is_err() {
            return;
        }
        let hdc = GetDC(Some(window));
        let memory = CreateCompatibleDC(Some(hdc));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: client.right,
                biHeight: -client.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = ReleaseDC(Some(window), hdc);
            return;
        };
        let previous = SelectObject(memory, bitmap.into());
        let bg = CreateSolidBrush(COLORREF(theme().bg));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());
        SetBkMode(memory, TRANSPARENT);

        let title = dialog_face_font(s(15), FW_SEMIBOLD.0 as i32);
        let body = dialog_face_font(s(14), FW_NORMAL.0 as i32);
        let icons = icon_font(s(16));
        let header_h = s(HEADER);
        draw_row_divider(memory, header_h - 1, client.right);
        let brand = s(16);
        crate::app_icon::draw(memory, s(PAD), (header_h - brand) / 2, brand);
        let _ = SelectObject(memory, title.into());
        SetTextColor(memory, COLORREF(theme().text));
        let heading = wide(&tr("Battery percent"));
        let _ = TextOutW(memory, s(PAD) + s(ICON_COL), (header_h - s(13)) / 2, &heading);

        let close = PERCENT_CLOSE_R.get();
        let hover = PERCENT_HOVER.get();
        let close_color = if hover == 3 { colorref(CORAL) } else { COLORREF(theme().icon_muted) };
        icons::draw(
            memory,
            Icon::Close,
            close.left + (close.right - close.left - s(16)) / 2,
            close.top + (close.bottom - close.top - s(16)) / 2,
            s(16),
            close_color,
        );

        let _ = SelectObject(memory, body.into());
        SetTextColor(memory, COLORREF(theme().icon));
        let prompt = tr("Type the battery % you see on the device now (1–100).\nThis is not the device name.");
        draw_wrapped(
            memory,
            &prompt,
            RECT {
                left: s(PAD),
                top: header_h + s(14),
                right: client.right - s(PAD),
                bottom: header_h + s(78),
            },
        );

        let edit_w = s(84);
        let unit_w = s(140);
        let row_w = edit_w + s(12) + unit_w;
        let edit_x = ((client.right - row_w) / 2).max(s(PAD));
        let label_x = edit_x + edit_w + s(12);
        let label_y = header_h + s(94);
        let _ = SelectObject(memory, body.into());
        SetTextColor(memory, crate::theme::chrome_accent());
        let pct = wide("%");
        let _ = TextOutW(memory, label_x, label_y, &pct);
        SetTextColor(memory, COLORREF(theme().text_muted));
        let unit = wide(&tr("Battery percent"));
        let _ = TextOutW(memory, label_x + s(18), label_y, &unit);

        draw_mint_button(memory, body, PERCENT_OK_R.get(), "OK", true, hover == 1);
        draw_mint_button(memory, body, PERCENT_CANCEL_R.get(), &tr("Cancel"), false, hover == 2);

        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteObject(icons.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

fn percent_hit(point: POINT) -> u8 {
    if point_in_rect(point, PERCENT_OK_R.get()) {
        1
    } else if point_in_rect(point, PERCENT_CANCEL_R.get()) {
        2
    } else if point_in_rect(point, PERCENT_CLOSE_R.get()) {
        3
    } else {
        0
    }
}

fn finish_percent(window: HWND, accept: bool) {
    if accept {
        PERCENT_RESULT.set(read_percent_edit());
    } else {
        PERCENT_RESULT.set(None);
    }
    PERCENT_DONE.set(true);
    unsafe {
        let _ = DestroyWindow(window);
    }
}

unsafe extern "system" fn setup_percent_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint_setup_percent(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => {
                let hdc = HDC(wparam.0 as *mut _);
                SetTextColor(hdc, COLORREF(theme().text));
                SetBkColor(hdc, COLORREF(theme().edit_bg));
                LRESULT(edit_brush().0 as isize)
            }
            WM_MOUSEMOVE => {
                let hit = percent_hit(client_point(lparam));
                if PERCENT_HOVER.replace(hit) != hit {
                    let _ = InvalidateRect(Some(window), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let point = client_point(lparam);
                if point_in_header(point) && !point_in_rect(point, PERCENT_CLOSE_R.get()) {
                    begin_caption_drag(window);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                match percent_hit(client_point(lparam)) {
                    1 => finish_percent(window, true),
                    2 | 3 => finish_percent(window, false),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_RETURN.0 as usize => {
                finish_percent(window, true);
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                finish_percent(window, false);
                LRESULT(0)
            }
            WM_CLOSE => {
                finish_percent(window, false);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// Drop cached theme brushes after light/dark flips so edit controls pick up the new fill.
pub fn on_theme_changed() {
    reset_edit_brush();
}

pub fn refresh_if_open(
    readings: &[DeviceStatus],
    hidden: &BTreeSet<String>,
    low_battery: i32,
    settings: SettingsState,
) {
    let hwnd = WINDOW.get();
    if hwnd.is_invalid() || !unsafe { IsWindow(Some(hwnd)).as_bool() } { return }
    // Avoid fighting an in-progress rename or drag with a structural refresh.
    let keep_edit_key = EDIT.with(|e| e.borrow().as_ref().map(|edit| edit.key.clone()));
    if ROW_DRAG.with(|d| d.borrow().as_ref().is_some_and(|drag| drag.active)) {
        // Live drag owns the order; only refresh hidden/settings metadata.
        VIEW.with(|view| {
            if let Some(current) = view.borrow_mut().as_mut() {
                current.hidden = hidden.clone();
                current.low_battery = low_battery;
                current.settings = settings;
            }
        });
        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
        return;
    }
    if keep_edit_key.is_some() {
        cancel_edit();
    }
    VIEW.with(|view| {
        *view.borrow_mut() = Some(View {
            readings: readings.to_vec(),
            hidden: hidden.clone(),
            low_battery,
            settings,
        })
    });
    unsafe {
        let mut anchor = POINT::default();
        let _ = ClientToScreen(hwnd, &mut anchor);
        let client_h = content_height(readings.len());
        let client_w = content_width(anchor, readings);
        let _ = SetWindowPos(
            hwnd, Some(HWND_TOPMOST), 0, 0,
            client_w, client_h,
            SWP_NOMOVE | SWP_NOACTIVATE,
        );
        apply_round_corners(hwnd, client_w, client_h);
        let _ = InvalidateRect(Some(hwnd), None, false);
        if settings_is_open() {
            let settings = SETTINGS_HWND.get();
            let client_w = s(SETTINGS_WIDTH);
            let client_h = settings_panel_height();
            let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
            let _ = AdjustWindowRectEx(&mut outer, WS_POPUP, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
            let _ = SetWindowPos(
                settings, None, 0, 0,
                outer.right - outer.left, outer.bottom - outer.top,
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
            let _ = InvalidateRect(Some(settings), None, false);
        }
        if monitors_is_open() {
            let _ = InvalidateRect(Some(MONITORS_HWND.get()), None, false);
        }
        if languages_is_open() {
            let languages = LANGUAGES_HWND.get();
            let choices = wireless_battery::i18n::language_menu_choices();
            let client_w = languages_panel_width();
            let client_h = languages_panel_height(choices.len());
            let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
            let _ = AdjustWindowRectEx(&mut outer, WS_POPUP, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
            let _ = SetWindowPos(
                languages, None, 0, 0,
                outer.right - outer.left, outer.bottom - outer.top,
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
            );
            let _ = InvalidateRect(Some(languages), None, false);
        }
    }
}

