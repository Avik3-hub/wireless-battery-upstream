use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, COLORREF, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::core::BOOL;
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_ENABLED, DWMNCRENDERINGPOLICY, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, w};

use wireless_battery::device::{self, DeviceKind, DeviceStatus, retain_missing_device};
use wireless_battery::{i18n::tr, tray_probe, ui_fonts, util::wide};

const CLASS: PCWSTR = w!("WirelessBatteryController");
const VIEW_CLASS: PCWSTR = w!("WirelessBatteryTaskbar");
const NOTICE_CLASS: PCWSTR = w!("WirelessBatteryNotice");
use crate::{chart, dpi, flyout, history, preferences::Preferences, strip, support, updater};
const NOTICE_CORAL: [u8; 3] = [0xFF, 0x6B, 0x6B];
const WM_PLACEMENT: u32 = WM_APP + 1;
const WM_OPEN_MENU: u32 = WM_APP + 2;
const WM_FLYOUT: u32 = WM_APP + 3;
const WM_TRAYICON: u32 = WM_APP + 4;
const TRAY_ICON_ID: u32 = 1;
const DRAG_TIMER: usize = 2;
const NOTICE_TIMER: usize = 3;
const DEVICE_CHANGE_TIMER: usize = 4;
/// winuser DBT_* (not always exported by the windows crate feature set we use)
const DBT_DEVICEARRIVAL: usize = 0x8000;
const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;
const DBT_DEVNODES_CHANGED: usize = 0x0007;
const STATIC_CENTER: WINDOW_STYLE = WINDOW_STYLE(0x0001);

/// Cross-thread bridge for flyout eye toggles (receiver thread → UI via PostMessage).
static FLYOUT_TOGGLE_KEY: Mutex<Option<String>> = Mutex::new(None);
/// Cross-thread bridge for flyout inline rename (key, new name; empty name clears override).
static FLYOUT_RENAME: Mutex<Option<(String, String)>> = Mutex::new(None);
/// Cross-thread bridge for flyout drag-reorder (full preference order).
static FLYOUT_REORDER: Mutex<Option<Vec<String>>> = Mutex::new(None);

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
    /// Extra polls after a plug/unplug — HID interfaces often settle after the Windows sound.
    device_change_followups: u8,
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
    static NOTICE_TEXT: RefCell<String> = const { RefCell::new(String::new()) };
    static NOTICE_DPI: Cell<i32> = const { Cell::new(96) };
    /// Shell_NotifyIcon is present while the taskbar strip is hidden ("Show on the taskbar" off).
    static TRAY_VISIBLE: Cell<bool> = const { Cell::new(false) };
}

fn window_key(window: HWND) -> isize { window.0 as isize }

#[derive(Clone, Copy)]
struct View {
    taskbar: HWND,
    window: HWND,
    primary: bool,
    /// Last strip ink choice (dark glyphs on light taskbars). Forces a repaint when theme flips.
    dark_glyphs: bool,
}

impl View {
    unsafe fn create(taskbar: HWND, primary: bool) -> Option<Self> {
        unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let window = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_LAYERED, VIEW_CLASS, None, WS_CHILD,
                0, 0, 0, 0, Some(taskbar), None, Some(instance.into()), None).ok()?;
            Tooltips::attach(window);
            Some(Self { taskbar, window, primary, dark_glyphs: false })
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
        let mut visible: Vec<_> = self.readings.iter()
            .filter(|reading| self.preferences.strip_visible(&reading.key))
            .cloned()
            .collect();
        visible.sort_by_key(|reading| self.preferences.order.iter().position(|key| key == &reading.key).unwrap_or(usize::MAX));
        visible.truncate(strip::CAPACITY);
        self.preferences.apply_display_names(&mut visible);
        visible
    }

    /// All known devices for the flyout (including strip-hidden ones so the eye can re-show them).
    fn flyout_devices(&self) -> Vec<DeviceStatus> {
        let mut devices: Vec<_> = self.readings.clone();
        devices.sort_by_key(|reading| self.preferences.order.iter().position(|key| key == &reading.key).unwrap_or(usize::MAX));
        self.preferences.apply_display_names(&mut devices);
        devices
    }
    fn poll(&mut self) {
        if self.demo || self.pending.is_some() {
            self.poll_again = true;
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        // Urgent follow-ups override this in `receive` after each plug/unplug pass.
        self.next = Instant::now() + Duration::from_secs(60);
        std::thread::spawn(move || {
            let mut readings = crate::compatible::poll();
            if let Some(pc) = support::pc_battery() { readings.push(pc); }
            let _ = sender.send(readings);
        });
    }

    /// USB arrival/removal (Windows connect/disconnect sound): rescan presence and charging ASAP,
    /// then a few follow-up polls while HID interfaces finish enumerating.
    fn on_device_change(&mut self) {
        if self.demo { return }
        device::invalidate_hid_cache();
        self.presence_urgent = true;
        self.device_change_followups = 3;
        self.misses.clear();
        self.next = Instant::now();
        self.poll();
    }

    fn receive(&mut self) -> bool {
        match self.pending.as_ref().map(Receiver::try_recv) {
            Some(Ok(incoming)) => {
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
                } else if self.presence_urgent {
                    // Cable/dongle paths often appear a beat after the Windows in/out sound.
                    if self.device_change_followups > 0 {
                        self.device_change_followups -= 1;
                        device::invalidate_hid_cache();
                        self.next = Instant::now() + Duration::from_millis(750);
                    } else {
                        self.presence_urgent = false;
                        self.next = Instant::now() + Duration::from_secs(60);
                    }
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
                && self.preferences.strip_visible(&reading.key)
                && self.low_alerts.insert(reading.key.clone()) {
                let name = self.preferences.display_name(&reading.key, &reading.name);
                notices.push(format!("{} · {} · {}%", tr("Plug in soon"), name, reading.percent));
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
        let brand = crate::app_icon::load();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc), hInstance: instance.into(), lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            ..Default::default()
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
            presence_urgent: false, device_change_followups: 0, poll_again: false,
        }));
        if !demo {
            let choice = STATE.with(|state| {
                state.borrow().as_ref().map(|state| state.preferences.language.clone()).unwrap_or_else(|| "auto".into())
            });
            crate::i18n::set_language(&choice);
        }
        let Ok(window) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS, w!("Wireless Battery"), WS_POPUP, 0, 0, 0, 0,
            None, None, Some(instance.into()), None) else { return };
        crate::app_icon::apply_to_window(window);
        CONTROLLER.set(window);
        crate::app_icon::apply_to_window(window);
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
                    // Debounce the burst that accompanies the Windows connect/disconnect sound,
                    // then on_device_change runs follow-up polls for charging/dongle settle.
                    let _ = SetTimer(Some(window), DEVICE_CHANGE_TIMER, 200, None);
                }
                LRESULT(1)
            }
            WM_TIMER | WM_PLACEMENT => {
                let (readings, all, changed, job, warning) = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    let changed = state.receive();
                    if Instant::now() >= state.next { state.poll(); }
                    if Instant::now() >= state.next_update { state.check_updates(false); }
                    let warning = if changed { state.low_battery_notice() } else { String::new() };
                    (state.visible(), state.flyout_devices(), changed, state.finished_job(), warning)
                });
                sync_taskbars(&readings, changed);
                if changed {
                    refresh_flyout();
                    // Keep open Battery history chips/series in sync with strip charging.
                    chart::refresh_names(&all);
                }
                if !warning.is_empty() { notice(window, &warning); }
                if let Some(job) = job { complete_job(window, job); }
                LRESULT(0)
            }
            WM_RBUTTONUP | WM_OPEN_MENU => {
                // Same flyout as left-click (tray / strip / second-instance activate).
                if window == CONTROLLER.get() {
                    let mut point = POINT::default();
                    let _ = GetCursorPos(&mut point);
                    open_flyout_at(point);
                } else {
                    open_flyout(window);
                }
                LRESULT(0)
            }
            WM_TRAYICON => {
                let event = (lparam.0 as u32) & 0xffff;
                match event {
                    WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU => {
                        let mut point = POINT::default();
                        let _ = GetCursorPos(&mut point);
                        open_flyout_at(point);
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_FLYOUT => {
                handle_flyout_action(window, wparam.0, lparam.0);
                LRESULT(0)
            }
            WM_SETTINGCHANGE => {
                // Taskbar light/dark follows SystemUsesLightTheme; ImmersiveColorSet fires on flip.
                repaint_taskbars();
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
            let placement = STATE.with(|state| state.borrow().as_ref().unwrap().preferences.placement_for(&display));
            if !STATE.with(|state| state.borrow().as_ref().unwrap().preferences.widget) || !placement.shows() {
                return None;
            }
            let (mut bar_bounds, mut tray_bounds) = (RECT::default(), RECT::default());
            GetWindowRect(bar, &mut bar_bounds).ok()?;
            let height = bar_bounds.bottom - bar_bounds.top;
            let scale = dpi::effective_for_window(bar);
            let width: i32 = readings.iter().map(|reading| strip::cell_width(reading, scale)).sum();
            if !(24..110).contains(&height) { return None }
            let notify = CONTROLLER.get();
            let shown = IsWindowVisible(view.window).as_bool();
            if placement.is_left() {
                let start = tray_probe::left_content_end(bar, bar_bounds, notify, WM_PLACEMENT)?;
                let gap = strip::scaled(8, scale);
                let x = start + gap;
                // Stay on the left half so a left strip does not drift into the tray zone.
                if x + width >= bar_bounds.left + (2 * (bar_bounds.right - bar_bounds.left)) / 3 {
                    return None;
                }
                let room = tray_probe::room(
                    bar, bar_bounds, x, x + width, notify, WM_PLACEMENT, Duration::from_secs(2), shown,
                );
                (room != Some(false)).then_some((
                    POINT { x, y: bar_bounds.top },
                    x - bar_bounds.left,
                    SIZE { cx: width, cy: height },
                    scale,
                ))
            } else {
                let fallback = [w!("TrayNotifyWnd"), w!("ClockButton")].into_iter().find_map(|class| {
                    let child = FindWindowExW(Some(bar), None, class, None).ok()?;
                    GetWindowRect(child, &mut tray_bounds).ok()?;
                    (tray_bounds.left > bar_bounds.left && tray_bounds.left < bar_bounds.right).then_some(tray_bounds.left)
                });
                let edge = match tray_probe::tray_left(bar, bar_bounds, notify, WM_PLACEMENT) {
                    tray_probe::TrayEdge::Known(edge) => fallback.map_or(edge, |safe| edge.min(safe)),
                    _ => fallback?,
                };
                let gap = if view.primary { strip::scaled(4, scale) } else { -strip::scaled(5, scale) };
                let x = edge - width + gap;
                if x <= bar_bounds.left + (bar_bounds.right - bar_bounds.left) / 3 { return None }
                let room = tray_probe::room(
                    bar, bar_bounds, x, edge, notify, WM_PLACEMENT, Duration::from_secs(2), shown,
                );
                (room != Some(false)).then_some((
                    POINT { x, y: bar_bounds.top },
                    x - bar_bounds.left,
                    SIZE { cx: width, cy: height },
                    scale,
                ))
            }
        })();
        if let Some((position, left, size, dpi)) = anchor {
            let mut old = RECT::default();
            let same_bounds = GetWindowRect(view.window, &mut old).is_ok()
                && old.left == position.x && old.top == position.y
                && old.right == position.x + size.cx && old.bottom == position.y + size.cy;
            let strip_screen = RECT {
                left: position.x,
                top: position.y,
                right: position.x + size.cx,
                bottom: position.y + size.cy,
            };
            let dark_glyphs = strip::dark_glyphs_for_taskbar(view.taskbar, strip_screen);
            // `place` gets a Copy of View — write the ink choice back so theme flips repaint.
            let contrast_changed = VIEWS.with(|views| {
                let mut views = views.borrow_mut();
                if let Some(slot) = views.iter_mut().find(|slot| slot.window == view.window) {
                    let flipped = slot.dark_glyphs != dark_glyphs;
                    slot.dark_glyphs = dark_glyphs;
                    flipped
                } else {
                    true
                }
            });
            if changed || contrast_changed || !same_bounds || !IsWindowVisible(view.window).as_bool() {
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
                if strip::render(view.window, size, dpi, readings, drag_paint.as_ref(), dark_glyphs) {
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
    let dpi = dpi::effective_for_window(window);
    if x < 0 { return None }
    let mut right = 0;
    readings.iter().position(|reading| {
        right += strip::cell_width(reading, dpi);
        x < right
    })
}

fn cell_left(window: HWND, key: &str, readings: &[DeviceStatus]) -> i32 {
    let dpi = dpi::effective_for_window(window);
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
    let open_right = VIEWS.with(|views| {
        views.borrow().iter().find(|view| view.window == anchor_window).and_then(|view| {
            let display = monitor_name(view.taskbar)?;
            Some(STATE.with(|state| {
                state.borrow().as_ref().unwrap().preferences.placement_for(&display).is_left()
            }))
        }).unwrap_or(false)
    });
    // Left strip → menus grow right from the strip's left edge; right strip → grow left.
    let anchor = if open_right {
        POINT { x: rect.left, y: rect.top }
    } else {
        POINT { x: rect.right, y: rect.top }
    };
    open_flyout_at_with_side(anchor, Some(open_right));
}

fn flyout_settings_state() -> flyout::SettingsState {
    STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref().unwrap();
        let current = current_displays();
        let mut names = current.clone();
        if let Some(map) = &state.preferences.placements {
            names.extend(map.keys().cloned());
        }
        let monitors: Vec<_> = ordered_displays(names).into_iter().map(|(id, label)| {
            let placement = state.preferences.placement_for(&id);
            let connected = current.contains(&id);
            flyout::MonitorChoice { label, id, placement, connected }
        }).collect();
        // Fallback when not opening from a specific strip (tray icon / refresh).
        let cascade_open_right = monitors.iter()
            .find(|m| m.connected && m.placement.shows())
            .map(|m| m.placement.is_left())
            .unwrap_or_else(|| state.preferences.default_placement.is_left());
        flyout::SettingsState {
            widget: state.preferences.widget,
            startup: state.preferences.startup,
            light: state.preferences.light,
            language: state.preferences.language.clone(),
            monitors,
            cascade_open_right,
            update_ready: state.update.is_some() && state.job.is_none(),
            busy: state.job.is_some(),
        }
    })
}

fn refresh_flyout() {
    let (readings, hidden, low) = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref().unwrap();
        (state.flyout_devices(), state.preferences.hidden.clone(), state.preferences.low_battery)
    });
    flyout::refresh_if_open(&readings, &hidden, low, flyout_settings_state());
}

fn open_flyout_at(anchor: POINT) {
    open_flyout_at_with_side(anchor, None);
}

fn open_flyout_at_with_side(anchor: POINT, cascade_open_right: Option<bool>) {
    let (readings, hidden, low_battery) = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref().unwrap();
        (state.flyout_devices(), state.preferences.hidden.clone(), state.preferences.low_battery)
    });
    let mut settings = flyout_settings_state();
    if let Some(open_right) = cascade_open_right {
        settings.cascade_open_right = open_right;
    }
    let controller = CONTROLLER.get();
    let controller_raw = controller.0 as isize;
    let (send, receive) = mpsc::channel();
    flyout::toggle(controller, anchor, &readings, &hidden, low_battery, settings, send);
    std::thread::spawn(move || {
        while let Ok(action) = receive.recv() {
            let (code, extra) = match action {
                flyout::Action::Refresh => (1, 0),
                flyout::Action::SetupDevice => (2, 0),
                flyout::Action::CycleLowBattery => (3, 0),
                flyout::Action::ToggleStartup => (4, 0),
                flyout::Action::ToggleWidget => (5, 0),
                flyout::Action::SetMonitorPlacement { index, place } => {
                    let place_code = match place {
                        crate::preferences::DisplayPlacement::Left => 0,
                        crate::preferences::DisplayPlacement::Right => 1,
                        crate::preferences::DisplayPlacement::Off => 2,
                    };
                    (6, (index as isize) | ((place_code as isize) << 16))
                }
                flyout::Action::ToggleVisibility(key) => {
                    if let Ok(mut slot) = FLYOUT_TOGGLE_KEY.lock() {
                        *slot = Some(key);
                    }
                    (8, 0)
                }
                flyout::Action::RenameDevice { key, name } => {
                    if let Ok(mut slot) = FLYOUT_RENAME.lock() {
                        *slot = Some((key, name));
                    }
                    (9, 0)
                }
                flyout::Action::Reorder(order) => {
                    if let Ok(mut slot) = FLYOUT_REORDER.lock() {
                        *slot = Some(order);
                    }
                    (10, 0)
                }
                flyout::Action::CopyDeviceReport => (11, 0),
                flyout::Action::CheckUpdates => (12, 0),
                flyout::Action::Exit => (13, 0),
                flyout::Action::ToggleLight => (14, 0),
                flyout::Action::SetLanguage { index } => (15, index as isize),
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
                notice(window, &tr("Could not change Windows startup."));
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
        14 => {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                state.preferences.toggle_light();
                if !state.demo { state.preferences.save(); }
            });
            flyout::on_theme_changed();
            chart::repaint_if_open();
            refresh_flyout();
        }
        15 => {
            let index = extra as usize;
            let choice = crate::i18n::language_menu_choices().get(index).map(|(code, _)| code.clone());
            if let Some(choice) = choice {
                let readings = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    state.preferences.language = choice;
                    crate::i18n::set_language(&state.preferences.language);
                    if !state.demo { state.preferences.save(); }
                    state.visible()
                });
                unsafe {
                    sync_taskbars(&readings, true);
                    sync_tray_icon(CONTROLLER.get());
                }
                chart::repaint_if_open();
                refresh_flyout();
            }
        }
        6 => {
            let index = (extra & 0xffff) as usize;
            let place = match (extra >> 16) & 0xff {
                0 => crate::preferences::DisplayPlacement::Left,
                1 => crate::preferences::DisplayPlacement::Right,
                _ => crate::preferences::DisplayPlacement::Off,
            };
            let settings = flyout_settings_state();
            let id = settings.monitors.get(index).map(|m| m.id.clone());
            let known: Vec<String> = settings.monitors.iter().map(|m| m.id.clone()).collect();
            if let Some(display) = id {
                let readings = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    state.preferences.set_placement(&display, place, &known);
                    if !state.demo { state.preferences.save(); }
                    state.visible()
                });
                unsafe { sync_taskbars(&readings, true); }
                refresh_flyout();
            }
        }
        8 => {
            let key = FLYOUT_TOGGLE_KEY.lock().ok().and_then(|mut slot| slot.take());
            if let Some(key) = key {
                let readings = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    state.preferences.toggle_strip_visible(&key);
                    if !state.demo { state.preferences.save(); }
                    state.visible()
                });
                unsafe {
                    sync_taskbars(&readings, true);
                    sync_tray_icon(CONTROLLER.get());
                }
                refresh_flyout();
            }
        }
        9 => {
            let rename = FLYOUT_RENAME.lock().ok().and_then(|mut slot| slot.take());
            if let Some((key, name)) = rename {
                let (strip, all) = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    state.preferences.set_custom_name(&key, &name);
                    if !state.demo { state.preferences.save(); }
                    (state.visible(), state.flyout_devices())
                });
                unsafe {
                    sync_taskbars(&strip, true);
                    sync_tray_icon(CONTROLLER.get());
                }
                refresh_flyout();
                chart::refresh_names(&all);
            }
        }
        10 => {
            let order = FLYOUT_REORDER.lock().ok().and_then(|mut slot| slot.take());
            if let Some(mut order) = order {
                let readings = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut().unwrap();
                    // Keep preference keys for devices not currently listed in the flyout.
                    let extras: Vec<_> = state.preferences.order.iter()
                        .filter(|key| !order.iter().any(|k| k == *key))
                        .cloned()
                        .collect();
                    order.extend(extras);
                    state.preferences.order = order;
                    if !state.demo { state.preferences.save(); }
                    state.visible()
                });
                unsafe {
                    sync_taskbars(&readings, true);
                    sync_tray_icon(CONTROLLER.get());
                }
                refresh_flyout();
            }
        }
        11 => {
            // Listen-only capture can take ~10 s — show a wait toast immediately so users know to wait.
            show_notice(window, &tr("Device report is being copied, please wait a few seconds."), 0);
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut().unwrap();
                let readings = state.readings.clone();
                state.do_job(move || Job::Report(support::device_report(readings)));
            });
        }
        12 => {
            let can_install = STATE.with(|state| {
                let state = state.borrow();
                let state = state.as_ref().unwrap();
                state.update.is_some() && state.job.is_none()
            });
            if can_install {
                start_update();
            } else {
                STATE.with(|state| state.borrow_mut().as_mut().unwrap().check_updates(true));
            }
        }
        13 => unsafe { let _ = DestroyWindow(CONTROLLER.get()); },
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
    crate::app_icon::load()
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

fn close_notice(owner: HWND) {
    unsafe {
        let _ = KillTimer(Some(owner), NOTICE_TIMER);
        let old = NOTICE.replace(HWND(std::ptr::null_mut()));
        if !old.is_invalid() { let _ = DestroyWindow(old); }
        NOTICE_TEXT.with(|t| t.borrow_mut().clear());
    }
}

fn notice_colorref(rgb: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16))
}

/// Toast on the left when the strip is left on that monitor; otherwise on the right.
fn notice_on_left(monitor: HMONITOR) -> bool {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let name = if unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
        let device = wireless_battery::util::from_wide(&info.szDevice);
        (!device.is_empty()).then_some(device)
    } else {
        None
    };
    STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref().unwrap();
        if let Some(name) = name.as_ref() {
            let placement = state.preferences.placement_for(name);
            if placement.shows() {
                return placement.is_left();
            }
        }
        let current = current_displays();
        if let Some(id) = current.iter().find(|id| state.preferences.placement_for(id).shows()) {
            return state.preferences.placement_for(id).is_left();
        }
        state.preferences.default_placement.is_left()
    })
}

fn notice(owner: HWND, text: &str) {
    show_notice(owner, text, 6000);
}

/// `timeout_ms == 0` keeps the toast until replaced or dismissed (used while a long job runs).
fn show_notice(owner: HWND, text: &str, timeout_ms: u32) {
    close_notice(owner);
    unsafe {
        // Bottom corner of the cursor monitor, same side as the taskbar strip on that display.
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor).is_err() {
            cursor = POINT { x: 0, y: 0 };
        }
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut area = RECT::default();
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            area = info.rcWork;
        } else if SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&mut area as *mut RECT).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_err() {
            return;
        }
        let dpi = dpi::effective_at_point(cursor);
        NOTICE_DPI.set(dpi);
        NOTICE_TEXT.with(|t| *t.borrow_mut() = text.to_owned());
        let lines = text.lines().count().max(1).min(8) as i32;
        // Icon + text + mandatory gap before X + close glyph + pads.
        let s = |v: i32| strip::scaled(v, dpi);
        let text_w = {
            let hdc = GetDC(None);
            let font = ui_fonts::ui_regular(-s(13));
            let _ = SelectObject(hdc, font.into());
            let line = text.lines().next().unwrap_or(text);
            let wide_line = wide(line);
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &wide_line, &mut size);
            let _ = DeleteObject(font.into());
            let _ = ReleaseDC(None, hdc);
            size.cx
        };
        let needed = s(14) + s(16) + s(10) + text_w + s(16) + s(16) + s(14);
        let width = needed.max(s(280)).min(area.right - area.left - 24);
        let height = strip::scaled(44 + (lines - 1) * 18, dpi);
        let instance = GetModuleHandleW(None).ok();
        let bg = CreateSolidBrush(COLORREF(crate::theme::get().bg));
        let brand = crate::app_icon::load();
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(notice_proc),
            hInstance: instance.map(|h| h.into()).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: brand,
            hIconSm: brand,
            hbrBackground: bg,
            lpszClassName: NOTICE_CLASS,
            ..Default::default()
        };
        let _ = RegisterClassExW(&class);
        let on_left = notice_on_left(monitor);
        let x = if on_left { area.left + 12 } else { area.right - width - 12 };
        let y = area.bottom - height - 12;
        let Ok(window) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            NOTICE_CLASS,
            None,
            WS_POPUP,
            x, y, width, height,
            Some(owner), None, instance.map(|h| h.into()), None,
        ) else { return };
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
        let _ = SetWindowRgn(window, None, true);
        NOTICE.set(window);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = InvalidateRect(Some(window), None, false);
        if timeout_ms > 0 {
            SetTimer(Some(owner), NOTICE_TIMER, timeout_ms, None);
        }
    }
}

unsafe extern "system" fn notice_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(window, &mut ps);
                paint_notice(window);
                let _ = EndPaint(window, &ps);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                close_notice(CONTROLLER.get());
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

fn paint_notice(window: HWND) {
    let text = NOTICE_TEXT.with(|t| t.borrow().clone());
    if text.is_empty() { return }
    let dpi = NOTICE_DPI.get();
    let s = |v: i32| strip::scaled(v, dpi);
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
        let palette = crate::theme::get();
        let bg = CreateSolidBrush(COLORREF(palette.bg));
        let _ = FillRect(memory, &client, bg);
        let _ = DeleteObject(bg.into());

        let body = ui_fonts::ui_regular(-s(13));
        SetBkMode(memory, TRANSPARENT);

        // Coral headset SVG — matches low-battery toast mockup.
        wireless_battery::icons::draw(
            memory,
            wireless_battery::icons::Icon::Headset,
            s(14),
            (client.bottom - s(16)) / 2,
            s(16),
            notice_colorref(NOTICE_CORAL),
        );

        // Close sits at the right; text must stop with a mandatory gap before it.
        let close_size = s(16);
        let close_x = client.right - s(14) - close_size;
        let text_left = s(40);
        let text_right = close_x - s(16); // minimum forced gap between text and X
        let _ = SelectObject(memory, body.into());
        SetTextColor(memory, COLORREF(palette.text));
        let line = text.lines().next().unwrap_or(text.as_str());
        let mut wide_line = wide(line);
        let mut text_rc = RECT {
            left: text_left,
            top: 0,
            right: text_right.max(text_left + s(8)),
            bottom: client.bottom,
        };
        let _ = DrawTextW(
            memory,
            &mut wide_line,
            &mut text_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        wireless_battery::icons::draw(
            memory,
            wireless_battery::icons::Icon::Close,
            close_x,
            (client.bottom - close_size) / 2,
            close_size,
            COLORREF(palette.icon_muted),
        );

        let _ = BitBlt(hdc, 0, 0, client.right, client.bottom, Some(memory), 0, 0, SRCCOPY);
        let _ = SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteObject(body.into());
        let _ = DeleteDC(memory);
        let _ = ReleaseDC(Some(window), hdc);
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
                    if flyout::show_confirm_dialog(&message) {
                        start_update();
                    }
                } else {
                    notice(window, &tr("No newer release is available."));
                }
            } else if let Some(version) = new_version {
                notice(window, &format!("{} {version}", tr("Update available")));
            }
        }
        Job::Update(Err(error), true) | Job::Install(Err(error)) => notice(window, &error),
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
