# Wireless Battery 2.0.2

A polish release for the Rust-powered 2.x experience: clearer battery readings, estimated remaining time, and a calmer dark flyout that feels at home next to the Windows taskbar. Everything since **2.0.0** is here in one place — new UI, device fixes, and the tray refinements that followed.

## What’s new in 2.0.2

Open the flyout and the story is immediate: **battery percent** front and center, with **estimated remaining hours** when drain history is strong enough (and a gentle “Need more runtime” cue when it isn’t). Day / Week / Month sparklines sit beside each device so you can glance at the trend without leaving the tray.

The flyout itself got a careful pass:

- Custom dark UI, centered and about **25% larger**, with a clearer device picker
- **Settings** and monitor choices open as **side cascades** (not expand-down), placed on-monitor with `place_on_monitor` / `place_beside`
- Hover highlights, row-click opens the chart, outside right-click closes cleanly
- **Display 1 / 2** labels match Windows **Identify** (primary-first)
- Menus stay on the active monitor — no spill onto a second screen
- Optional taskbar widget: turn **Show on taskbar** off and the **NotifyIcon tray** still stays available
- **Start with Windows** defaults to **On** for new installs (and older prefs without the key), without overwriting a deliberate Off

## Since 2.0.0 — the journey so far

**2.0.0** moved Wireless Battery to a Rust core: lighter idle footprint, broader native readers, multi-display taskbar placement, and the familiar color language — green while charging, red when low and draining, gray when a remembered device is away.

**2.0.1** cleaned up dual connection paths and device accuracy:

- One tray identity across cable charging and 2.4 GHz / Nearlink receivers (ATK X1 SE and the CompX merge pattern)
- SteelSeries **Arctis Nova 4** battery fixed to discrete 0–4 steps (matches GG), one entry for dongle and USB-C
- **MageGee Light87** support
- Early flyout polish: hover highlights and the dark Settings cascade

**2.0.2** finishes the tray experience: time-left estimates, history charts, cascade placement, Identify-aligned displays, tray-always-available, and Start with Windows On by default.

Language still follows the Windows display language (21 packs + English) — never forced to English.

## Device highlights

- Dual-path merge for ATK / CompX cable vs receiver (no duplicate gray aliases)
- SteelSeries Arctis Nova 4 accuracy and shared dongle / USB-C identity
- MageGee Light87 (`056D:C077` / `28E9:307E`)
- Broader ATK BlackShark-family and related HID paths from the 2.0.x Rust reader set

## Verification

- Microsoft Defender: custom file scan (ScanType 3) after SignatureUpdate — **no threats found** in the final `WirelessBattery-Setup.exe` or portable `WirelessBattery.exe`.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/b59736417dd4babe452fc4002944ea2c14971d5b49d751274f08fe79a190fd28)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/e2f9a60f90e4dccb37451ca295bbfd72877d1e07c9813afedc4b1b86ab538064)
- Exact SHA-256 values are included in `SHA256.txt`.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. VirusTotal hash links above are the permanent report URLs for these exact builds; if a brand-new hash has not been uploaded yet, open the link and submit the matching file once to populate the community report. Some VirusTotal engines may also report generic heuristic detections; the linked reports show the complete vendor results.

Thank you to everyone who submitted device reports, tested builds, and shared feedback on the new flyout.
