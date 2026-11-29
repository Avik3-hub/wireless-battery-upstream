use std::collections::BTreeSet;

use serde_json::{Value, json};
use wireless_battery::util::{reg_delete_value, reg_get_string, reg_set_string};

const SETTINGS: &str = r"Software\WirelessBattery";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PRODUCT: &str = "Wireless Battery";
pub const LOW_BATTERY_CHOICES: [i32; 5] = [5, 10, 15, 20, 25];

pub struct Preferences {
    pub widget: bool,
    pub displays: Option<BTreeSet<String>>,
    pub hidden: BTreeSet<String>,
    pub order: Vec<String>,
    /// Warn once per discharge when percent is at or below this value (default 15).
    pub low_battery: i32,
}

impl Preferences {
    pub fn load(demo: bool) -> Self {
        let stored = if demo { None } else { reg_get_string(SETTINGS, "Preferences") };
        let json: Value = stored.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
        let low = json["low_battery"].as_i64().unwrap_or(15) as i32;
        let hidden: BTreeSet<String> = json["hidden"].as_array().map(|items| strings(items)).unwrap_or_default();
        let order: Vec<String> = json["order"].as_array()
            .map(|items| items.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        // Collapse dual-path preference keys (e.g. Nova 4 cable PID → receiver identity).
        let hidden = hidden.into_iter().map(|key| crate::compatible::canonical_pref_key(&key)).collect();
        let mut seen = BTreeSet::new();
        let order: Vec<String> = order.into_iter().map(|key| crate::compatible::canonical_pref_key(&key))
            .filter(|key| seen.insert(key.clone())).collect();
        Self {
            widget: json["widget"].as_bool().unwrap_or(true),
            displays: json["displays"].as_array().map(|items| strings(items)),
            hidden,
            order,
            low_battery: if LOW_BATTERY_CHOICES.contains(&low) { low } else { 15 },
        }
    }

    pub fn save(&self) {
        let _ = reg_set_string(SETTINGS, "Preferences", &json!({
            "widget": self.widget, "displays": self.displays, "hidden": self.hidden,
            "order": self.order, "low_battery": self.low_battery
        }).to_string());
    }

    pub fn shows_on(&self, display: &str) -> bool {
        self.widget && self.displays.as_ref().is_none_or(|selection| selection.contains(display))
    }

    pub fn toggle_display(&mut self, display: &str) {
        let selection = self.displays.get_or_insert_with(BTreeSet::new);
        if !selection.remove(display) { selection.insert(display.to_owned()); }
    }

    pub fn cycle_low_battery(&mut self) {
        let index = LOW_BATTERY_CHOICES.iter().position(|v| *v == self.low_battery).unwrap_or(2);
        self.low_battery = LOW_BATTERY_CHOICES[(index + 1) % LOW_BATTERY_CHOICES.len()];
    }
}

fn strings(items: &[Value]) -> BTreeSet<String> {
    items.iter().filter_map(Value::as_str).map(str::to_owned).collect()
}

pub fn startup_enabled() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    reg_get_string(RUN, PRODUCT).is_some_and(|command| {
        command.eq_ignore_ascii_case(&format!("\"{}\"", exe.display()))
    })
}

pub fn toggle_startup() -> bool {
    if startup_enabled() { return reg_delete_value(RUN, PRODUCT); }
    let Ok(exe) = std::env::current_exe() else { return false };
    reg_set_string(RUN, PRODUCT, &format!("\"{}\"", exe.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selecting_one_display_exits_all_displays_mode() {
        let mut preferences = Preferences::load(true);
        assert!(preferences.shows_on("1") && preferences.shows_on("2"));
        preferences.toggle_display("2");
        assert!(!preferences.shows_on("1") && preferences.shows_on("2"));
        preferences.toggle_display("2");
        assert!(!preferences.shows_on("2"));
        preferences.displays = None;
        assert!(preferences.shows_on("1") && preferences.shows_on("2"));
    }

    #[test]
    fn cycles_low_battery_thresholds() {
        let mut preferences = Preferences::load(true);
        assert_eq!(preferences.low_battery, 15);
        preferences.cycle_low_battery();
        assert_eq!(preferences.low_battery, 20);
    }
}
