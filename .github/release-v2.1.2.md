## What’s new in 2.1.2

Light mode, strip contrast that follows the taskbar, device fixes, and brand polish.

- **Light mode** for the flyout / chart / toasts (Settings toggle); strip icons stay readable on light *and* dark taskbars (auto contrast)
- **Brand icon** in flyout headers (WirelessBattery.ico) instead of a mint bolt mark; Settings **Exit** restored
- **Chart contrast** and Day / Week / Month control centering in light UI
- **Refresh devices** keeps the flyout open
- **SHA-256 manifest** helpers (`write-sha256-manifest.ps1` / `verify-sha256-manifest.ps1`) so release checksums stay in sha256sum order for Check for updates

## Device support this round

- **Barracuda X / Barracuda 2.4 GHz** (`1532:0536` / companion `0535`) — #19
- **Logitech G435 LIGHTSPEED** first-discovery when the audio gate is briefly busy — #20
- **ATK F1 PRO** dongle + cable collapsed to one tray entry — #21
- **Logitech same-instance multi-row collapse** — PRO X SUPERLIGHT 2 (and similar) no longer appears as separate G HUB / receiver / Bluetooth tray lines; real PRO X2 SUPERSTRIKE SKUs stay distinct

## Verification

- Microsoft Defender: custom file scan (ScanType 3) after SignatureUpdate — **no threats found** in the final `WirelessBattery-Setup.exe` or portable `WirelessBattery.exe`.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/8f2d3299fa5b532971bdbc73946bd216c9f3dbb237d8949db1d3c1fd88811ad7)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/d4bebb773f210f06ea3f4aca68d474ed14f9aa952aa991661c9ad38ef227e87e)
- **SHA-256 (from `SHA256.txt`):**
  - Setup `WirelessBattery-Setup.exe`: `8f2d3299fa5b532971bdbc73946bd216c9f3dbb237d8949db1d3c1fd88811ad7`
  - Portable `WirelessBattery.exe`: `d4bebb773f210f06ea3f4aca68d474ed14f9aa952aa991661c9ad38ef227e87e`
- Exact SHA-256 values are also included in `SHA256.txt` attached to this release.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established.
