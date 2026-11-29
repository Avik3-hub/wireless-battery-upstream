//! Left-click flyout: device rows, time-left, sparkline, actions, custom Settings cascade.
use std::cell::{Cell, RefCell};
use std::sync::mpsc;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
    VK_LBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, w};

use wireless_battery::device::DeviceStatus;
use wireless_battery::i18n::tr;
use wireless_battery::util::wide;

use crate::{chart, estimate, history, setup, strip};

const CLASS: PCWSTR = w!("WirelessBatteryFlyout");
const SETTINGS_CLASS: PCWSTR = w!("WirelessBatteryFlyoutSettings");
const MONITORS_CLASS: PCWSTR = w!("WirelessBatteryFlyoutMonitors");
const ROW: i32 = 52;
const ACTION: i32 = 34;
const PAD: i32 = 12;
const WIDTH: i32 = 320;
const SETTINGS_WIDTH: i32 = 260;
const OUTSIDE_TIMER: usize = 1;
const SETTINGS_HOVER_TIMER: usize = 2;
const SETTINGS_CLOSE_TIMER: usize = 3;
const MONITORS_HOVER_TIMER: usize = 4;
const SETTINGS_HOVER_MS: u32 = 160;
const SETTINGS_CLOSE_MS: u32 = 220;
const HOVER_BG: u32 = 0x00_32_32_32;
const BG: u32 = 0x00_1e_1e_1e;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Refresh,
    SetupDevice,
    CycleLowBattery,
    ToggleStartup,
    ToggleWidget,
    SetAllMonitors,
    ToggleMonitor(u16),
}

#[derive(Clone)]
pub struct MonitorChoice {
    pub id: String,
    pub label: String,
    pub selected: bool,
    pub connected: bool,
}

#[derive(Clone)]
pub struct SettingsState {
    pub widget: bool,
    pub startup: bool,
    pub all_monitors: bool,
    pub monitors: Vec<MonitorChoice>,
}

#[derive(Clone)]
struct RowHit {
    top: i32,
    bottom: i32,
    action: Option<Action>,
    device_key: Option<String>,
    hoverable: bool,
}

#[derive(Clone)]
struct ChartHit {
    rect: RECT,
    key: String,
    tip: String,
}

#[derive(Clone)]
struct View {
    readings: Vec<DeviceStatus>,
    low_battery: i32,
    settings: SettingsState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsItem {
    ShowWidgetOn,
    ToggleWidget,
    ToggleStartup,
    AllMonitors,
    Monitor(u16),
}

#[derive(Clone)]
struct SettingsHit {
    top: i32,
    bottom: i32,
    item: SettingsItem,
    expandable: bool,
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static SETTINGS_HWND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static MONITORS_HWND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static DPI: Cell<i32> = const { Cell::new(96) };
    static HITS: Cell<Vec<RowHit>> = const { Cell::new(Vec::new()) };
    static SETTINGS_HITS: Cell<Vec<SettingsHit>> = const { Cell::new(Vec::new()) };
    static MONITOR_HITS: Cell<Vec<SettingsHit>> = const { Cell::new(Vec::new()) };
    static CHART_HITS: Cell<Vec<ChartHit>> = const { Cell::new(Vec::new()) };
    static ACTION_TX: Cell<Option<mpsc::Sender<Action>>> = const { Cell::new(None) };
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    static TIP: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static TIP_TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    static HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static SETTINGS_HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static MONITOR_HOVER: Cell<usize> = const { Cell::new(usize::MAX) };
    static SETTINGS_ARMED: Cell<bool> = const { Cell::new(false) };
    static SETTINGS_ROW_TOP: Cell<i32> = const { Cell::new(0) };
    static SETTINGS_EXPANDED: Cell<bool> = const { Cell::new(false) };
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
    SETTINGS_EXPANDED.set(false);
}

fn close_settings_panel() {
    close_monitors_panel();
    let hwnd = SETTINGS_HWND.get();
    if !hwnd.is_invalid() {
        unsafe {
            let _ = KillTimer(Some(hwnd), MONITORS_HOVER_TIMER);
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
    low_battery: i32,
    settings: SettingsState,
    actions: mpsc::Sender<Action>,
) {
    if is_open() {
        close();
        return;
    }
    open(owner, anchor, readings, low_battery, settings, actions);
}

fn open(
    owner: HWND,
    anchor: POINT,
    readings: &[DeviceStatus],
    low_battery: i32,
    settings: SettingsState,
    actions: mpsc::Sender<Action>,
) {
    unsafe {
        let instance = GetModuleHandleW(None).ok();
        let bg = CreateSolidBrush(COLORREF(BG));
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(flyout_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: bg,
            lpszClassName: CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&class);
        let settings_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: bg,
            lpszClassName: SETTINGS_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&settings_class);
        let monitors_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(monitors_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: bg,
            lpszClassName: MONITORS_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&monitors_class);
        let dpi = GetDpiForWindow(owner).max(96) as i32;
        DPI.set(dpi);
        ACTION_TX.set(Some(actions));
        VIEW.with(|view| *view.borrow_mut() = Some(View { readings: readings.to_vec(), low_battery, settings }));
        let client_h = content_height(readings.len());
        let client_w = s(WIDTH);
        let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
        let _ = AdjustWindowRectEx(&mut outer, WS_POPUP | WS_BORDER, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST);
        let width = outer.right - outer.left;
        let height = outer.bottom - outer.top;
        let (x, y) = place_on_monitor(anchor, width, height);
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS, None, WS_POPUP | WS_BORDER,
            x, y, width, height,
            Some(owner), None, instance.map(|h| h.into()), None,
        ) else { return };
        WINDOW.set(window);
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
    s(PAD) + devices * s(ROW) + s(PAD / 2) + 5 * s(ACTION) + s(PAD)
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

/// Place a popup entirely inside the anchor monitor, growing toward that screen's center.
fn place_on_monitor(anchor: POINT, width: i32, height: i32) -> (i32, i32) {
    let area = work_area_at(anchor);
    let margin = 8;
    let max_x = (area.right - margin - width).max(area.left + margin);
    let max_y = (area.bottom - margin - height).max(area.top + margin);
    let mid_x = (area.left + area.right) / 2;
    // Prefer opening toward the monitor center (inward), never spilling onto another screen.
    let mut x = if anchor.x >= mid_x {
        anchor.x - width + s(40)
    } else {
        anchor.x - s(40)
    };
    let mut y = anchor.y - height - s(8);
    x = x.clamp(area.left + margin, max_x);
    y = y.clamp(area.top + margin, max_y);
    (x, y)
}

/// Place a cascade beside `parent` (prefer left). Keep fully inside that monitor — never grow downward off-screen.
fn place_beside(parent: RECT, width: i32, height: i32, align_y: i32) -> (i32, i32) {
    let area = work_area_at(POINT {
        x: (parent.left + parent.right) / 2,
        y: (parent.top + parent.bottom) / 2,
    });
    let margin = 8;
    let max_x = (area.right - margin - width).max(area.left + margin);
    let max_y = (area.bottom - margin - height).max(area.top + margin);
    let mut x = parent.left - width + 1;
    if x < area.left + margin {
        x = parent.right - 1;
    }
    if x + width > area.right - margin {
        x = (area.right - margin - width).max(area.left + margin);
    }
    x = x.clamp(area.left + margin, max_x);
    // Prefer aligning with the trigger row; if that spills past the taskbar, shift the whole panel up.
    let mut y = align_y;
    if y + height > area.bottom - margin {
        y = area.bottom - margin - height;
    }
    if parent.bottom >= area.bottom - margin - s(24) {
        y = parent.bottom - height;
    }
    y = y.clamp(area.top + margin, max_y);
    (x, y)
}

fn settings_panel_height() -> i32 {
    // Show widget on, Show on taskbar, Start with Windows — monitors open in a side panel.
    s(PAD / 2) + 3 * s(ACTION) + s(PAD / 2)
}

fn monitors_panel_height(monitor_count: usize) -> i32 {
    let rows = 1 + monitor_count.max(0);
    s(PAD / 2) + rows as i32 * s(ACTION) + s(PAD / 2)
}

fn paint(window: HWND, readings: &[DeviceStatus], low_battery: i32, settings: &SettingsState) {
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
        let bg = CreateSolidBrush(COLORREF(BG));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());

        let title = CreateFontW(-s(12), 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let body = CreateFontW(-s(11), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let icon = CreateFontW(-s(16), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe MDL2 Assets"));
        SetBkMode(memory, TRANSPARENT);

        let mut hits = Vec::new();
        let mut charts = Vec::new();
        let mut y = s(PAD);
        let hover = HOVER.get();
        let visible: Vec<_> = readings.iter().take(strip::CAPACITY).collect();
        if visible.is_empty() {
            let _ = SelectObject(memory, body.into());
            SetTextColor(memory, COLORREF(0x00_cc_cc_cc));
            let text = wide(&tr("No devices found"));
            let _ = TextOutW(memory, s(PAD), y + (s(ROW) - s(11)) / 2, &text);
            hits.push(RowHit { top: y, bottom: y + s(ROW), action: None, device_key: None, hoverable: false });
            y += s(ROW);
        }
        for reading in &visible {
            let row_index = hits.len();
            if hover == row_index {
                fill_hover(memory, y, s(ROW), client.right);
            }
            if let Some(hit) = draw_device(memory, title, body, icon, y, reading) {
                charts.push(hit);
            }
            hits.push(RowHit {
                top: y,
                bottom: y + s(ROW),
                action: None,
                device_key: Some(reading.key.clone()),
                hoverable: true,
            });
            y += s(ROW);
        }
        y += s(PAD / 2);
        let actions = [
            (Some(Action::Refresh), tr("Refresh devices"), false),
            (Some(Action::SetupDevice), tr("Set up device"), false),
            (Some(Action::CycleLowBattery), format!("{}: {}%", tr("Warn below"), low_battery), false),
            (Some(Action::ToggleStartup), format!("{}: {}", tr("Start with Windows"), if settings.startup { tr("On") } else { tr("Off") }), false),
            (None, tr("Settings"), true),
        ];
        for (action, label, submenu) in actions {
            let row_index = hits.len();
            if hover == row_index {
                fill_hover(memory, y, s(ACTION), client.right);
            }
            draw_action(memory, body, y, &label, submenu, client.right);
            if submenu {
                SETTINGS_ROW_TOP.set(y);
            }
            hits.push(RowHit {
                top: y,
                bottom: y + s(ACTION),
                action,
                device_key: None,
                hoverable: true,
            });
            y += s(ACTION);
        }
        HITS.set(hits);
        sync_chart_tips(window, &charts);
        CHART_HITS.set(charts);

        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteObject(icon.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}
fn draw_device(hdc: HDC, title: HFONT, body: HFONT, icon: HFONT, y: i32, reading: &DeviceStatus) -> Option<ChartHit> {
    unsafe {
        let hist = history::load(&reading.key);
        let label = estimate::time_left_label(&hist, reading.percent, reading.charging || reading.full, reading.connected, reading.asleep);
        let level = strip::label(reading);
        let color = strip::color(reading);
        let rgb = COLORREF(u32::from(color[0]) | (u32::from(color[1]) << 8) | (u32::from(color[2]) << 16));
        let row_h = s(ROW);
        // Vertically center two text lines + icon inside the row band.
        let title_h = s(12);
        let body_h = s(11);
        let gap = s(4);
        let block_h = title_h + gap + body_h;
        let text_top = y + (row_h - block_h) / 2;
        let icon_h = s(16);
        let icon_top = y + (row_h - icon_h) / 2;

        let _ = SelectObject(hdc, icon.into());
        SetTextColor(hdc, rgb);
        let mut glyph = [0; 2];
        let glyph = reading.kind.glyph().encode_utf16(&mut glyph);
        let _ = TextOutW(hdc, s(PAD), icon_top, glyph);

        let _ = SelectObject(hdc, title.into());
        SetTextColor(hdc, COLORREF(0x00_ff_ff_ff));
        let name = wide(&truncate(&reading.name, 28));
        let _ = TextOutW(hdc, s(PAD + 28), text_top, &name);

        let _ = SelectObject(hdc, body.into());
        SetTextColor(hdc, COLORREF(0x00_bb_bb_bb));
        let detail = wide(&format!("{level}  ·  {label}"));
        let _ = TextOutW(hdc, s(PAD + 28), text_top + title_h + gap, &detail);

        if reading.connected && !reading.asleep {
            let chart_w = s(66);
            let chart_h = s(28);
            let chart_x = s(WIDTH) - s(PAD) - chart_w;
            let chart_y = y + (row_h - chart_h) / 2;
            let points = history::sparkline_24h(&reading.key);
            draw_sparkline(hdc, chart_x, chart_y, chart_w, chart_h, &points, color);
            if points.len() >= 3 {
                return Some(ChartHit {
                    rect: RECT { left: chart_x, top: chart_y, right: chart_x + chart_w, bottom: chart_y + chart_h },
                    key: reading.key.clone(),
                    tip: history::sparkline_tip(&reading.key),
                });
            }
        }
        None
    }
}

fn sync_chart_tips(owner: HWND, charts: &[ChartHit]) {
    unsafe {
        destroy_tip();
        if charts.is_empty() { return }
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
            for chart in charts {
                let start = store.len();
                store.extend(wide(&chart.tip));
                store.push(0);
                ranges.push((start, chart.rect));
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

fn soft_fill(rgb: [u8; 3]) -> [u8; 3] {
    const BASE: u16 = 0x1e;
    let mix = |c: u8| ((u16::from(c) * 5 + BASE * 11) / 16) as u8;
    [mix(rgb[0]), mix(rgb[1]), mix(rgb[2])]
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

        let frame_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00_42_42_42));
        let null_brush = GetStockObject(NULL_BRUSH);
        let null_pen = GetStockObject(NULL_PEN);
        let old_pen = SelectObject(hdc, frame_pen.into());
        let old_brush = SelectObject(hdc, null_brush);
        let _ = Rectangle(hdc, x, y, x + width, y + height);

        let base_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00_33_33_33));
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
        SetTextColor(hdc, COLORREF(0x00_e0_e0_e0));
        let text_y = y + (s(ACTION) - s(11)) / 2;
        let text = wide(label);
        let _ = TextOutW(hdc, s(PAD), text_y, &text);
        if submenu {
            let arrow = wide(">");
            let _ = TextOutW(hdc, width - s(PAD) - s(10), text_y, &arrow);
        }
    }
}

fn fill_hover(hdc: HDC, y: i32, height: i32, width: i32) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(HOVER_BG));
        let rect = RECT { left: 0, top: y, right: width, bottom: y + height };
        let _ = FillRect(hdc, &rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max { text.into() }
    else { format!("{}…", text.chars().take(max.saturating_sub(1)).collect::<String>()) }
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
}

fn modal_keep_open() -> bool {
    unsafe {
        if chart::is_open() { return true }
        let foreground = GetForegroundWindow();
        if foreground.is_invalid() { return false }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(foreground, &mut buf);
        let class = String::from_utf16_lossy(&buf[..n as usize]);
        class == "#32770" || class == "WirelessBatteryHistoryChart"
    }
}

fn close_if_clicked_outside() {
    unsafe {
        if (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16) & 0x8000 == 0 { return }
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor).is_err() { return }
        if point_inside_ui(cursor) { return }
        if modal_keep_open() { return }
        close();
    }
}
fn hover_row_at(y: i32) -> usize {
    let hits = HITS.take();
    let index = hits.iter().position(|hit| hit.hoverable && y >= hit.top && y < hit.bottom).unwrap_or(usize::MAX);
    HITS.set(hits);
    index
}

fn hit_row(y: i32) -> Option<RowHit> {
    let hits = HITS.take();
    let hit = hits.iter().find(|hit| y >= hit.top && y < hit.bottom).cloned();
    HITS.set(hits);
    hit
}

fn is_settings_row(y: i32) -> bool {
    hit_row(y).is_some_and(|hit| hit.action.is_none() && hit.device_key.is_none() && hit.hoverable && y >= SETTINGS_ROW_TOP.get())
}

fn update_hover(window: HWND, y: i32) {
    let next = hover_row_at(y);
    let on_settings = is_settings_row(y);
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
        let _ = AdjustWindowRectEx(&mut outer, WS_POPUP | WS_BORDER, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
        let width = outer.right - outer.left;
        let height = outer.bottom - outer.top;
        let (x, y) = place_beside(parent_rect, width, height, anchor.y);
        let instance = GetModuleHandleW(None).ok();
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            SETTINGS_CLASS, None, WS_POPUP | WS_BORDER,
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
    let settings = SETTINGS_HWND.get();
    if settings.is_invalid() { return }
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    unsafe {
        if GetCapture() == WINDOW.get() { let _ = ReleaseCapture(); }
        let mut parent_rect = RECT::default();
        if GetWindowRect(settings, &mut parent_rect).is_err() { return }
        // Align with the "Show widget on" row (first row).
        let align_y = parent_rect.top + s(PAD / 2);
        let client_w = s(SETTINGS_WIDTH);
        let client_h = monitors_panel_height(view.settings.monitors.len());
        let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
        let _ = AdjustWindowRectEx(&mut outer, WS_POPUP | WS_BORDER, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
        let width = outer.right - outer.left;
        let height = outer.bottom - outer.top;
        let (x, y) = place_beside(parent_rect, width, height, align_y);
        let instance = GetModuleHandleW(None).ok();
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            MONITORS_CLASS, None, WS_POPUP | WS_BORDER,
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
        let bg = CreateSolidBrush(COLORREF(BG));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());
        let body = CreateFontW(-s(11), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        SetBkMode(memory, TRANSPARENT);

        let mut hits = Vec::new();
        let mut y = s(PAD / 2);
        let hover = SETTINGS_HOVER.get();
        let _ = expanded;
        let rows = [
            (SettingsItem::ShowWidgetOn, tr("Show widget on"), false, true),
            (SettingsItem::ToggleWidget, tr("Show on the taskbar"), settings.widget, false),
            (SettingsItem::ToggleStartup, tr("Start with Windows"), settings.startup, false),
        ];
        for (index, (item, label, checked, expandable)) in rows.into_iter().enumerate() {
            if hover == index {
                fill_hover(memory, y, s(ACTION), client.right);
            }
            draw_settings_row(memory, body, y, &label, checked, expandable, client.right, monitors_is_open());
            hits.push(SettingsHit { top: y, bottom: y + s(ACTION), item, expandable });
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

fn draw_settings_row(hdc: HDC, font: HFONT, y: i32, label: &str, checked: bool, expandable: bool, width: i32, open_side: bool) {
    unsafe {
        let _ = SelectObject(hdc, font.into());
        SetTextColor(hdc, COLORREF(0x00_e0_e0_e0));
        let text_y = y + (s(ACTION) - s(11)) / 2;
        let mark = if expandable { "" } else if checked { "✓  " } else { "    " };
        let text = wide(&format!("{mark}{label}"));
        let _ = TextOutW(hdc, s(PAD), text_y, &text);
        if expandable {
            let arrow = wide(if open_side { "<" } else { ">" });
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
    match item {
        SettingsItem::ShowWidgetOn => toggle_monitors_panel(),
        SettingsItem::ToggleWidget => emit(Action::ToggleWidget),
        SettingsItem::ToggleStartup => emit(Action::ToggleStartup),
        SettingsItem::AllMonitors => emit(Action::SetAllMonitors),
        SettingsItem::Monitor(index) => emit(Action::ToggleMonitor(index)),
    }
}
fn update_settings_hover(window: HWND, y: i32) {
    let hits = SETTINGS_HITS.take();
    let next = hits.iter().position(|hit| y >= hit.top && y < hit.bottom).unwrap_or(usize::MAX);
    let on_show_widget = hits.get(next).is_some_and(|hit| matches!(hit.item, SettingsItem::ShowWidgetOn));
    SETTINGS_HITS.set(hits);
    if SETTINGS_HOVER.get() != next {
        SETTINGS_HOVER.set(next);
        unsafe { let _ = InvalidateRect(Some(window), None, false); }
    }
    unsafe {
        if on_show_widget {
            let parent = WINDOW.get();
            if !parent.is_invalid() { let _ = KillTimer(Some(parent), SETTINGS_CLOSE_TIMER); }
            if !monitors_is_open() {
                let _ = SetTimer(Some(window), MONITORS_HOVER_TIMER, SETTINGS_HOVER_MS, None);
            }
        } else {
            let _ = KillTimer(Some(window), MONITORS_HOVER_TIMER);
            // Leaving "Show widget on" toward other rows closes the side panel,
            // unless the cursor is already on the monitors cascade.
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).is_ok() && !point_in_hwnd(MONITORS_HWND.get(), cursor) {
                close_monitors_panel();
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
                if SETTINGS_HOVER.get() == 0 {
                    open_monitors_panel();
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                let _ = KillTimer(Some(window), MONITORS_HOVER_TIMER);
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
                if SETTINGS_HWND.get() == window {
                    SETTINGS_HWND.set(HWND(std::ptr::null_mut()));
                }
                close_monitors_panel();
                SETTINGS_HOVER.set(usize::MAX);
                SETTINGS_HITS.set(Vec::new());
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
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
        let bg = CreateSolidBrush(COLORREF(BG));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());
        let body = CreateFontW(-s(11), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        SetBkMode(memory, TRANSPARENT);

        let mut hits = Vec::new();
        let mut y = s(PAD / 2);
        let hover = MONITOR_HOVER.get();
        let mut rows = vec![(SettingsItem::AllMonitors, tr("All monitors"), settings.all_monitors)];
        for (index, monitor) in settings.monitors.iter().enumerate() {
            let mut label = monitor.label.clone();
            if !monitor.connected {
                label.push_str(&format!(" ({})", tr("disconnected")));
            }
            rows.push((SettingsItem::Monitor(index as u16), label, monitor.selected));
        }
        for (index, (item, label, checked)) in rows.into_iter().enumerate() {
            if hover == index {
                fill_hover(memory, y, s(ACTION), client.right);
            }
            draw_settings_row(memory, body, y, &label, checked, false, client.right, false);
            hits.push(SettingsHit { top: y, bottom: y + s(ACTION), item, expandable: false });
            y += s(ACTION);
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

fn monitors_hit_at(y: i32) -> Option<SettingsHit> {
    let hits = MONITOR_HITS.take();
    let hit = hits.iter().find(|hit| y >= hit.top && y < hit.bottom).cloned();
    MONITOR_HITS.set(hits);
    hit
}

fn update_monitors_hover(window: HWND, y: i32) {
    let hits = MONITOR_HITS.take();
    let next = hits.iter().position(|hit| y >= hit.top && y < hit.bottom).unwrap_or(usize::MAX);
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
                update_monitors_hover(window, point.y);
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
                if let Some(hit) = monitors_hit_at(point.y) {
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
                SETTINGS_EXPANDED.set(false);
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
                    paint(window, &view.readings, view.low_battery, &view.settings);
                }
                let _ = EndPaint(window, &ps);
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
                    client.y
                });
                if !point_inside_ui(cursor)
                    || (!on_settings_row
                        && !point_in_hwnd(SETTINGS_HWND.get(), cursor)
                        && !point_in_hwnd(MONITORS_HWND.get(), cursor))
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
                update_hover(window, point.y);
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
            WM_LBUTTONUP => {
                let point = client_point(lparam);
                let mut client = RECT::default();
                let _ = GetClientRect(window, &mut client);
                if point.x < 0 || point.y < 0 || point.x >= client.right || point.y >= client.bottom {
                    if !point_inside_ui({
                        let mut screen = point;
                        let _ = ClientToScreen(window, &mut screen);
                        screen
                    }) {
                        close();
                    }
                    LRESULT(0)
                } else if let Some(row) = hit_row(point.y) {
                    if let Some(key) = row.device_key {
                        let owner = GetWindow(window, GW_OWNER).unwrap_or(window);
                        let devices = VIEW.with(|v| v.borrow().as_ref().map(|view| view.readings.clone()).unwrap_or_default());
                        close();
                        chart::open(owner, &key, &devices);
                        LRESULT(0)
                    } else if row.action.is_none() && is_settings_row(point.y) {
                        SETTINGS_ARMED.set(true);
                        open_settings_panel();
                        // Do not SetCapture — settings cascade needs mouse hover/clicks.
                        LRESULT(0)
                    } else if let Some(action) = row.action {
                        let keep_open = matches!(
                            action,
                            Action::CycleLowBattery | Action::ToggleStartup | Action::ToggleWidget
                                | Action::SetAllMonitors | Action::ToggleMonitor(_)
                        );
                        emit(action);
                        if keep_open {
                            if !settings_is_open() && !monitors_is_open() {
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
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                if settings_is_open() {
                    close_settings_panel();
                } else {
                    close();
                }
                LRESULT(0)
            }
            WM_ACTIVATE if wparam.0 as u32 & 0xffff == WA_INACTIVE => {
                if !modal_keep_open() && !settings_is_open() {
                    close();
                }
                LRESULT(0)
            }
            WM_DESTROY => {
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

/// Runs the device-setup wizard: capture → pick first candidate → ask percent → save profile.
pub fn run_setup_wizard(owner: HWND) -> Option<String> {
    unsafe {
        let prompt = wide(&tr("Watching HID channels for 30 seconds.\nTurn the device off and on now.\n\nClick OK to start."));
        if MessageBoxW(Some(owner), PCWSTR(prompt.as_ptr()), w!("Wireless Battery"), MB_OKCANCEL | MB_ICONINFORMATION) != IDOK {
            return None;
        }
    }
    let frames = setup::capture(None);
    if frames.is_empty() {
        unsafe {
            let text = wide(&tr("No new vendor reports were seen.\nTry again with the device powered."));
            MessageBoxW(Some(owner), PCWSTR(text.as_ptr()), w!("Wireless Battery"), MB_OK | MB_ICONINFORMATION);
        }
        return None;
    }
    let summary: String = frames.iter().take(8).map(setup::format_frame).collect::<Vec<_>>().join("\n");
    let pick = frames.first()?.clone();
    let percent = unsafe {
        let text = wide(&format!(
            "{}\n\n{}\n\n{}\n\n{}",
            tr("Using the most frequent report:"),
            setup::format_frame(&pick),
            tr("Enter the battery percent you see on the device now (1-100)."),
            if summary.lines().count() > 1 { format!("{}:\n{}", tr("Other candidates"), summary) } else { String::new() }
        ));
        if MessageBoxW(Some(owner), PCWSTR(text.as_ptr()), w!("Wireless Battery"), MB_OKCANCEL | MB_ICONQUESTION) != IDOK {
            return None;
        }
        prompt_percent(owner)?
    };
    let suggestions = setup::suggest_offsets(&pick, percent);
    let (offset, scale) = suggestions.first().copied().unwrap_or((pick.bytes.len().saturating_sub(1).min(6), 1.0));
    let name = format!("{:04X}:{:04X}", pick.vid, pick.pid);
    let profile = setup::profile_from_frame(&pick, &name, offset, scale);
    if setup::upsert_profile(profile.clone()) {
        Some(format!("{} · {}% @ byte {offset}", profile.name, percent))
    } else {
        None
    }
}

fn prompt_percent(owner: HWND) -> Option<i32> {
    unsafe {
        let ask = |value: i32| -> bool {
            let text = wide(&format!("{} {value}%?", tr("Is the battery about")));
            MessageBoxW(Some(owner), PCWSTR(text.as_ptr()), w!("Wireless Battery"), MB_YESNO | MB_ICONQUESTION) == IDYES
        };
        for value in [100, 75, 50, 25, 15, 10] {
            if ask(value) { return Some(value); }
        }
        let text = wide(&tr("No value selected. Setup cancelled."));
        MessageBoxW(Some(owner), PCWSTR(text.as_ptr()), w!("Wireless Battery"), MB_OK | MB_ICONINFORMATION);
        None
    }
}

pub fn refresh_if_open(readings: &[DeviceStatus], low_battery: i32, settings: SettingsState) {
    let hwnd = WINDOW.get();
    if hwnd.is_invalid() || !unsafe { IsWindow(Some(hwnd)).as_bool() } { return }
    VIEW.with(|view| *view.borrow_mut() = Some(View { readings: readings.to_vec(), low_battery, settings }));
    unsafe {
        let client_h = content_height(readings.len());
        let client_w = s(WIDTH);
        let mut outer = RECT { left: 0, top: 0, right: client_w, bottom: client_h };
        let _ = AdjustWindowRectEx(&mut outer, WS_POPUP | WS_BORDER, false, WS_EX_TOOLWINDOW | WS_EX_TOPMOST);
        let _ = SetWindowPos(
            hwnd, Some(HWND_TOPMOST), 0, 0,
            outer.right - outer.left, outer.bottom - outer.top,
            SWP_NOMOVE | SWP_NOACTIVATE,
        );
        let _ = InvalidateRect(Some(hwnd), None, false);
        if settings_is_open() {
            let _ = InvalidateRect(Some(SETTINGS_HWND.get()), None, false);
        }
        if monitors_is_open() {
            let _ = InvalidateRect(Some(MONITORS_HWND.get()), None, false);
        }
    }
}

