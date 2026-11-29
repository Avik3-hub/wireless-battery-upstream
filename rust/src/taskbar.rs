use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::core::BOOL;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, w};

use wireless_battery::device::{self, DeviceKind, DeviceStatus, retain_missing_device};
use wireless_battery::{i18n::tr, tray_probe, util::wide};

const CLASS: PCWSTR = w!("WirelessBatteryController");
const VIEW_CLASS: PCWSTR = w!("WirelessBatteryTaskbar");
use crate::{flyout, history, preferences::{self, Preferences}, strip, support, updater};
const WM_PLACEMENT: u32 = WM_APP + 1;
const WM_OPEN_MENU: u32 = WM_APP + 2;
const WM_FLYOUT: u32 = WM_APP + 3;
const WM_TRAYICON: u32 = WM_APP + 4;
const TRAY_ICON_ID: u32 = 1;
const DRAG_TIMER: usize = 2;
const NOTICE_TIMER: usize = 3;
const DEVICE_CHANGE_TIMER: usize = 4;
const MENU_OUTSIDE_TIMER: usize = 5;
/// winuser DBT_* (not always exported by the windows crate feature set we use)
const DBT_DEVICEARRIVAL: usize = 0x8000;
const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;
const DBT_DEVNODES_CHANGED: usize = 0x0007;
const STATIC_CENTER: WINDOW_STYLE = WINDOW_STYLE(0x0001);

struct State {
    readings: Vec<DeviceStatus>,
    pending: Option<Receiver<Vec<DeviceStatus>>>,
    next: Instant,
    demo: bool,
    preferences: Preferences,
    misses: HashMap<String, u8>,
    job: Option<Receiver<Job>>,
    update: Option<updater::Release>,
    next_update: Instant,
    low_alerts: BTreeSet<String>,
    notified_update: Option<String>,
    /// USB plug/unplug asked for a presence refresh (rescan + faster poll).
    presence_urgent: bool,
    /// Another poll is needed after the in-flight one (device-change while busy).
    poll_again: bool,
}

enum Job {
    Report(String),
    Update(Result<Option<updater::Release>, String>, bool),
    Install(Result<(), String>),
}

struct Drag {
    capture: HWND,
    key: Option<String>,
    started: Instant,
    phase: Option<u32>,
    origin: POINT,
    cursor: POINT,
    /// Distance from the cell's left edge to the grab point.
    grab_dx: i32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static TIPS: RefCell<HashMap<isize, Tooltips>> = RefCell::new(HashMap::new());
    static CONTROLLER: Cell<HWND> = Cell::new(HWND(std::ptr::null_mut()));
    static VIEWS: RefCell<Vec<View>> = const { RefCell::new(Vec::new()) };
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    static NOTICE: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// Shell_NotifyIcon is present while the taskbar strip is hidden ("Show on the taskbar" off).
    static TRAY_VISIBLE: Cell<bool> = const { Cell::new(false) };
}

fn window_key(window: HWND) -> isize { window.0 as isize }

#[derive(Clone, Copy)]
struct View {
    taskbar: HWND,
    window: HWND,
    primary: bool,
}

impl View {
    unsafe fn create(taskbar: HWND, primary: bool) -> Option<Self> {
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let window = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_LAYERED, VIEW_CLASS, None, WS_CHILD,
                0, 0, 0, 0, Some(taskbar), None, Some(instance.into()), None).ok()?;
            Tooltips::attach(window);
            Some(Self { taskbar, window, primary })
        }
    }

    unsafe fn hide(self) {
        unsafe {
            let _ = ShowWindow(self.window, SW_HIDE);
        }
    }

    unsafe fn destroy(self) {
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

struct Tooltips {
    window: HWND,
    texts: Vec<Vec<u16>>,
}

impl Tooltips {
    fn attach(owner: HWND) {
        unsafe {
            let class = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_WIN95_CLASSES,
            };
            let _ = InitCommonControlsEx(&class);
            let Ok(window) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, TOOLTIPS_CLASSW,
                None, WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX), 0, 0, 0, 0,
                Some(owner), None, None, None) else { return };
            SendMessageW(window, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(420)));
            SendMessageW(window, TTM_SETDELAYTIME, Some(WPARAM(TTDT_INITIAL as usize)), Some(LPARAM(1200)));
            TIPS.with(|tips| tips.borrow_mut().insert(window_key(owner), Self { window, texts: Vec::new() }));
        }
    }

    fn refresh(&mut self, owner: HWND, height: i32, dpi: i32, readings: &[DeviceStatus]) {
        unsafe {
            SendMessageW(self.window, TTM_POP, None, None);
            for index in 0..self.texts.len() {
                let tool = tool_info(owner, index);
                SendMessageW(self.window, TTM_DELTOOLW, None, Some(LPARAM((&tool as *const TTTOOLINFOW) as isize)));
            }
            self.texts.clear();
            let mut left = 0;
            for (index, reading) in readings.iter().enumerate() {
                let right = left + strip::cell_width(reading, dpi);
                let name = &reading.name;
                let level = strip::label(reading);
                let state = if reading.charging && (reading.connected || reading.asleep) { tr("Charging") }
                    else if reading.asleep { tr("asleep") }
                    else if !reading.connected { tr("disconnected") }
                    else { String::new() };
                let mut text = format!("{name}\r\n{level}");
                if !state.is_empty() { text.push_str(&format!(" · {state}")); }
                if !reading.via.is_empty() { text.push_str(&format!("\r\n{}", tr(&reading.via))); }
                self.texts.push(wide(&text));
                let tool = TTTOOLINFOW {
                    rect: RECT { left, top: 0, right, bottom: height },
                    uFlags: TTF_SUBCLASS,
                    lpszText: PWSTR(self.texts.last_mut().unwrap().as_mut_ptr()),
                    ..tool_info(owner, index)
                };
                SendMessageW(self.window, TTM_ADDTOOLW, None, Some(LPARAM((&tool as *const TTTOOLINFOW) as isize)));
                left = right;
            }
        }
    }
}

fn tool_info(owner: HWND, index: usize) -> TTTOOLINFOW {
    TTTOOLINFOW { cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32, hwnd: owner, uId: index + 1, ..Default::default() }
}

impl State {
    fn visible(&self) -> Vec<DeviceStatus> {
        let mut visible: Vec<_> = self.readings.iter().filter(|reading| !self.preferences.hidden.contains(&reading.key)
            && (reading.key != "system:battery" || self.preferences.hidden.contains("system:battery-opt-in")))
            .collect();
        visible.sort_by_key(|reading| self.preferences.order.iter().position(|key| key == &reading.key).unwrap_or(usize::MAX));
        visible.into_iter().take(strip::CAPACITY).cloned().collect()
    }
    fn poll(&mut self) {
        if self.demo || self.pending.is_some() {
            self.poll_again = true;
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        self.next = Instant::now() + Duration::from_secs(60);
        std::thread::spawn(move || {
            let mut readings = crate::compatible::poll();
            if let Some(pc) = support::pc_battery() { readings.push(pc); }
            let _ = sender.send(readings);
        });
    }

    /// USB arrival/removal: clear HID cache and poll as soon as possible.
    fn on_device_change(&mut self) {
        if self.demo { return }
        device::invalidate_hid_cache();
        self.presence_urgent = true;
        self.next = Instant::now();
        self.poll();
    }

    fn receive(&mut self) -> bool {
        match self.pending.as_ref().map(Receiver::try_recv) {
            Some(Ok(incoming)) => {
                self.presence_urgent = false;
                let mut observed: Vec<_> = incoming.into_iter().filter(|d| d.percent >= 0 || !d.level_text.is_empty()).collect();
                crate::compatible::collapse_duplicates(&mut observed);
                for current in &observed { self.misses.remove(&current.key); }
                for previous in self.readings.drain(..) {
                    // Same physical device under another key/path (cable vs receiver / Nearlink) —
                    // do not keep a second gray entry beside the live one.
                    if observed.iter().any(|reading| crate::compatible::same_physical_device(reading, &previous)) {
                        continue;
                    }
                    if !observed.iter().any(|reading| reading.key == previous.key) {
                        let missed = self.misses.entry(previous.key.clone()).or_default();
                        *missed = missed.saturating_add(1);
                        // Receiver still there → asleep; hardware gone → keep gray as disconnected.
                        let plugged = previous.hw.is_some_and(device::hid_plugged);
                        if let Some(kept) = retain_missing_device(previous, *missed, plugged) {
                            observed.push(kept);
                        }
                    }
                }
                crate::compatible::collapse_duplicates(&mut observed);
                observed.sort_by_key(|reading| {
                    let kind = match reading.kind {
                        DeviceKind::Headset | DeviceKind::Earbuds => 0,
                        DeviceKind::Mouse => 1,
                        DeviceKind::Keyboard => 2,
                        _ => 3,
                    };
                    (!reading.connected || reading.asleep, kind, reading.name.to_lowercase())
                });
                self.readings = observed;
                crate::remembered::save(&self.readings);
                if !self.demo {
                    history::record_all(&self.readings.iter().filter(|r| r.connected && !r.asleep).cloned().collect::<Vec<_>>());
                }
                self.pending = None;
                if self.poll_again {
                    self.poll_again = false;
                    device::invalidate_hid_cache();
                    self.poll();
                }
                true
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.pending = None;
                false
            }
            _ => false,
        }
    }

    fn do_job(&mut self, operation: impl FnOnce() -> Job + Send + 'static) {
        if self.demo || self.job.is_some() { return }
        let (send, receive) = mpsc::channel();
        self.job = Some(receive);
        std::thread::spawn(move || { let _ = send.send(operation()); });
    }

    fn check_updates(&mut self, manual: bool) {
        if self.demo || self.job.is_some() { return }
        self.next_update = Instant::now() + Duration::from_secs(6 * 60 * 60);
        self.do_job(move || Job::Update(updater::check(), manual));
    }

    fn finished_job(&mut self) -> Option<Job> {
        match self.job.as_ref()?.try_recv() {
            Ok(job) => { self.job = None; Some(job) }
            Err(mpsc::TryRecvError::Disconnected) => { self.job = None; None }
            Err(mpsc::TryRecvError::Empty) => None,
        }
    }

    fn low_battery_notice(&mut self) -> String {
        let threshold = self.preferences.low_battery;
        let mut notices = Vec::new();
        for reading in &self.readings {
            if !reading.connected || reading.asleep { continue }
            if reading.charging || reading.full || reading.percent > threshold {
                self.low_alerts.remove(&reading.key);
            } else if reading.percent >= 0 && reading.percent <= threshold
                && !self.preferences.hidden.contains(&reading.key)
                && (reading.key != "system:battery" || self.preferences.hidden.contains("system:battery-opt-in"))
                && self.low_alerts.insert(reading.key.clone()) {
                notices.push(format!("{} · {} · {}%", tr("Plug in soon"), reading.name, reading.percent));
            }
        }
        notices.join("\r\n")
    }
}

pub fn run(demo: bool, exit: bool, updated: bool) {
    unsafe {
        let Ok(mutex) = CreateMutexW(None, true, w!("Local\\WirelessBatteryMonitor")) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(window) = FindWindowW(CLASS, None) {
                let _ = PostMessageW(Some(window), if exit { WM_CLOSE } else { WM_OPEN_MENU }, WPARAM(0), LPARAM(0));
            }
            let _ = CloseHandle(mutex);
            return;
        }
        if !exit { run_window(demo, updated); }
        let _ = CloseHandle(mutex);
    }
}

unsafe fn run_window(demo: bool, updated: bool) {
    unsafe {
        let Ok(instance) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc), hInstance: instance.into(), lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default()
        };
        if RegisterClassW(&class) == 0 { return }
        if RegisterClassW(&WNDCLASSW { lpszClassName: VIEW_CLASS,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..class }) == 0 { return }
        STATE.with(|state| *state.borrow_mut() = Some(State {
            readings: if demo {
                [("Wireless headset", DeviceKind::Headset, 24, false), ("Wireless mouse", DeviceKind::Mouse, 58, true), ("Wireless keyboard", DeviceKind::Keyboard, 91, false)]
                    .into_iter().map(|(name, kind, percent, charging)| DeviceStatus {
                        name: name.into(), key: name.into(), kind, percent, charging, ..Default::default()
                    }).collect()
            } else {
                let mut recalled = crate::remembered::load();
                // Collapse cable/receiver aliases (ATK mouse vs Nearlink, Nova 4 paths, …)
                // so the menu never shows two checkmarks for one peripheral at startup.
                crate::compatible::collapse_duplicates(&mut recalled);
                recalled
            },
            pending: None, next: Instant::now(), demo, preferences: Preferences::load(demo),
            misses: HashMap::new(), job: None, update: None,
            next_update: Instant::now() + Duration::from_secs(30),
            low_alerts: BTreeSet::new(), notified_update: None,
            presence_urgent: false, poll_again: false,
        }));
        let Ok(window) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS, w!("Wireless Battery"), WS_POPUP, 0, 0, 0, 0,
            None, None, Some(instance.into()), None) else { return };
        CONTROLLER.set(window);
        sync_tray_icon(window);
        SetTimer(Some(window), 1, 1000, None);
        SendMessageW(window, WM_TIMER, Some(WPARAM(1)), None);
        if updated { notice(window, &format!("{} {}", tr("Update installed"), env!("CARGO_PKG_VERSION"))); }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_TIMER if wparam.0 == DRAG_TIMER => {
                let phase = DRAG.with(|state| {
                    let mut state = state.borrow_mut();
                    let drag = state.as_mut()?;
                    if drag.key.is_none() { return None }
                    if drag.started.elapsed() < Duration::from_millis(450) { return None }
                    drag.phase = Some(drag.phase.unwrap_or(0).wrapping_add(1));
                    drag.phase
                });
                if phase.is_some() { repaint_taskbars(); }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == NOTICE_TIMER => {
                close_notice(window);
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == DEVICE_CHANGE_TIMER => {
                let _ = KillTimer(Some(window), DEVICE_CHANGE_TIMER);
                STATE.with(|state| {
                    if let Some(state) = state.borrow_mut().as_mut() {
                        state.on_device_change();
                    }
                });
                LRESULT(0)
            }
            WM_DEVICECHANGE => {
                let event = wparam.0;
                if matches!(event, DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE | DBT_DEVNODES_CHANGED) {
                    // Debounce the burst of USB plug/unplug notifications.
                    let _ = SetTimer(Some(window), DEVICE_CHANGE_TIMER, 400, None);
                }
                LRESULT(1)
            }
            WM_TIMER | WM_PLACEMENT => {
                let (readings, changed, job, warning) = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    let changed = state.receive();
                    if Instant::now() >= state.next { state.poll(); }
                    if Instant::now() >= state.next_update { state.check_updates(false); }
                    let warning = if changed { state.low_battery_notice() } else { String::new() };
                    (state.visible(), changed, state.finished_job(), warning)
                });
                sync_taskbars(&readings, changed);
                if changed { refresh_flyout(); }
                if !warning.is_empty() { notice(window, &warning); }
                if let Some(job) = job { complete_job(window, job); }
                LRESULT(0)
            }
            WM_RBUTTONUP | WM_OPEN_MENU => {
                flyout::close();
                menu(window);
                LRESULT(0)
            }
            WM_TRAYICON => {
                let event = (lparam.0 as u32) & 0xffff;
                match event {
                    WM_LBUTTONUP => {
                        let mut point = POINT::default();
                        let _ = GetCursorPos(&mut point);
                        open_flyout_at(point);
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        flyout::close();
                        menu(window);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_FLYOUT => {
                handle_flyout_action(window, wparam.0, lparam.0);
                LRESULT(0)
            }
            WM_LBUTTONDOWN if window != CONTROLLER.get() => {
                start_drag(window, client_point(lparam));
                LRESULT(0)
            }
            WM_MOUSEMOVE if window != CONTROLLER.get() => {
                drag_over(window, client_point(lparam));
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED if window != CONTROLLER.get() => {
                finish_drag(window);
                LRESULT(0)
            }
            WM_NCHITTEST if window != CONTROLLER.get() => LRESULT(HTCLIENT as isize),
            WM_MOUSEACTIVATE if window != CONTROLLER.get() => LRESULT(MA_NOACTIVATE as isize),
            WM_DESTROY => {
                if let Some(tips) = TIPS.with(|tips| tips.borrow_mut().remove(&window_key(window))) {
                    let _ = DestroyWindow(tips.window);
                }
                if CONTROLLER.get() == window {
                    remove_tray_icon(window);
                    close_notice(window);
                    for view in VIEWS.with(|views| std::mem::take(&mut *views.borrow_mut())) { view.destroy(); }
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

unsafe fn sync_taskbars(readings: &[DeviceStatus], changed: bool) {
    unsafe {
        let mut bars = Vec::new();
        if let Ok(bar) = FindWindowW(w!("Shell_TrayWnd"), None) { bars.push((bar, true)); }
        let mut after = None;
        while let Ok(bar) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), None) {
            bars.push((bar, false));
            after = Some(bar);
        }
        let (removed, active) = VIEWS.with(|views| {
            let mut views = views.borrow_mut();
            let mut removed = Vec::new();
            views.retain(|view| {
                if bars.contains(&(view.taskbar, view.primary)) && IsWindow(Some(view.window)).as_bool()
                { true } else { removed.push(*view); false }
            });
            for (bar, primary) in bars {
                if views.iter().any(|view| view.taskbar == bar) { continue }
                if let Some(view) = View::create(bar, primary) { views.push(view); }
            }
            (removed, views.clone())
        });
        for view in removed { view.destroy(); }
        for view in active { place(view, readings, changed); }
    }
}

unsafe fn place(view: View, readings: &[DeviceStatus], changed: bool) {
    unsafe {
        let anchor = (|| {
            let bar = view.taskbar;
            if readings.is_empty() || !IsWindowVisible(bar).as_bool() { return None }
            let display = monitor_name(bar)?;
            if !STATE.with(|state| state.borrow().as_ref().unwrap().preferences.shows_on(&display)) { return None }
            let (mut bar_bounds, mut tray_bounds) = (RECT::default(), RECT::default());
            GetWindowRect(bar, &mut bar_bounds).ok()?;
            let height = bar_bounds.bottom - bar_bounds.top;
            let scale = GetDpiForWindow(bar).max(96) as i32;
            let width: i32 = readings.iter().map(|reading| strip::cell_width(reading, scale)).sum();
            if !(24..110).contains(&height) { return None }
            let fallback = [w!("TrayNotifyWnd"), w!("ClockButton")].into_iter().find_map(|class| {
                let child = FindWindowExW(Some(bar), None, class, None).ok()?;
                GetWindowRect(child, &mut tray_bounds).ok()?;
                (tray_bounds.left > bar_bounds.left && tray_bounds.left < bar_bounds.right).then_some(tray_bounds.left)
            });
            let notify = CONTROLLER.get();
            let edge = match tray_probe::tray_left(bar, bar_bounds, notify, WM_PLACEMENT) {
                tray_probe::TrayEdge::Known(edge) => fallback.map_or(edge, |safe| edge.min(safe)),
                _ => fallback?,
            };
            let gap = if view.primary { strip::scaled(4, scale) } else { -strip::scaled(5, scale) };
            let x = edge - width + gap;
            if x <= bar_bounds.left + (bar_bounds.right - bar_bounds.left) / 3 { return None }
            let room = tray_probe::room(bar, bar_bounds, x, edge, notify, WM_PLACEMENT, Duration::from_secs(2), IsWindowVisible(view.window).as_bool());
            (room != Some(false)).then_some((POINT { x, y: bar_bounds.top }, x - bar_bounds.left, SIZE { cx: width, cy: height }, scale))
        })();
        if let Some((position, left, size, dpi)) = anchor {
            let mut old = RECT::default();
            let same_bounds = GetWindowRect(view.window, &mut old).is_ok()
                && old.left == position.x && old.top == position.y
                && old.right == position.x + size.cx && old.bottom == position.y + size.cy;
            if changed || !same_bounds || !IsWindowVisible(view.window).as_bool() {
                if !same_bounds {
                    let _ = SetWindowPos(view.window, Some(HWND_TOP), left, 0, size.cx, size.cy, SWP_NOACTIVATE);
                }
                let drag_paint = DRAG.with(|drag| {
                    let drag = drag.borrow();
                    let drag = drag.as_ref()?;
                    let phase = drag.phase?;
                    Some(strip::DragPaint {
                        key: drag.key.clone()?,
                        cursor_x: drag.cursor.x,
                        grab_dx: drag.grab_dx,
                        phase,
                    })
                });
                let dragging = drag_paint.is_some();
                if strip::render(view.window, size, dpi, readings, drag_paint.as_ref()) {
                    let _ = ShowWindow(view.window, SW_SHOWNOACTIVATE);
                    TIPS.with(|tips| {
                        if let Some(tips) = tips.borrow_mut().get_mut(&window_key(view.window)) {
                            if !dragging { tips.refresh(view.window, size.cy, dpi, readings); }
                        }
                    });
                    if !dragging && let Some(path) = std::env::var_os("WIRELESS_BATTERY_WIDGET_LOG") {
                        use std::io::Write;
                        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                            let sample = POINT { x: position.x + strip::scaled(29, dpi), y: position.y + size.cy / 2 };
                            let clickable = WindowFromPoint(sample) == view.window;
                            let _ = writeln!(file, "{}: {} devices; x={}, y={}, width={}, height={}; visible={}; click target={clickable}",
                                if view.primary { "Primary" } else { "Secondary" },
                                readings.len(), position.x, position.y, size.cx, size.cy, IsWindowVisible(view.window).as_bool());
                        }
                    }
                } else {
                    view.hide();
                }
            }
        } else {
            view.hide();
        }
    }
}

fn client_point(lparam: LPARAM) -> POINT {
    POINT { x: i32::from(lparam.0 as i16), y: i32::from((lparam.0 >> 16) as i16) }
}

fn hit_device(window: HWND, x: i32, readings: &[DeviceStatus]) -> Option<usize> {
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    if x < 0 { return None }
    let mut right = 0;
    readings.iter().position(|reading| {
        right += strip::cell_width(reading, dpi);
        x < right
    })
}

fn cell_left(window: HWND, key: &str, readings: &[DeviceStatus]) -> i32 {
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let mut left = 0;
    for reading in readings {
        if reading.key == key { return left }
        left += strip::cell_width(reading, dpi);
    }
    left
}

fn start_drag(window: HWND, point: POINT) {
    let (key, grab_dx) = STATE.with(|state| {
        let readings = state.borrow().as_ref().unwrap().visible();
        if readings.len() < 2 {
            return (None, 0);
        }
        let Some(index) = hit_device(window, point.x, &readings) else { return (None, 0) };
        let key = readings[index].key.clone();
        let grab_dx = point.x - cell_left(window, &key, &readings);
        (Some(key), grab_dx.max(0))
    });
    DRAG.with(|drag| *drag.borrow_mut() = Some(Drag {
        capture: window, key, started: Instant::now(), phase: None,
        origin: point, cursor: point, grab_dx,
    }));
    unsafe {
        SetCapture(window);
        SetTimer(Some(CONTROLLER.get()), DRAG_TIMER, 80, None);
    }
}

fn drag_over(window: HWND, point: POINT) {
    let key = DRAG.with(|state| {
        let mut state = state.borrow_mut();
        let Some(drag) = state.as_mut().filter(|drag| drag.capture == window) else { return None };
        drag.cursor = point;
        if drag.phase.is_none() {
            let dx = (point.x - drag.origin.x).abs();
            let dy = (point.y - drag.origin.y).abs();
            if drag.key.is_some() && (dx >= 6 || dy >= 6 || drag.started.elapsed() >= Duration::from_millis(450)) {
                drag.phase = Some(0);
            }
        }
        drag.phase.and(drag.key.clone())
    });
    let Some(key) = key else { return };
    let moved = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let state = state.as_mut().unwrap();
        let readings = state.visible();
        let Some(from) = readings.iter().position(|reading| reading.key == key) else { return false };
        let Some(to) = hit_device(window, point.x, &readings) else { return false };
        if from == to { return false }
        let mut order: Vec<_> = readings.iter().map(|reading| reading.key.clone()).collect();
        let moved = order.remove(from);
        order.insert(to, moved);
        order.extend(state.preferences.order.iter().filter(|key| !readings.iter().any(|reading| &reading.key == *key)).cloned());
        state.preferences.order = order;
        true
    });
    // Always repaint while dragging so the floating chip tracks the cursor.
    let _ = moved;
    repaint_taskbars();
}

fn finish_drag(window: HWND) {
    let drag = DRAG.with(|state| {
        let mut state = state.borrow_mut();
        if state.as_ref().is_some_and(|drag| drag.capture == window) { state.take() } else { None }
    });
    let Some(drag) = drag else { return };
    unsafe {
        let _ = KillTimer(Some(CONTROLLER.get()), DRAG_TIMER);
        let _ = ReleaseCapture();
    }
    if drag.phase.is_some() {
        STATE.with(|state| {
            let state = state.borrow();
            if let Some(state) = state.as_ref() && !state.demo { state.preferences.save(); }
        });
        repaint_taskbars();
    } else {
        open_flyout(window);
    }
}

fn open_flyout(anchor_window: HWND) {
    let mut rect = RECT::default();
    unsafe { let _ = GetWindowRect(anchor_window, &mut rect); }
    open_flyout_at(POINT { x: rect.right, y: rect.top });
}

fn flyout_settings_state() -> flyout::SettingsState {
    STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref().unwrap();
        let current = current_displays();
        let mut names = current.clone();
        if let Some(selected) = &state.preferences.displays {
            names.extend(selected.iter().cloned());
        }
        let monitors = ordered_displays(names).into_iter().map(|(id, label)| {
            let selected = state.preferences.displays.as_ref().is_some_and(|set| set.contains(&id));
            let connected = current.contains(&id);
            flyout::MonitorChoice { label, id, selected, connected }
        }).collect();
        flyout::SettingsState {
            widget: state.preferences.widget,
            startup: state.preferences.startup,
            all_monitors: state.preferences.displays.is_none(),
            monitors,
        }
    })
}

fn refresh_flyout() {
    let readings = STATE.with(|state| state.borrow().as_ref().unwrap().visible());
    let low = STATE.with(|state| state.borrow().as_ref().unwrap().preferences.low_battery);
    flyout::refresh_if_open(&readings, low, flyout_settings_state());
}

fn open_flyout_at(anchor: POINT) {
    let readings = STATE.with(|state| state.borrow().as_ref().unwrap().visible());
    let low_battery = STATE.with(|state| state.borrow().as_ref().unwrap().preferences.low_battery);
    let settings = flyout_settings_state();
    let controller = CONTROLLER.get();
    let controller_raw = controller.0 as isize;
    let (send, receive) = mpsc::channel();
    flyout::toggle(controller, anchor, &readings, low_battery, settings, send);
    std::thread::spawn(move || {
        while let Ok(action) = receive.recv() {
            let (code, extra) = match action {
                flyout::Action::Refresh => (1, 0),
                flyout::Action::SetupDevice => (2, 0),
                flyout::Action::CycleLowBattery => (3, 0),
                flyout::Action::ToggleStartup => (4, 0),
                flyout::Action::ToggleWidget => (5, 0),
                flyout::Action::SetAllMonitors => (6, 0),
                flyout::Action::ToggleMonitor(index) => (7, index as isize),
            };
            unsafe {
                let _ = PostMessageW(Some(HWND(controller_raw as *mut _)), WM_FLYOUT, WPARAM(code), LPARAM(extra));
            }
        }
    });
}

fn handle_flyout_action(window: HWND, code: usize, extra: isize) {
    match code {
        1 => STATE.with(|state| state.borrow_mut().as_mut().unwrap().poll()),
        2 => {
            if let Some(message) = flyout::run_setup_wizard(window) {
                notice(window, &message);
                STATE.with(|state| state.borrow_mut().as_mut().unwrap().poll());
            }
        }
        3 => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                state.preferences.cycle_low_battery();
                if !state.demo { state.preferences.save(); }
            });
            refresh_flyout();
        }
        4 => {
            let ok = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                let ok = state.preferences.toggle_startup();
                if ok && !state.demo { state.preferences.save(); }
                ok
            });
            if ok {
                refresh_flyout();
            } else {
                info(&tr("Could not change Windows startup."));
            }
        }
        5 => {
            let readings = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                state.preferences.widget = !state.preferences.widget;
                if !state.demo { state.preferences.save(); }
                state.visible()
            });
            unsafe {
                sync_taskbars(&readings, true);
                sync_tray_icon(CONTROLLER.get());
            }
            refresh_flyout();
        }
        6 => {
            let readings = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                state.preferences.displays = None;
                if !state.demo { state.preferences.save(); }
                state.visible()
            });
            unsafe { sync_taskbars(&readings, true); }
            refresh_flyout();
        }
        7 => {
            let index = extra as usize;
            let id = flyout_settings_state().monitors.get(index).map(|m| m.id.clone());
            if let Some(display) = id {
                let readings = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    state.preferences.toggle_display(&display);
                    if !state.demo { state.preferences.save(); }
                    state.visible()
                });
                unsafe { sync_taskbars(&readings, true); }
                refresh_flyout();
            }
        }
        _ => {}
    }
}

fn repaint_taskbars() {
    let readings = STATE.with(|state| state.borrow().as_ref().unwrap().visible());
    unsafe { sync_taskbars(&readings, true); }
}

fn tray_data(window: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: WM_TRAYICON,
        ..Default::default()
    };
    let tip = wide("Wireless Battery");
    let len = tip.len().saturating_sub(1).min(data.szTip.len() - 1);
    data.szTip[..len].copy_from_slice(&tip[..len]);
    data.szTip[len] = 0;
    data
}

unsafe fn load_app_icon() -> HICON {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        // Resource 1 is WirelessBattery.ico (see rust/res/resources.rs).
        LoadImageW(
            Some(instance.into()),
            PCWSTR(1usize as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )
        .ok()
        .map(|handle| HICON(handle.0))
        .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
        .unwrap_or_default()
    }
}

/// Show a notification-area icon when the taskbar strip is off; remove it when the strip is on.
unsafe fn sync_tray_icon(window: HWND) {
    unsafe {
        let want = STATE.with(|state| !state.borrow().as_ref().unwrap().preferences.widget);
        let shown = TRAY_VISIBLE.get();
        if want == shown { return }
        if want {
            let mut data = tray_data(window);
            data.hIcon = load_app_icon();
            if Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                TRAY_VISIBLE.set(true);
            }
        } else {
            let data = tray_data(window);
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            TRAY_VISIBLE.set(false);
        }
    }
}

unsafe fn remove_tray_icon(window: HWND) {
    unsafe {
        if !TRAY_VISIBLE.get() { return }
        let data = tray_data(window);
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        TRAY_VISIBLE.set(false);
    }
}

fn monitor_name(window: HWND) -> Option<String> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    if !unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() { return None }
    let name = wireless_battery::util::from_wide(&info.szDevice);
    (!name.is_empty()).then_some(name)
}

fn monitor_layout(name: &str) -> Option<(RECT, bool)> {
    struct Ctx<'a> {
        needle: &'a str,
        found: Option<(RECT, bool)>,
    }
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(data.0 as *mut Ctx<'_>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
            return BOOL(1);
        }
        let device = wireless_battery::util::from_wide(&info.szDevice);
        if device.eq_ignore_ascii_case(ctx.needle) {
            let primary = info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0;
            ctx.found = Some((info.monitorInfo.rcMonitor, primary));
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Ctx { needle: name, found: None };
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.found
}

/// Order like Windows Display Settings Identify: primary = Display 1, then left→right / top→bottom.
/// GDI names (`\\.\DISPLAY1`) often disagree with that numbering (e.g. primary can be DISPLAY2).
fn ordered_displays(names: impl IntoIterator<Item = String>) -> Vec<(String, String)> {
    let mut rows: Vec<(String, RECT, bool)> = names
        .into_iter()
        .map(|id| {
            let (rect, primary) = monitor_layout(&id).unwrap_or((RECT::default(), false));
            (id, rect, primary)
        })
        .collect();
    rows.sort_by(|a, b| match (a.2, b.2) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => (a.1.left, a.1.top, &a.0).cmp(&(b.1.left, b.1.top, &b.0)),
    });
    rows.into_iter()
        .enumerate()
        .map(|(index, (id, _, _))| {
            let label = wireless_battery::i18n::trf("Display {number}", &[("number", &(index + 1).to_string())]);
            (id, label)
        })
        .collect()
}

fn info(text: &str) {
    unsafe { MessageBoxW(None, PCWSTR(wide(text).as_ptr()), w!("Wireless Battery"), MB_OK | MB_ICONINFORMATION); }
}

fn close_notice(owner: HWND) {
    unsafe {
        let _ = KillTimer(Some(owner), NOTICE_TIMER);
        let old = NOTICE.replace(HWND(std::ptr::null_mut()));
        if !old.is_invalid() { let _ = DestroyWindow(old); }
    }
}

fn notice(owner: HWND, text: &str) {
    close_notice(owner);
    unsafe {
        let Ok(bar) = FindWindowW(w!("Shell_TrayWnd"), None) else { return };
        let mut area = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&mut area as *mut RECT).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_err() { return }
        let dpi = GetDpiForWindow(bar).max(96) as i32;
        let width = strip::scaled(370, dpi).min(area.right - area.left);
        let height = strip::scaled(48 + (text.lines().count().saturating_sub(1).min(8) as i32) * 20, dpi);
        let text = wide(&format!("\r\n{text}"));
        let Ok(window) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("STATIC"), PCWSTR(text.as_ptr()), WS_POPUP | WS_BORDER | STATIC_CENTER,
            area.right - width - 12, area.bottom - height - 12, width, height,
            Some(owner), None, None, None) else { return };
        SendMessageW(window, WM_SETFONT, Some(WPARAM(GetStockObject(DEFAULT_GUI_FONT).0 as usize)), None);
        NOTICE.set(window);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        SetTimer(Some(owner), NOTICE_TIMER, 6000, None);
    }
}

fn complete_job(window: HWND, job: Job) {
    match job {
        Job::Report(text) => {
            notice(window, &if support::copy_to_clipboard(window, &text) { tr("Device report copied to clipboard.") }
                else { tr("Could not copy the device report.") });
        }
        Job::Update(Ok(update), manual) => {
            let new_version = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                let version = update.as_ref().map(|release| release.version.clone());
                let announce = version != state.notified_update;
                if announce && version.is_some() { state.notified_update = version.clone(); }
                state.update = update;
                version.filter(|_| announce)
            });
            if manual {
                let available = STATE.with(|state| state.borrow().as_ref().unwrap().update.as_ref().map(|release| release.version.clone()));
                if let Some(version) = available {
                    let message = format!("{} {version}", tr("Install update"));
                    if unsafe { MessageBoxW(None, PCWSTR(wide(&message).as_ptr()), w!("Wireless Battery"),
                        MB_YESNO | MB_ICONINFORMATION) } == IDYES { start_update(); }
                } else { info(&tr("No newer release is available.")); }
            } else if let Some(version) = new_version {
                notice(window, &format!("{} {version}", tr("Update available")));
            }
        }
        Job::Update(Err(error), true) | Job::Install(Err(error)) => info(&error),
        _ => {}
    }
}

fn start_update() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let state = state.as_mut().unwrap();
        if state.job.is_none() && let Some(release) = state.update.take() {
            state.do_job(move || Job::Install(updater::install(&release)));
        }
    });
}

fn current_displays() -> BTreeSet<String> {
    let mut current = BTreeSet::new();
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), None) && let Some(display) = monitor_name(primary) {
            current.insert(display);
        }
        let mut after = None;
        while let Ok(bar) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), None) {
            if let Some(display) = monitor_name(bar) { current.insert(display); }
            after = Some(bar);
        }
    }
    current
}

/// Build the Settings submenu (widget / monitors / startup) used by the tray menu and flyout.
unsafe fn build_settings_menu(displays: &mut Vec<String>) -> Option<HMENU> {
    unsafe {
        let settings = CreatePopupMenu().ok()?;
        let current = current_displays();
        STATE.with(|state| {
            let state = state.borrow();
            let state = state.as_ref().unwrap();
            if let Ok(screens) = CreatePopupMenu() {
                let mut names = current.clone();
                if let Some(selected) = &state.preferences.displays { names.extend(selected.iter().cloned()); }
                for (name, mut label) in ordered_displays(names) {
                    if !current.contains(&name) { label.push_str(&format!(" ({})", tr("disconnected"))); }
                    let selected = state.preferences.displays.as_ref().is_some_and(|selected| selected.contains(&name));
                    let _ = AppendMenuW(screens, checked(selected), displays.len() + 100, PCWSTR(wide(&label).as_ptr()));
                    displays.push(name);
                }
                if !displays.is_empty() { let _ = AppendMenuW(screens, MF_SEPARATOR, 0, None); }
                let _ = AppendMenuW(screens, checked(state.preferences.displays.is_none()), 5, PCWSTR(wide(&tr("All monitors")).as_ptr()));
                let _ = AppendMenuW(settings, MF_POPUP, screens.0 as usize, PCWSTR(wide(&tr("Show widget on")).as_ptr()));
            }
            let _ = AppendMenuW(settings, checked(state.preferences.widget), 3, PCWSTR(wide(&tr("Show on the taskbar")).as_ptr()));
            let _ = AppendMenuW(settings, checked(state.preferences.startup), 4, PCWSTR(wide(&tr("Start with Windows")).as_ptr()));
        });
        Some(settings)
    }
}

/// Dismiss TrackPopupMenu when the user clicks empty space outside any #32768 menu window
/// (same idea as the flyout's GetAsyncKeyState outside timer).
unsafe extern "system" fn menu_outside_timer(_window: HWND, _msg: u32, _id: usize, _time: u32) {
    unsafe {
        let left = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16) & 0x8000 != 0;
        let right = (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16) & 0x8000 != 0;
        if !left && !right { return }
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor).is_err() { return }
        let mut hwnd = WindowFromPoint(cursor);
        while !hwnd.is_invalid() {
            let mut buf = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut buf);
            let class = String::from_utf16_lossy(&buf[..n as usize]);
            if class == "#32768" { return }
            match GetParent(hwnd) {
                Ok(parent) if !parent.is_invalid() && parent.0 != hwnd.0 => hwnd = parent,
                _ => break,
            }
        }
        let _ = EndMenu();
    }
}

unsafe fn track_menu_at(menu: HMENU, window: HWND, point: POINT, align: TRACK_POPUP_MENU_FLAGS) -> i32 {
    unsafe {
        let _ = SetForegroundWindow(window);
        let _ = SetTimer(Some(window), MENU_OUTSIDE_TIMER, 50, Some(menu_outside_timer));
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_LEFTBUTTON | TPM_RIGHTBUTTON | align,
            point.x, point.y, None, window, None,
        );
        let _ = KillTimer(Some(window), MENU_OUTSIDE_TIMER);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        command.0
    }
}

unsafe fn track_menu(menu: HMENU, window: HWND) -> i32 {
    unsafe {
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        track_menu_at(menu, window, point, TPM_BOTTOMALIGN)
    }
}

fn apply_menu_command(command: i32, displays: &[String], device_keys: &[String], can_install: bool) {
    match command {
        1 => STATE.with(|state| state.borrow_mut().as_mut().unwrap().poll()),
        2 => unsafe { let _ = DestroyWindow(CONTROLLER.get()); },
        4 => {
            let ok = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                let ok = state.preferences.toggle_startup();
                if ok && !state.demo { state.preferences.save(); }
                ok
            });
            if !ok { info(&tr("Could not change Windows startup.")); }
        }
        6 => STATE.with(|state| {
            let mut state = state.borrow_mut();
            let state = state.as_mut().unwrap();
            let readings = state.readings.clone();
            state.do_job(move || Job::Report(support::device_report(readings)));
        }),
        7 if can_install => start_update(),
        7 => STATE.with(|state| state.borrow_mut().as_mut().unwrap().check_updates(true)),
        value if value == 3 || value == 5 || value >= 100 => {
            let readings = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                match value {
                    3 => state.preferences.widget = !state.preferences.widget,
                    5 => state.preferences.displays = None,
                    100..1000 => {
                        if let Some(display) = displays.get((value - 100) as usize) { state.preferences.toggle_display(display); }
                    }
                    _ => {
                        if let Some(key) = device_keys.get((value - 1000) as usize) {
                            let key = if key == "system:battery" { "system:battery-opt-in" } else { key };
                            if !state.preferences.hidden.remove(key) { state.preferences.hidden.insert(key.to_owned()); }
                        }
                    }
                }
                if !state.demo { state.preferences.save(); }
                state.visible()
            });
            unsafe {
                sync_taskbars(&readings, true);
                sync_tray_icon(CONTROLLER.get());
            }
        }
        _ => {}
    }
}

unsafe fn settings_menu(window: HWND) {
    unsafe {
        let mut displays = Vec::new();
        let Some(menu) = build_settings_menu(&mut displays) else { return };
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        let command = track_menu_at(menu, window, point, TPM_BOTTOMALIGN);
        let _ = DestroyMenu(menu);
        apply_menu_command(command, &displays, &[], false);
        refresh_flyout();
    }
}

unsafe fn menu(window: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        TIPS.with(|tips| {
            if let Some(tips) = tips.borrow().get(&window_key(window)) { SendMessageW(tips.window, TTM_POP, None, None); }
        });
        let _ = AppendMenuW(menu, MF_GRAYED, 0, w!("Wireless Battery"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let mut displays = Vec::new();
        let mut device_keys = Vec::new();
        let mut can_install = false;
        STATE.with(|state| {
            let state = state.borrow();
            let state = state.as_ref().unwrap();
            if state.readings.is_empty() {
                let _ = AppendMenuW(menu, MF_GRAYED, 0, PCWSTR(wide(&tr("No devices found")).as_ptr()));
            }
            for (index, reading) in state.readings.iter().enumerate() {
                let value = strip::label(reading);
                let name = if reading.key == "system:battery" { tr("PC battery") } else { reading.name.clone() };
                let label = if !reading.connected {
                    format!("{name} · {value} · {}", tr("disconnected"))
                } else if reading.asleep {
                    format!("{name} · {value} · {}", tr("asleep"))
                } else {
                    format!("{name} · {value}")
                };
                let shown = if reading.key == "system:battery" {
                    state.preferences.hidden.contains("system:battery-opt-in")
                } else { !state.preferences.hidden.contains(&reading.key) };
                device_keys.push(reading.key.clone());
                let _ = AppendMenuW(menu, checked(shown), index + 1000, PCWSTR(wide(&label.replace('&', "&&")).as_ptr()));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        });
        if let Some(settings) = build_settings_menu(&mut displays) {
            let _ = AppendMenuW(menu, MF_POPUP, settings.0 as usize, PCWSTR(wide(&tr("Settings")).as_ptr()));
        }
        STATE.with(|state| {
            let state = state.borrow();
            let state = state.as_ref().unwrap();
            can_install = state.update.is_some() && state.job.is_none();
            let flags = if state.job.is_some() { MF_GRAYED } else { MF_STRING };
            let update = if can_install { tr("Install update") } else { tr("Check for updates...") };
            let _ = AppendMenuW(menu, flags, 7, PCWSTR(wide(&update).as_ptr()));
            let _ = AppendMenuW(menu, flags, 6, PCWSTR(wide(&tr("Copy device report")).as_ptr()));
        });
        let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(wide(&tr("Refresh devices")).as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(wide(&tr("Exit")).as_ptr()));
        let command = track_menu(menu, window);
        let _ = DestroyMenu(menu);
        apply_menu_command(command, &displays, &device_keys, can_install);
    }
}

fn checked(value: bool) -> MENU_ITEM_FLAGS {
    if value { MF_STRING | MF_CHECKED } else { MF_STRING }
}
