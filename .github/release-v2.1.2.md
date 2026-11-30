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

## Known follow-up

- **Logitech multi-mouse duplicates** (e.g. PRO X2 / SUPERSTRIKE / Superlight showing as separate tray lines on one receiver) are **not** fixed in 2.1.2. Please send **Copy device report** while all mice are on; that report is what we need before shipping a merge.

## Verification

- Microsoft Defender: custom file scan (ScanType 3) after SignatureUpdate — **no threats found** in the final `WirelessBattery-Setup.exe` or portable `WirelessBattery.exe`.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/SETUP_SHA256_PLACEHOLDER)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/PORTABLE_SHA256_PLACEHOLDER)
- Exact SHA-256 values are included in `SHA256.txt`.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. VirusTotal hash links above are the permanent report URLs for these exact builds.
