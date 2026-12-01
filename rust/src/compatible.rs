use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use wireless_battery::device::{self, DeviceKind, DeviceStatus};

// Exact IDs from the released C# readers. Any connection path below that did
// not produce a fresh native reading gets the released reader as a fallback.
const LEGACY_IDS: &[(u16, u16)] = &[
    (0x1532, 0x0577), (0x1532, 0x0576), (0x03F0, 0x098D), (0x03F0, 0x08BE), (0x03F0, 0x05B7), (0x03F0, 0x06B7),
    (0x05AC, 0x024F), (0x0B05, 0x1A92), (0x0B05, 0x1ACE), (0x1038, 0x1630), (0x1038, 0x1632), (0x1038, 0x1633),
    (0x3554, 0xF58A), (0x3554, 0xF58C), (0x373B, 0x1272), (0x373B, 0x1273), (0x373B, 0x10C9), (0x373B, 0x1107),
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
    collapse_duplicates(&mut readings);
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

fn legacy_key(key: &str, name: &str) -> String {
    if key == "mouse" && name == "VXE R1 / NordicMouse" {
        return "compx:r1pro".into();
    }
    if key == "mouse" && atk_x1_se_alias(&normalize(name)) {
        return "compx:atk10c9".into();
    }
    if key == "mouse" && atk_f1_pro_alias(&normalize(name)) {
        return "compx:373b:101b".into();
    }
    format!("legacy:{key}")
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
        let name = row["Name"].as_str()?;
        let source = row["Status"].as_str().unwrap_or_default();
        let via = ["G HUB", "SteelSeries GG", "Razer USB HID", "HyperX USB HID", "USB HID", "HID++", "Windows Bluetooth", "Windows XInput", "Windows Gaming Input"]
            .into_iter().find(|label| source.contains(label)).unwrap_or("Windows");
        Some(DeviceStatus {
            key: legacy_key(key, name),
            name: name.into(), via: via.into(), percent: percent as i32,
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

fn atk_x1_se_alias(normalized: &str) -> bool {
    matches!(
        normalized,
        "atk mouse" | "atk x1 se" | "atk x1 se nearlink" | "nearlink mouse" | "atk wireless mouse"
    ) || normalized.starts_with("atk x1 se")
}

/// Issue #21: native "ATK 8K mouse", legacy "ATK Mouse 8K" (dongle product stripped), and the
/// cable identity "ATK F1 PRO" are one physical mouse behind 373B:101B / 1014.
fn atk_f1_pro_alias(normalized: &str) -> bool {
    matches!(normalized, "atk 8k mouse" | "atk mouse 8k" | "atk f1 pro" | "atk mouse 8k dongle")
}

/// Port of legacy `Batteries.LogitechModelName`: strip vendor/suffix noise, keep SUPERSTRIKE and
/// SUPERLIGHT as distinct models (never map one SKU onto the other).
fn logitech_model_name(name: &str) -> String {
    let mut words: Vec<String> = name
        .split_whitespace()
        .map(|w| w.to_ascii_uppercase())
        .collect();
    if words.first().is_some_and(|w| w == "LOGITECH") {
        words.remove(0);
    }
    if let Some(last) = words.last() {
        if matches!(last.as_str(), "MOUSE" | "KEYBOARD" | "HEADSET") {
            words.pop();
            while words
                .last()
                .is_some_and(|w| matches!(w.as_str(), "GAMING" | "WIRELESS" | "MECHANICAL"))
            {
                words.pop();
            }
        }
    }
    for w in &mut words {
        if w == "LS" {
            *w = "LIGHTSPEED".into();
        }
    }
    let model = words.join(" ");
    match model.as_str() {
        "X2 SUPERSTRIKE" | "PRO X 2 SUPERSTRIKE" | "PRO X2 SUPERSTRIIKE" => "PRO X2 SUPERSTRIKE".into(),
        "PRO X SUPERLIGHT 2 DEX" | "G PRO X SUPERLIGHT 2" | "G PRO X SUPERLIGHT 2 DEX" => {
            "PRO X SUPERLIGHT 2".into()
        }
        other => other.to_owned(),
    }
}

fn unit_id<'a>(key: &'a str) -> Option<&'a str> {
    key.strip_prefix("logi:unit:")
}

fn logitech_foreign_path(d: &DeviceStatus) -> bool {
    let key = d.key.to_ascii_lowercase();
    let via = d.via.to_ascii_lowercase();
    via.contains("g hub")
        || key.contains("ghub")
        || key.starts_with("bt:")
        || via.contains("bluetooth")
        || key.starts_with("legacy:")
        || via.contains("hid++")
        || key.starts_with("windows:")
}

fn is_superstrike_model(model: &str) -> bool {
    model.contains("SUPERSTRIKE")
}

fn is_superlight2_model(model: &str) -> bool {
    model.contains("SUPERLIGHT 2")
}

/// G HUB sometimes shortens Superlight 2 to "PRO X 2" (no SUPERSTRIKE). Never treat that short
/// name as a Superstrike, and never equate Superstrike with Superlight.
fn same_logitech_mouse_model(first_name: &str, second_name: &str) -> bool {
    let a = logitech_model_name(first_name);
    let b = logitech_model_name(second_name);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if (is_superstrike_model(&a) && is_superlight2_model(&b)) || (is_superlight2_model(&a) && is_superstrike_model(&b)) {
        return false;
    }
    if a == b {
        return true;
    }
    let short = |m: &str| m == "PRO X 2" || m == "PRO X2";
    (short(&a) && is_superlight2_model(&b)) || (short(&b) && is_superlight2_model(&a))
}

/// Same physical Logitech instance across G HUB / HID++ / BT — by unit id or same model on a
/// foreign+native dual path. Distinct unit ids stay distinct.
fn same_logitech_instance(first: &DeviceStatus, second: &DeviceStatus) -> bool {
    if first.kind != DeviceKind::Mouse || second.kind != DeviceKind::Mouse {
        return false;
    }
    match (unit_id(&first.key), unit_id(&second.key)) {
        (Some(u), Some(v)) => return u == v,
        (Some(_), None) | (None, Some(_)) => {
            if !same_logitech_mouse_model(&first.name, &second.name) {
                return false;
            }
            // Ghost row for the same unit: foreign engine + native unit-keyed reading.
            return logitech_foreign_path(first) != logitech_foreign_path(second)
                || logitech_foreign_path(first) && logitech_foreign_path(second);
        }
        (None, None) => {
            if !same_logitech_mouse_model(&first.name, &second.name) {
                return false;
            }
            // Dual-path leftovers without a unit id yet (G HUB vs compat vs BT).
            logitech_foreign_path(first) || logitech_foreign_path(second)
        }
    }
}

fn normalize(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    let name = name.strip_prefix("logitech ").unwrap_or(&name);
    let name = name.strip_prefix("steelseries ").unwrap_or(name);
    let name = name.strip_suffix(" wireless gaming mouse").unwrap_or(name);
    let name = name.strip_suffix(" wireless mouse").unwrap_or(name);
    let name = name.strip_suffix(" gaming mouse").unwrap_or(name);
    let name = name.strip_suffix(" gaming headset").unwrap_or(name);
    let name = name.strip_suffix(" nearlink").unwrap_or(name);
    let name = name.strip_suffix(" dongle").unwrap_or(name).trim();
    if atk_x1_se_alias(name) || name == "atk mouse" {
        return "atk x1 se".into();
    }
    if atk_f1_pro_alias(name) {
        return "atk f1 pro".into();
    }
    match name {
        "vxe r1 / nordicmouse" | "vxe dragonfly r1" => "vxe r1".into(),
        "x2 superstrike" | "pro x 2 superstrike" | "pro x2 superstriike" | "pro x2 superstrike" => {
            "pro x2 superstrike".into()
        }
        "pro x superlight 2" | "pro x superlight 2 dex" | "g pro x superlight 2" | "g pro x superlight 2 dex" => {
            "pro x superlight 2".into()
        }
        "ultimate 2 wireless" | "8bitdo ultimate 2 wireless for pc" => "8bitdo ultimate 2 wireless".into(),
        "g735 lightspeed" => "g735".into(),
        "arctis nova 4" | "arctis nova 4x" => "arctis nova 4".into(),
        // Receiver names the headset "Logitech G PRO X 2 LIGHTSPEED"; G HUB shortens it.
        "g pro x 2 lightspeed" | "pro x 2 lightspeed" => "g pro x 2 lightspeed".into(),
        _ => name.to_owned(),
    }
}

/// Same physical peripheral across engines / path names (cable vs receiver, legacy vs native).
pub fn same_physical_device(first: &DeviceStatus, second: &DeviceStatus) -> bool {
    if first.key == second.key {
        return true;
    }
    if first.kind != second.kind {
        return false;
    }
    if normalize(&first.name) == normalize(&second.name) {
        return true;
    }
    same_logitech_instance(first, second)
}

/// True when two readings are the same physical device (any keys / engines).
#[allow(dead_code)]
pub fn same_across_engines(first: &DeviceStatus, second: &DeviceStatus) -> bool {
    same_physical_device(first, second)
}

/// Stable tray key for known dual-path aliases (ATK Nearlink cable vs receiver, Nova 4 USB-C).
pub fn canonical_device_key(key: &str, name: &str) -> String {
    let n = normalize(name);
    if atk_x1_se_alias(&n) || n == "atk x1 se" {
        return "compx:atk10c9".into();
    }
    if atk_f1_pro_alias(&n) || n == "atk f1 pro" {
        return "compx:373b:101b".into();
    }
    if n == "arctis nova 4" {
        return "steelseries:12F2".into();
    }
    if key.starts_with("logi:") {
        return key.to_owned();
    }
    canonical_pref_key(key)
}

fn prefer(existing: &DeviceStatus, incoming: &DeviceStatus) -> bool {
    let score = |d: &DeviceStatus| {
        (if d.connected && !d.asleep { 4 } else { 0 })
            + (if d.charging { 2 } else { 0 })
            + (if d.key.starts_with("logi:unit:") { 2 } else { 0 })
            + (if d.via == "USB cable" || d.via == "USB HID" || d.via == "Logitech receiver" { 1 } else { 0 })
    };
    score(incoming) > score(existing)
}

/// Collapse alias identities (ATK mouse vs ATK X1 SE Nearlink, Nova 4 cable vs dongle, …).
pub fn collapse_duplicates(readings: &mut Vec<DeviceStatus>) {
    for reading in readings.iter_mut() {
        reading.key = canonical_device_key(&reading.key, &reading.name);
        let n = normalize(&reading.name);
        if atk_x1_se_alias(&n) {
            reading.name = "ATK X1 SE".into();
        } else if n == "atk f1 pro" && reading.name.to_ascii_lowercase().contains("f1") {
            // Cable path already named the model; keep it. Other 101B mice stay "ATK 8K mouse".
            reading.name = "ATK F1 PRO".into();
        }
    }
    let mut i = 0;
    while i < readings.len() {
        if let Some(j) = (0..i).find(|&j| same_physical_device(&readings[j], &readings[i])) {
            if prefer(&readings[j], &readings[i]) {
                let hw = readings[j].hw.or(readings[i].hw);
                let key = if readings[i].key.starts_with("logi:unit:") {
                    readings[i].key.clone()
                } else {
                    readings[j].key.clone()
                };
                // Keep incoming display name — never rewrite SUPERSTRIKE ↔ Superlight SKUs.
                let name = readings[i].name.clone();
                readings[j] = DeviceStatus { key, name, hw, ..readings[i].clone() };
            } else {
                if readings[j].hw.is_none() {
                    readings[j].hw = readings[i].hw;
                }
                if readings[i].key.starts_with("logi:unit:") && !readings[j].key.starts_with("logi:unit:") {
                    readings[j].key = readings[i].key.clone();
                }
            }
            readings.remove(i);
        } else {
            i += 1;
        }
    }
}

fn merge(native: &mut Vec<DeviceStatus>, legacy: Vec<DeviceStatus>) {
    for reading in legacy {
        let mut matches = native.iter_mut().filter(|item| same_physical_device(item, &reading));
        match (matches.next(), matches.next()) {
            (Some(existing), None) => {
                if !existing.connected || existing.asleep || existing.percent < 0 || reading.via == "G HUB" {
                    let hw = existing.hw.or(reading.hw);
                    let key = existing.key.clone();
                    // Keep native model name when G HUB only supplies a short alias.
                    let name = if same_logitech_mouse_model(&existing.name, &reading.name)
                        && is_superlight2_model(&logitech_model_name(&existing.name))
                    {
                        existing.name.clone()
                    } else if reading.via == "G HUB" {
                        reading.name.clone()
                    } else {
                        existing.name.clone()
                    };
                    *existing = DeviceStatus { key, hw, name, ..reading };
                } else if existing.hw.is_none() {
                    existing.hw = reading.hw;
                }
            }
            (None, _) => native.push(reading),
            _ => {}
        }
    }
}

/// Remap preference keys that used to identify one half of a dual-path device.
pub fn canonical_pref_key(key: &str) -> String {
    match key {
        "steelseries:12F0" | "steelseries:12f0" => "steelseries:12F2".into(),
        other => other.to_owned(),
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

    #[test]
    fn atk_mouse_and_nearlink_cable_collapse_to_one() {
        let mut readings = vec![
            DeviceStatus {
                key: "compx:atk10c9".into(),
                name: "ATK mouse".into(),
                kind: DeviceKind::Mouse,
                percent: 70,
                via: "2.4 GHz receiver".into(),
                connected: false,
                ..Default::default()
            },
            DeviceStatus {
                key: "legacy:mouse".into(),
                name: "ATK X1 SE Nearlink".into(),
                kind: DeviceKind::Mouse,
                percent: 90,
                charging: true,
                via: "USB HID".into(),
                connected: true,
                ..Default::default()
            },
        ];
        assert!(same_physical_device(&readings[0], &readings[1]));
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 1);
        assert!(readings[0].charging && readings[0].connected);
        assert_eq!(readings[0].percent, 90);
        assert_eq!(normalize("ATK X1 SE Nearlink"), "atk x1 se");
        assert_eq!(legacy_key("mouse", "ATK X1 SE Nearlink"), "compx:atk10c9");
    }

    #[test]
    fn nova_4_name_aliases_match() {
        let a = DeviceStatus { key: "steelseries:12F2".into(), name: "SteelSeries Arctis Nova 4".into(), kind: DeviceKind::Headset, ..Default::default() };
        let b = DeviceStatus { key: "steelseries:12F0".into(), name: "SteelSeries Arctis Nova 4".into(), kind: DeviceKind::Headset, via: "USB cable".into(), charging: true, connected: true, ..Default::default() };
        assert!(same_physical_device(&a, &b));
        assert_eq!(canonical_pref_key("steelseries:12F0"), "steelseries:12F2");
    }

    #[test]
    fn unrelated_mice_are_not_collapsed() {
        let mut readings = vec![
            DeviceStatus { key: "compx:atk10c9".into(), name: "ATK X1 SE".into(), kind: DeviceKind::Mouse, percent: 80, ..Default::default() },
            DeviceStatus { key: "compx:r1pro".into(), name: "VXE Dragonfly R1".into(), kind: DeviceKind::Mouse, percent: 50, ..Default::default() },
        ];
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 2);
    }

    #[test]
    fn atk_f1_pro_dongle_and_legacy_usb_hid_collapse_to_one() {
        // Issue #21: native CompX reader + C# compat "ATK Mouse 8K" / USB HID on the same 101B dongle.
        let mut readings = vec![
            DeviceStatus {
                key: "compx:373b:101b".into(),
                name: "ATK 8K mouse".into(),
                kind: DeviceKind::Mouse,
                percent: 100,
                via: "2.4 GHz receiver".into(),
                ..Default::default()
            },
            DeviceStatus {
                key: "legacy:mouse".into(),
                name: "ATK Mouse 8K".into(),
                kind: DeviceKind::Mouse,
                percent: 100,
                via: "USB HID".into(),
                ..Default::default()
            },
        ];
        assert!(same_physical_device(&readings[0], &readings[1]));
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 1);
        assert_eq!(readings[0].key, "compx:373b:101b");
        assert_eq!(legacy_key("mouse", "ATK Mouse 8K"), "compx:373b:101b");
        assert_eq!(normalize("ATK F1 PRO"), "atk f1 pro");
        assert_eq!(normalize("ATK 8K mouse"), "atk f1 pro");
    }

    #[test]
    fn itsadmiral_superlight2_ghub_and_bt_collapse_without_touching_superstrike_sku() {
        // Physical Superlight 2: G HUB short "PRO X 2" + BT product string share one instance.
        let mut readings = vec![
            DeviceStatus {
                key: "logi:unit:AABBCCDD".into(),
                name: "Logitech PRO X SUPERLIGHT 2".into(),
                kind: DeviceKind::Mouse,
                percent: 87,
                via: "Logitech receiver".into(),
                hw: Some((0x046D, 0xC54D)),
                connected: true,
                ..Default::default()
            },
            DeviceStatus {
                key: "legacy:ghub:path".into(),
                name: "Logitech PRO X 2".into(),
                kind: DeviceKind::Mouse,
                percent: 87,
                via: "G HUB".into(),
                connected: true,
                ..Default::default()
            },
            DeviceStatus {
                key: "bt:container".into(),
                name: "PRO X SUPERLIGHT 2 Wireless Mouse".into(),
                kind: DeviceKind::Mouse,
                percent: 87,
                via: "Windows Bluetooth".into(),
                connected: true,
                ..Default::default()
            },
        ];
        assert!(same_physical_device(&readings[0], &readings[1]));
        assert!(same_physical_device(&readings[0], &readings[2]));
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 1);
        assert_eq!(readings[0].key, "logi:unit:AABBCCDD");
        assert!(readings[0].name.to_ascii_lowercase().contains("superlight"));
        assert!(!readings[0].name.to_ascii_lowercase().contains("superstrike"));
        assert_eq!(logitech_model_name("PRO X 2 SUPERSTRIKE Wireless Gaming Mouse"), "PRO X2 SUPERSTRIKE");
        assert_eq!(logitech_model_name("PRO X SUPERLIGHT 2 Wireless Mouse"), "PRO X SUPERLIGHT 2");
        assert!(!same_logitech_mouse_model(
            "Logitech PRO X2 SUPERSTRIKE",
            "PRO X SUPERLIGHT 2 Wireless Mouse"
        ));
    }

    #[test]
    fn lone_superstrike_keeps_superstrike_name() {
        let mut readings = vec![DeviceStatus {
            key: "logi:unit:SS001".into(),
            name: "Logitech PRO X2 SUPERSTRIKE".into(),
            kind: DeviceKind::Mouse,
            percent: 53,
            via: "Logitech receiver".into(),
            hw: Some((0x046D, 0xC54D)),
            connected: true,
            ..Default::default()
        }];
        let ghub = DeviceStatus {
            key: "legacy:ghub:superstrike".into(),
            name: "PRO X 2 SUPERSTRIKE Wireless Gaming Mouse".into(),
            kind: DeviceKind::Mouse,
            percent: 53,
            via: "G HUB".into(),
            connected: true,
            ..Default::default()
        };
        assert!(same_physical_device(&readings[0], &ghub));
        readings.push(ghub);
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 1);
        assert!(readings[0].name.to_ascii_uppercase().contains("SUPERSTRIKE"));
        assert!(!readings[0].name.to_ascii_lowercase().contains("superlight"));
    }

    #[test]
    fn superstrike_and_superlight_with_distinct_unit_ids_stay_separate() {
        let mut readings = vec![
            DeviceStatus {
                key: "logi:unit:AAAA1111".into(),
                name: "Logitech PRO X2 SUPERSTRIKE".into(),
                kind: DeviceKind::Mouse,
                percent: 87,
                via: "Logitech receiver".into(),
                hw: Some((0x046D, 0xC54D)),
                ..Default::default()
            },
            DeviceStatus {
                key: "logi:unit:BBBB2222".into(),
                name: "PRO X SUPERLIGHT 2 Wireless Mouse".into(),
                kind: DeviceKind::Mouse,
                percent: 87,
                via: "Logitech receiver".into(),
                hw: Some((0x046D, 0xC54D)),
                ..Default::default()
            },
        ];
        assert!(!same_physical_device(&readings[0], &readings[1]));
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 2);
    }

    #[test]
    fn prox2_headset_is_not_collapsed_into_mouse() {
        let mut readings = vec![
            DeviceStatus {
                key: "logi:unit:MOUSE01".into(),
                name: "Logitech PRO X2 SUPERSTRIKE".into(),
                kind: DeviceKind::Mouse,
                percent: 87,
                via: "Logitech receiver".into(),
                ..Default::default()
            },
            DeviceStatus {
                key: "centurion:0af7".into(),
                name: "Logitech G PRO X 2 LIGHTSPEED".into(),
                kind: DeviceKind::Headset,
                percent: 87,
                via: "USB HID".into(),
                ..Default::default()
            },
        ];
        assert!(!same_physical_device(&readings[0], &readings[1]));
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 2);
    }

    #[test]
    fn prox2_lightspeed_headset_ghub_and_receiver_collapse() {
        let mut readings = vec![
            DeviceStatus {
                key: "centurion:0af7".into(),
                name: "Logitech G PRO X 2 LIGHTSPEED".into(),
                kind: DeviceKind::Headset,
                percent: 79,
                via: "2.4 GHz receiver".into(),
                hw: Some((0x046D, 0x0AF7)),
                ..Default::default()
            },
            DeviceStatus {
                key: "legacy:ghub:prox2".into(),
                name: "PRO X 2 Lightspeed Gaming Headset".into(),
                kind: DeviceKind::Headset,
                percent: 79,
                via: "G HUB".into(),
                ..Default::default()
            },
        ];
        collapse_duplicates(&mut readings);
        assert_eq!(readings.len(), 1);
        assert!(readings[0].name.to_ascii_lowercase().contains("lightspeed"));
    }
}
