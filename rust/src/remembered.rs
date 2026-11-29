use std::io::Read;
use std::path::PathBuf;

use serde_json::{Value, json};
use wireless_battery::device::{DeviceKind, DeviceStatus};

const KINDS: [DeviceKind; 9] = [
    DeviceKind::Other, DeviceKind::Mouse, DeviceKind::Headset, DeviceKind::Keyboard,
    DeviceKind::Gamepad, DeviceKind::Phone, DeviceKind::Microphone, DeviceKind::Earbuds, DeviceKind::Speaker,
];

fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Wireless Battery").join("last-readings.json"))
}

pub fn load() -> Vec<DeviceStatus> {
    let Some(path) = path() else { return Vec::new() };
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let mut bytes = Vec::new();
    if file.take(512 * 1024).read_to_end(&mut bytes).is_err() { return Vec::new() }
    decode(&bytes).unwrap_or_default()
}

fn decode(bytes: &[u8]) -> Option<Vec<DeviceStatus>> {
    let entries: Vec<Value> = serde_json::from_slice(bytes).ok()?;
    let mut out: Vec<_> = entries.into_iter().take(128).filter_map(|row| {
        let percent = row["percent"].as_i64().filter(|value| (-1..=100).contains(value))?;
        let level = row["level"].as_str().unwrap_or_default();
        if percent < 0 && level.is_empty() { return None }
        let hw = match (row["hw_vid"].as_u64(), row["hw_pid"].as_u64()) {
            (Some(vid), Some(pid)) if vid <= u16::MAX as u64 && pid <= u16::MAX as u64 => {
                Some((vid as u16, pid as u16))
            }
            _ => None,
        };
        let name = row["name"].as_str()?.to_owned();
        let raw_key = row["key"].as_str()?;
        // Collapse historical dual-path keys (ATK mouse vs ATK X1 SE Nearlink) on recall.
        let key = crate::compatible::canonical_device_key(raw_key, &name);
        Some(DeviceStatus {
            key, name,
            percent: percent as i32, level_text: level.into(),
            via: row["via"].as_str().unwrap_or_default().into(),
            kind: row["kind"].as_u64().and_then(|id| KINDS.get(id as usize)).copied().unwrap_or_default(),
            // Dimmed last-known level; connected stays true so flyout/tooltip say "asleep"
            // (uykuda) until a live poll proves the hardware is gone (then disconnected).
            asleep: true, connected: true, charging: false, hw, ..Default::default()
        })
    }).collect();
    crate::compatible::collapse_duplicates(&mut out);
    Some(out)
}

pub fn save(readings: &[DeviceStatus]) {
    let Some(path) = path() else { return };
    let entries: Vec<_> = readings.iter().take(128).map(|reading| {
        let mut row = json!({
            "key": reading.key, "name": reading.name, "via": reading.via,
            "kind": reading.kind as usize, "percent": reading.percent, "level": reading.level_text,
        });
        if let Some((vid, pid)) = reading.hw {
            row["hw_vid"] = json!(vid);
            row["hw_pid"] = json!(pid);
        }
        row
    }).collect();
    let Ok(bytes) = serde_json::to_vec(&entries) else { return };
    if std::fs::read(&path).ok().as_deref() == Some(bytes.as_slice()) { return }
    let Some(directory) = path.parent() else { return };
    if std::fs::create_dir_all(directory).is_err() { return }
    let temporary = path.with_extension("tmp");
    if std::fs::write(&temporary, bytes).is_ok() {
        let _ = wireless_battery::util::replace_file(&temporary, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recalled_values_start_dimmed_and_never_show_a_charging_state() {
        let data = br#"[{"percent":42,"key":"x","name":"Headset","kind":2,"charging":true,"hw_vid":1386,"hw_pid":1400}]"#;
        let reading = decode(data).unwrap().remove(0);
        assert!(reading.asleep && reading.connected && !reading.charging);
        assert_eq!((reading.percent, reading.kind), (42, DeviceKind::Headset));
        assert_eq!(reading.hw, Some((1386, 1400)));
    }
}
