#![windows_subsystem = "windows"]

mod taskbar;
mod strip;
mod remembered;
mod preferences;
mod support;
mod updater;
mod compatible;
mod history;
mod estimate;
mod flyout;
mod chart;
mod setup;

use wireless_battery::i18n;

fn main() {
    let mode = std::env::args().nth(1);
    if matches!(mode.as_deref(), Some("--languages" | "--scan")) {
        unsafe {
            let _ = windows::Win32::System::Console::AttachConsole(u32::MAX);
        }
    }
    if mode.as_deref() == Some("--languages") {
        for (code, source) in i18n::BUILT_IN {
            println!("{code}\t{}", i18n::parse(source).name);
        }
        return;
    }
    i18n::set_language("auto");
    wireless_battery::device::set_setup_poll(setup::poll);
    if mode.as_deref() == Some("--scan") {
        for reading in compatible::poll() {
            println!("{}\t{}\t{}", reading.name, reading.status_text(), reading.via);
        }
    } else {
        taskbar::run(mode.as_deref() == Some("--demo"), mode.as_deref() == Some("--exit"), mode.as_deref() == Some("--updated"));
    }
}
