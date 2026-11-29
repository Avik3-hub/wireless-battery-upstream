use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use wireless_battery::device::{self, DeviceKind, DeviceStatus};

// Exact IDs from the released C# readers. Any connection path below that did
// not produce a fresh native reading gets the released reader as a fallback.
const LEGACY_IDS: &[(u16, u16)] = &[
    (0x1532, 0x0577), (0x03F0, 0x098D), (0x03F0, 0x08BE), (0x03F0, 0x05B7), (0x03F0, 0x06B7),
    (0x05AC, 0x024F), (0x0B05, 0x1A92), (0x0B05, 0x1ACE), (0x1038, 0x1630), (0x1038, 0x1632), (0x1038, 0x1633),
    (0x3554, 0xF58A), (0x3554, 0xF58C), (0x373B, 0x1272), (0x373B, 0x1273), (0x373B, 0x10C9),
    (0x2DC8, 0x310A), (0x2DC8, 0x310B), (0x2DC8, 0x301A), (0x2DC8, 0x301B),
    (0x046D, 0x0ABA), (0x046D, 0x0AD8), (0x046D, 0xC52B), (0x046D, 0xC52E), (0x046D, 0xC52F),
    (0x046D, 0xC531), (0x046D, 0xC532), (0x046D, 0xC537), (0x046D, 0xC539), (0x046D, 0xC53A),
    (0x046D, 0xC53D), (0x046D, 0xC53F), (0x046D, 0xC541), (0x046D, 0xC545), (0x046D, 0xC547),
    (0x046D, 0xC548), (0x046D, 0xC54D),
    (0x372E, 0x1014), (0x372E, 0x1015), (0x054C, 0x05C4), (0x054C, 0x09CC), (0x054C, 0x0BA0),
    (0x054C, 0x0CE6), (0x054C, 0x0DF2),
];

pub fn poll() -> Vec<DeviceStatus> {
    let mut readings = device::poll_all_devices();
    let legacy_needed = LEGACY_IDS.iter().copied().any(|id| device::hid_present(id)
        && !readings.iter().any(|reading| reading.hw == Some(id) && reading.connected && reading.percent >= 0))
        || g_hub_running();
    if legacy_needed && let Some(legacy) = run_legacy() {
        merge(&mut readings, legacy);
    }
    readings
}

fn g_hub_running() -> bool {
    TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], 9010)), Duration::from_millis(40)).is_ok()
}

fn run_legacy() -> Option<Vec<DeviceStatus>> {
    let executable = std::env::current_exe().ok()?.with_file_name("WirelessBattery-Compat.exe");
    if !executable.is_file() { return None }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos();
    let path = std::env::temp_dir().join(format!("wireless-battery-compat-{}-{stamp}.json", std::process::id()));
    let mut helper = std::process::Command::new(executable).arg("--compat-scan").arg(&path).creation_flags(0x08000000).spawn().ok()?;
    let end = Instant::now() + Duration::from_secs(18);
    let result = loop {
        match helper.try_wait() {
            Ok(Some(status)) if status.success() => break read(&path),
            Ok(Some(_)) => break None,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            _ => { let _ = helper.kill(); let _ = helper.wait(); break None; }
        }
    };
    let _ = std::fs::remove_file(&path);
    result
}

fn read(path: &std::path::Path) -> Option<Vec<DeviceStatus>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(512 * 1024).read_to_end(&mut bytes).ok()?;
    let values: Vec<Value> = serde_json::from_slice(&bytes).ok()?;
    Some(values.into_iter().filter_map(|row| {
        if row["Stale"].as_bool() == Some(true) || row["Connection"].as_i64() == Some(2) { return None }
        let percent = row["Percent"].as_i64()?;
        if !(0..=100).contains(&percent) { return None }
        let key = row["Key"].as_str()?;
        if key == "system" || key.starts_with("system:") { return None }
        let source = row["Status"].as_str().unwrap_or_default();
        let via = ["G HUB", "SteelSeries GG", "Razer USB HID", "HyperX USB HID", "USB HID", "HID++", "Windows Bluetooth", "Windows XInput", "Windows Gaming Input"]
            .into_iter().find(|name| source.contains(name)).unwrap_or("Windows");
        Some(DeviceStatus {
            key: if key == "mouse" && row["Name"].as_str() == Some("VXE R1 / NordicMouse") { "compx:r1pro".into() }
                 else { format!("legacy:{key}") },
            name: row["Name"].as_str()?.into(), via: via.into(), percent: percent as i32,
            level_text: row["LevelText"].as_str().unwrap_or_default().into(),
            charging: row["Charging"].as_bool() == Some(true),
            kind: match row["Kind"].as_str() {
                Some("Mouse") => DeviceKind::Mouse, Some("Kulaklık") => DeviceKind::Headset,
                Some("Klavye") => DeviceKind::Keyboard, Some("Gamepad") => DeviceKind::Gamepad,
                Some("Mikrofon") => DeviceKind::Microphone, _ => DeviceKind::Other,
            },
            ..Default::default()
        })
    }).collect())
}

fn normalize(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    let name = name.strip_prefix("logitech ").unwrap_or(&name);
    let name = name.strip_suffix(" wireless gaming mouse").unwrap_or(name);
    let name = name.strip_suffix(" gaming headset").unwrap_or(name);
    match name {
        "vxe r1 / nordicmouse" | "vxe dragonfly r1" => "vxe r1".into(),
        "x2 superstrike" | "pro x 2 superstrike" | "pro x2 superstriike" => "pro x2 superstrike".into(),
        "ultimate 2 wireless" | "8bitdo ultimate 2 wireless for pc" => "8bitdo ultimate 2 wireless".into(),
        "g735 lightspeed" => "g735".into(),
        _ => name.to_owned(),
    }
}

pub fn same_across_engines(first: &DeviceStatus, second: &DeviceStatus) -> bool {
    first.key.starts_with("legacy:") != second.key.starts_with("legacy:")
        && first.kind == second.kind && normalize(&first.name) == normalize(&second.name)
}

fn merge(native: &mut Vec<DeviceStatus>, legacy: Vec<DeviceStatus>) {
    for reading in legacy {
        let name = normalize(&reading.name);
        let mut matches = native.iter_mut().filter(|item| item.key == reading.key
            || (item.kind == reading.kind && normalize(&item.name) == name));
        match (matches.next(), matches.next()) {
            (Some(existing), None) => {
                if !existing.connected || existing.asleep || existing.percent < 0 || reading.via == "G HUB" {
                    let hw = existing.hw;
                    let key = existing.key.clone();
                    *existing = DeviceStatus { key, hw, ..reading };
                }
            }
            (None, _) => native.push(reading),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merges_vxe_aliases_and_keeps_the_live_rust_charging_state() {
        let mut native = vec![DeviceStatus{key:"compx:r1pro".into(),name:"VXE Dragonfly R1".into(),kind:DeviceKind::Mouse,percent:83,charging:true,..Default::default()}];
        let legacy = vec![DeviceStatus{key:"compx:r1pro".into(),name:"VXE R1 / NordicMouse".into(),kind:DeviceKind::Mouse,percent:83,..Default::default()}];
        merge(&mut native, legacy);
        assert_eq!(native.len(),1);
        assert!(native[0].charging);
    }
}
