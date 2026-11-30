## What’s new in 2.1.1

Visual bugs fixed and performance improvements — flyout battery glyph size/spacing, toast placement matching the strip side, copy-report wait toast punctuation, and safer text/close spacing on long notices.

## Verification

- Microsoft Defender: custom file scan (ScanType 3) after SignatureUpdate — **no threats found** in the final `WirelessBattery-Setup.exe` or portable `WirelessBattery.exe`.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/663d0fde6d95a8a36acce40d8f31e780909686c55e5a6cd3938fdc4d97d9df08)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/35a0f68c3ed525104c264cdf1400517a54b2e94599b3db8814cf555c57103ba0)
- Exact SHA-256 values are included in `SHA256.txt`.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. VirusTotal hash links above are the permanent report URLs for these exact builds; if a brand-new hash has not been uploaded yet, open the link and submit the matching file once to populate the community report.
