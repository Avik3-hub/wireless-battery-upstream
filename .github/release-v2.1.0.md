# Wireless Battery 2.1.0

This is the big one. **2.1.0** turns the tray experience into a proper dark flyout product — Inter typography, SVG icons, soft shadows, drag-and-drop order, per-monitor placement, and a real battery history lab. Same light Rust core as 2.0.x; a far sharper daily UI.

## What’s new in 2.1.0

Open the strip and you get a **brand-new dark flyout**: Inter fonts, crisp SVG icons, soft shadows, pin on/off, and clean column dividers. Battery no longer shouts a giant percent — you get **four-tier glyphs** (mint → amber → coral) that read at a glance.

- **Drag-and-drop reorder** — grab a row, float the card, drop it; the taskbar strip follows and the order sticks
- **Per-monitor Show widget** — Display N → **Left | Right | Off**; cascades open inward and stay clamped on-screen
- **Battery history** — Day / Week / Month with a real dropdown, hover cues, charge/runtime analysis, and time-left when the trend is strong enough
- **Hide / rename** — eye toggles visibility, pencil renames; guided **Set up** plus manual add for stubborn hardware
- **Right-click opens the same flyout**; **Copy device report** lives under Settings; Exit is gone from the menu
- **Toasts** for updates and info; themed setup dialogs; cursor-monitor centering so panels appear where you’re working
- **2K / 4K DPI** — above-1080p scales at about **25% smaller** than the previous aggressive scale; 1080p stays unchanged

## Device support this round

- Logitech **G930** dongle path
- Logitech **G435** improvements
- **Keychron Link** probes
- Claws / BLE GATT and related Bluetooth reader polish

Language still follows the Windows display language (21 packs + English).

## Since 2.0.2 — the show continues

**2.0.0** shipped the Rust core. **2.0.1** cleaned dual-path merges and Nova 4 / MageGee. **2.0.2** added time-left estimates, sparklines, and cascade placement. **2.1.0** is the UI leap: flyout redesign, history charts, reorder, per-monitor Left/Right/Off, DPI polish, and broader device coverage.

## Verification

- Microsoft Defender: custom file scan (ScanType 3) after SignatureUpdate — **no threats found** in the final `WirelessBattery-Setup.exe` or portable `WirelessBattery.exe`.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/d681cf7cfea7a652732303ef761d633534f2f6a0093eedd13ab66bec60b6b9fe)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/f141e325341a564886181aa5ae37a485c9aee2582d2f4ae07dc27a8f8da9fd6b)
- Exact SHA-256 values are included in `SHA256.txt`.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. VirusTotal hash links above are the permanent report URLs for these exact builds; if a brand-new hash has not been uploaded yet, open the link and submit the matching file once to populate the community report. Some VirusTotal engines may also report generic heuristic detections; the linked reports show the complete vendor results.

Thank you to everyone who submitted device reports, tested builds, and pushed the flyout design forward.
