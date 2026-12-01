## What’s new in 2.2.0

Single EXE: Compat helper retired; G HUB and remaining Compat HID paths run in-process.

- **One process only** — no `WirelessBattery-Compat.exe` in Setup or portable ZIP
- **Native G HUB** WebSocket client (`ws://127.0.0.1:9010`) for Logitech battery via G HUB
- **HyperX Cloud III cable** PID `03F0:06B7` (same `0x66` protocol as the wireless paths)
- **8BitDo Ultimate 2C** passive battery reader (`310A` / `301A` / `301B`)
- **CompX catch-all** for compatible `3554`/`373B` report-08 mice (same exclusions as the legacy reader)

## Verification

- Microsoft Defender: custom file scan (ScanType 3) after SignatureUpdate — **no threats found** in the final `WirelessBattery-Setup.exe` or portable `WirelessBattery.exe`.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/8b46732c5dad405bd817841569294bda110236d9c40bf88f95b482e8f0095b9f) — **3/68**, no Trojan labels (Microsoft undetected)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/86d77f2a6c3b2de8e990ea9ca65be7c0137a0523abb97e81e39a6b6a0067b66e) — **1/68**, no Trojan labels (Microsoft undetected)
- **SHA-256 (from `SHA256.txt`):**
  - Setup `WirelessBattery-Setup.exe`: `8b46732c5dad405bd817841569294bda110236d9c40bf88f95b482e8f0095b9f`
  - Portable `WirelessBattery.exe`: `86d77f2a6c3b2de8e990ea9ca65be7c0137a0523abb97e81e39a6b6a0067b66e`
- Exact SHA-256 values are also included in `SHA256.txt` attached to this release.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. Some VirusTotal engines may also report generic heuristic detections; the linked reports show the complete vendor results.
