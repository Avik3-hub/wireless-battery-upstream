# UI icons (SVG → alpha masks)

Drop white-on-transparent **SVG** files here (stroke `currentColor` is fine).  
Rasterize to `*.alpha` masks (64×64, little-endian `u32 width`, `u32 height`, then raw alpha bytes) before release builds, or regenerate with `resvg` + the project’s icon script.

Expected names used by `src/icons.rs`:

| File | Used as |
|------|---------|
| `mouse.svg` | DeviceKind::Mouse |
| `keyboard.svg` | DeviceKind::Keyboard |
| `headset.svg` | Headset |
| `earbuds.svg` | Earbuds |
| `speaker.svg` | Speaker |
| `gamepad.svg` | Gamepad |
| `phone.svg` | Phone |
| `microphone.svg` | Microphone |
| `pen.svg` | Rename / pencil |
| `eye.svg` / `eye-off.svg` | Strip visibility |
| `close.svg` | Close / cancel |
| `refresh.svg` | Refresh devices |
| `plus.svg` | Add device |
| `settings.svg` | Settings / gear |
| `check.svg` | Confirm |
| `chevron-down.svg` / `chevron-right.svg` | Expand |
| `bolt.svg` | Charging accent (optional) |
| `battery.svg` / `battery-low.svg` | PC battery / low |
| `battery-full.svg` / `battery-75.svg` / `battery-50.svg` / `battery-25.svg` | Flyout level tiers |
| `monitor.svg` | Display rows |
| `info.svg` / `warning.svg` | Notices |

| `pin-on.svg` / `pin-off.svg` | Header pin (pinned / unpinned) |
| `history.svg` / `chart.svg` / `download.svg` | History / chart chrome |
| `notification-on.svg` / `notification-off.svg` | Notification toggles |

Committed companions: matching `*.svg` sources and `*.alpha` masks. Drawn via `icons::draw` (tinted alpha).