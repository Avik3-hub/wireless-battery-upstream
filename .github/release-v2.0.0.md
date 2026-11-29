# Wireless Battery 2.0.0

Wireless Battery is now powered by Rust. This is an in-place update of the same app: existing installations can use **Check for updates**, and the installer keeps the existing app identity and settings.

## Highlights

- Lower background CPU and memory overhead with the new Rust core.
- Expanded native device support by combining Wireless Battery's verified readers with the pinned open-source BatteryHub driver set.
- Hold and drag a taskbar device to reorder it directly.
- Charging devices are green, disconnected remembered devices are gray, and devices at 25% or below are red when not charging.
- 21 localization packs plus the built-in English interface.
- Multi-display taskbar placement, automatic updates, device reports and existing preferences are retained.

## Device additions and fixes

- Logitech G535 LIGHTSPEED native HID++ battery and charging/full-state support.
- IPI PIAO / Float 88 receivers `372E:1014` and `372E:1015`.
- Experimental SteelSeries Arctis Nova 4 family IDs, pending hardware feedback.
- Broader support for Logitech, Razer, SteelSeries, HyperX, ASUS, AJAZZ, Attack Shark, Endgame Gear, AULA, Sony controllers and other HID/Bluetooth devices.
- The former compatibility reader remains bundled for already-verified legacy devices during the Rust migration.

## Verification

- Microsoft Defender: no threats found in the final app, compatibility helper, installer or portable ZIP.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/7f086cd33ce99a78e6e46b788f234fdcc994c35a5e60651814f28aa6b21113d7)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/06477638d9919b9eb330708eff82dea8a3c8e9a83303ed3eebcb6fe719afeca5)
- Exact SHA-256 values are included in `SHA256.txt`.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. Some VirusTotal engines may also report generic heuristic detections; the linked reports show the complete vendor results.

Thank you to everyone who submitted device reports, tested builds and shared ideas. Please keep the feedback coming.
