//! Detail battery-history window: Day / Week / Month filters and device picker.
use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use wireless_battery::device::DeviceStatus;
use wireless_battery::i18n::tr;
use wireless_battery::util::wide;

use crate::{history, strip};
use crate::history::{Point, Range};

const CLASS: PCWSTR = w!("WirelessBatteryHistoryChart");
/// ~25% larger than the original 440×300 popup.
const WIDTH: i32 = 550;
const HEIGHT: i32 = 375;
const TITLE_H: i32 = 40;
const TAB_H: i32 = 32;
const PAD: i32 = 14;

#[derive(Clone)]
struct DeviceOption {
    key: String,
    name: String,
    color: [u8; 3],
}

#[derive(Clone)]
struct ChartView {
    devices: Vec<DeviceOption>,
    selected: usize,
    range: Range,
}

#[derive(Clone, Copy)]
enum Hit {
    Close,
    Range(Range),
    Device(usize),
}

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static DPI: Cell<i32> = const { Cell::new(96) };
    static VIEW: RefCell<Option<ChartView>> = const { RefCell::new(None) };
    static HITS: Cell<Vec<(RECT, Hit)>> = const { Cell::new(Vec::new()) };
    static CLOSE_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static DRAGGING: Cell<bool> = const { Cell::new(false) };
    static DRAG_ORIGIN: Cell<POINT> = const { Cell::new(POINT { x: 0, y: 0 }) };
}

fn s(v: i32) -> i32 { strip::scaled(v, DPI.get()) }

pub fn is_open() -> bool {
    let hwnd = WINDOW.get();
    !hwnd.is_invalid() && unsafe { IsWindow(Some(hwnd)).as_bool() }
}

pub fn close() {
    let hwnd = WINDOW.get();
    if !hwnd.is_invalid() {
        unsafe { let _ = DestroyWindow(hwnd); }
        WINDOW.set(HWND(std::ptr::null_mut()));
    }
}

/// Opens (or replaces) the history chart centered on the work area.
pub fn open(owner: HWND, selected_key: &str, devices: &[DeviceStatus]) {
    if is_open() { close(); }
    let options: Vec<DeviceOption> = devices.iter().map(|reading| DeviceOption {
        key: reading.key.clone(),
        name: reading.name.clone(),
        color: strip::color(reading),
    }).collect();
    if options.is_empty() { return }

    let selected = options.iter().position(|d| d.key == selected_key).unwrap_or(0);

    unsafe {
        let instance = GetModuleHandleW(None).ok();
        let bg = CreateSolidBrush(COLORREF(0x00_1a_1a_1a));
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(chart_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: bg,
            lpszClassName: CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&class);

        let dpi = if owner.is_invalid() { 96 } else { GetDpiForWindow(owner).max(96) as i32 };
        DPI.set(dpi);
        VIEW.with(|v| *v.borrow_mut() = Some(ChartView {
            devices: options,
            selected,
            range: Range::Day,
        }));

        let width = s(WIDTH);
        let height = s(HEIGHT);
        let mut area = RECT::default();
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA, 0,
            Some((&mut area as *mut RECT).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let x = area.left + ((area.right - area.left) - width) / 2;
        let y = area.top + ((area.bottom - area.top) - height) / 2;

        let parent = if owner.is_invalid() { None } else { Some(owner) };
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            None,
            WS_POPUP | WS_BORDER | WS_VISIBLE,
            x, y, width, height,
            parent, None, instance.map(|h| h.into()), None,
        ) else { return };
        WINDOW.set(window);
        let _ = SetForegroundWindow(window);
        let _ = InvalidateRect(Some(window), None, false);
    }
}

fn colorref(rgb: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16))
}

fn soft_fill(rgb: [u8; 3]) -> [u8; 3] {
    const BG: u16 = 0x1a;
    let mix = |c: u8| ((u16::from(c) * 6 + BG * 10) / 16) as u8;
    [mix(rgb[0]), mix(rgb[1]), mix(rgb[2])]
}

fn range_label(range: Range) -> String {
    match range {
        Range::Day => tr("Day"),
        Range::Week => tr("Week"),
        Range::Month => tr("Month"),
    }
}

fn current_device(view: &ChartView) -> &DeviceOption {
    view.devices.get(view.selected).unwrap_or(&view.devices[0])
}

fn paint(window: HWND) {
    let Some(view) = VIEW.with(|v| v.borrow().clone()) else { return };
    let device = current_device(&view).clone();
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
        let bg = CreateSolidBrush(COLORREF(0x00_1a_1a_1a));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());

        let title = CreateFontW(-s(13), 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let body = CreateFontW(-s(11), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let small = CreateFontW(-s(10), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        SetBkMode(memory, TRANSPARENT);

        let mut hits = Vec::new();
        let title_h = s(TITLE_H);
        let bar = RECT { left: 0, top: 0, right: client.right, bottom: title_h };
        let bar_brush = CreateSolidBrush(COLORREF(0x00_22_22_22));
        let _ = FillRect(memory, &bar, bar_brush);
        let _ = DeleteObject(bar_brush.into());

        let _ = SelectObject(memory, title.into());
        SetTextColor(memory, COLORREF(0x00_ff_ff_ff));
        let heading = wide(&tr("Battery history"));
        let _ = TextOutW(memory, s(PAD), s(12), &heading);

        let close_size = s(28);
        let close = RECT {
            left: client.right - close_size - s(6),
            top: (title_h - close_size) / 2,
            right: client.right - s(6),
            bottom: (title_h - close_size) / 2 + close_size,
        };
        CLOSE_RECT.set(close);
        let close_brush = CreateSolidBrush(COLORREF(0x00_2e_2e_2e));
        let _ = FillRect(memory, &close, close_brush);
        let _ = DeleteObject(close_brush.into());
        SetTextColor(memory, COLORREF(0x00_dd_dd_dd));
        let x_label = wide("✕");
        let _ = TextOutW(memory, close.left + s(8), close.top + s(6), &x_label);
        hits.push((close, Hit::Close));

        // Device chips
        let mut chip_x = s(PAD);
        let chip_y = title_h + s(8);
        let chip_h = s(28);
        for (index, option) in view.devices.iter().enumerate() {
            let label = truncate(&option.name, 18);
            let chip_w = s(18) + (label.chars().count() as i32 * s(7)).min(s(140));
            if chip_x + chip_w > client.right - s(PAD) { break }
            let rect = RECT { left: chip_x, top: chip_y, right: chip_x + chip_w, bottom: chip_y + chip_h };
            let active = index == view.selected;
            let fill = if active {
                CreateSolidBrush(COLORREF(0x00_2e_2e_2e))
            } else {
                CreateSolidBrush(COLORREF(0x00_22_22_22))
            };
            let _ = FillRect(memory, &rect, fill);
            let _ = DeleteObject(fill.into());
            let _ = SelectObject(memory, small.into());
            SetTextColor(memory, if active { colorref(option.color) } else { COLORREF(0x00_99_99_99) });
            let text = wide(&label);
            let _ = TextOutW(memory, rect.left + s(8), rect.top + s(7), &text);
            hits.push((rect, Hit::Device(index)));
            chip_x += chip_w + s(6);
        }

        let points = history::points_in_range(&device.key, view.range);
        let summary = if points.len() < 2 {
            tr("Not enough history yet")
        } else {
            let first = points.first().map(|p| p.c).unwrap_or(0);
            let last = points.last().map(|p| p.c).unwrap_or(0);
            let delta = last - first;
            let sign = if delta > 0 { "+" } else { "" };
            format!("{}% → {}%  ({}{}%)  ·  {} {}", first, last, sign, delta, points.len(), tr("samples"))
        };
        let summary_y = chip_y + chip_h + s(10);
        let _ = SelectObject(memory, body.into());
        SetTextColor(memory, COLORREF(0x00_aa_aa_aa));
        let summary_w = wide(&summary);
        let _ = TextOutW(memory, s(PAD), summary_y, &summary_w);

        let tab_top = summary_y + s(24);
        let mut tab_x = s(PAD);
        for range in [Range::Day, Range::Week, Range::Month] {
            let label = range_label(range);
            let w = s(72);
            let rect = RECT { left: tab_x, top: tab_top, right: tab_x + w, bottom: tab_top + s(TAB_H - 4) };
            let active = range == view.range;
            let fill = if active { CreateSolidBrush(COLORREF(0x00_2e_2e_2e)) } else { CreateSolidBrush(COLORREF(0x00_22_22_22)) };
            let _ = FillRect(memory, &rect, fill);
            let _ = DeleteObject(fill.into());
            SetTextColor(memory, if active { COLORREF(0x00_ff_ff_ff) } else { COLORREF(0x00_99_99_99) });
            let text = wide(&label);
            let _ = TextOutW(memory, rect.left + s(18), rect.top + s(7), &text);
            hits.push((rect, Hit::Range(range)));
            tab_x += w + s(6);
        }
        HITS.set(hits);

        let chart = RECT {
            left: s(PAD),
            top: tab_top + s(TAB_H) + s(6),
            right: client.right - s(PAD),
            bottom: client.bottom - s(PAD) - s(18),
        };
        draw_chart(memory, chart, &points, device.color, &body);

        let _ = SelectObject(memory, body.into());
        SetTextColor(memory, COLORREF(0x00_77_77_77));
        let legend = wide(&format!("0% — 100%  ·  {}", match view.range {
            Range::Day => tr("Last 24 hours"),
            Range::Week => tr("Last 7 days"),
            Range::Month => tr("Last 30 days"),
        }));
        let _ = TextOutW(memory, s(PAD), client.bottom - s(PAD) - s(12), &legend);

        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteObject(small.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
    }
}

fn draw_chart(hdc: HDC, area: RECT, points: &[Point], color: [u8; 3], font: &HFONT) {
    unsafe {
        let frame = CreateSolidBrush(COLORREF(0x00_24_24_24));
        let _ = FillRect(hdc, &area, frame);
        let _ = DeleteObject(frame.into());

        let inset = s(10);
        let left = area.left + inset + s(28);
        let right = area.right - inset;
        let top = area.top + inset;
        let bottom = area.bottom - inset;
        let width = (right - left).max(4);
        let height = (bottom - top).max(4);

        let grid = CreatePen(PS_SOLID, 1, COLORREF(0x00_33_33_33));
        let old_pen = SelectObject(hdc, grid.into());
        let _ = SelectObject(hdc, (*font).into());
        SetTextColor(hdc, COLORREF(0x00_66_66_66));
        for pct in [0, 25, 50, 75, 100] {
            let y = bottom - (pct * (height - 1)) / 100;
            let _ = MoveToEx(hdc, left, y, None);
            let _ = LineTo(hdc, right, y);
            let label = wide(&format!("{pct}"));
            let _ = TextOutW(hdc, area.left + s(4), y - s(6), &label);
        }

        if points.len() < 2 {
            let _ = SelectObject(hdc, old_pen);
            let _ = DeleteObject(grid.into());
            SetTextColor(hdc, COLORREF(0x00_88_88_88));
            let empty = wide(&tr("Not enough history yet"));
            let _ = TextOutW(hdc, left + s(8), top + height / 2 - s(6), &empty);
            return;
        }

        let n = points.len() as i32;
        let mut curve = Vec::with_capacity(points.len());
        for (index, point) in points.iter().enumerate() {
            let x = left + (index as i32 * (width - 1)) / (n - 1).max(1);
            let level = point.c.clamp(0, 100);
            let y = bottom - (level * (height - 1)) / 100;
            curve.push(POINT { x, y });
        }
        let first = curve[0];
        let last = *curve.last().unwrap();

        let mut area_pts = curve.clone();
        area_pts.push(POINT { x: last.x, y: bottom });
        area_pts.push(POINT { x: first.x, y: bottom });
        let fill = CreateSolidBrush(colorref(soft_fill(color)));
        let null_pen = GetStockObject(NULL_PEN);
        let old_brush = SelectObject(hdc, fill.into());
        let _ = SelectObject(hdc, null_pen);
        let _ = Polygon(hdc, &area_pts);

        let stroke = CreatePen(PS_SOLID, s(2).max(1), colorref(color));
        let _ = SelectObject(hdc, stroke.into());
        let _ = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let _ = Polyline(hdc, &curve);

        let tip = CreateSolidBrush(colorref(color));
        let _ = SelectObject(hdc, tip.into());
        let r = s(3).max(2);
        let _ = Ellipse(hdc, last.x - r, last.y - r, last.x + r + 1, last.y + r + 1);

        let _ = SelectObject(hdc, old_pen);
        let _ = SelectObject(hdc, old_brush);
        let _ = DeleteObject(grid.into());
        let _ = DeleteObject(fill.into());
        let _ = DeleteObject(stroke.into());
        let _ = DeleteObject(tip.into());
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max { text.into() }
    else { format!("{}…", text.chars().take(max.saturating_sub(1)).collect::<String>()) }
}

fn hit_at(point: POINT) -> Option<Hit> {
    let hits = HITS.take();
    let hit = hits.iter().find(|(rect, _)| {
        point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
    }).map(|(_, hit)| *hit);
    HITS.set(hits);
    hit
}

fn client_point(lparam: LPARAM) -> POINT {
    POINT {
        x: (lparam.0 & 0xffff) as i16 as i32,
        y: (lparam.0 >> 16) as i16 as i32,
    }
}

unsafe extern "system" fn chart_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let point = client_point(lparam);
                if hit_at(point).is_none() && point.y < s(TITLE_H) {
                    DRAGGING.set(true);
                    let mut screen = point;
                    let _ = ClientToScreen(window, &mut screen);
                    DRAG_ORIGIN.set(screen);
                    let _ = SetCapture(window);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE if DRAGGING.get() => {
                let mut screen = client_point(lparam);
                let _ = ClientToScreen(window, &mut screen);
                let origin = DRAG_ORIGIN.get();
                let mut rect = RECT::default();
                let _ = GetWindowRect(window, &mut rect);
                let dx = screen.x - origin.x;
                let dy = screen.y - origin.y;
                DRAG_ORIGIN.set(screen);
                let _ = SetWindowPos(
                    window, None,
                    rect.left + dx, rect.top + dy, 0, 0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                if DRAGGING.get() {
                    DRAGGING.set(false);
                    let _ = ReleaseCapture();
                    return LRESULT(0);
                }
                let point = client_point(lparam);
                match hit_at(point) {
                    Some(Hit::Close) => close(),
                    Some(Hit::Range(range)) => {
                        VIEW.with(|v| {
                            if let Some(view) = v.borrow_mut().as_mut() {
                                view.range = range;
                            }
                        });
                        let _ = InvalidateRect(Some(window), None, false);
                    }
                    Some(Hit::Device(index)) => {
                        VIEW.with(|v| {
                            if let Some(view) = v.borrow_mut().as_mut() {
                                if index < view.devices.len() {
                                    view.selected = index;
                                }
                            }
                        });
                        let _ = InvalidateRect(Some(window), None, false);
                    }
                    None => {}
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
                close();
                LRESULT(0)
            }
            WM_CLOSE => {
                close();
                LRESULT(0)
            }
            WM_DESTROY => {
                WINDOW.set(HWND(std::ptr::null_mut()));
                VIEW.with(|v| *v.borrow_mut() = None);
                HITS.set(Vec::new());
                DRAGGING.set(false);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}
