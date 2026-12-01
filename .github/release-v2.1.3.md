## What’s new in 2.1.3

Language picker, PRO X 2 LIGHTSPEED dedupe, Endgame OP1w cable/charging, and fuller translations.

- **Settings → Language** side list (like **Show widget on**): Automatic follows Windows display language; pick English or any built-in pack. Choice is saved.
- **Translations:** chart / setup / tip strings that were still English are filled in across the language packs.
- **PRO X 2 LIGHTSPEED headset:** G HUB short name and receiver name collapse to one tray row (`046D:0AF7`) — #12
- **Endgame Gear OP1w / XM2w 4k while on cable:** when the 4K dongle reports asleep, the same battery command is read on the mouse USB PID (`1972` / `1984` / `1968` / `1982`) and shown as charging — #12

## Still waiting on reports (not inventable)

- AULA sticky 80% with hub closed — #18 (need paired hub-open / hub-closed Copy device reports)
- Baseus AeQur GH02 — #22 (need Copy device report with vendor % if any)
- Keychron Link USB battery — waiting on a report while Link shows a %
- Other HID gaps (Orbital, Vaxee, Model O, …) stay blocked without a safe frame

## Verification

- Microsoft Defender: clean (Setup + Portable)
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/8b0635476ab051215d4da2b4deaf25734b04a9319b9311e55d112e8d589eed06) — SHA-256 `8b0635476ab051215d4da2b4deaf25734b04a9319b9311e55d112e8d589eed06`
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/5848d3c742383b20f623fbc97ecb50d6a142e03a602fa282cc6f3bc2ce7239f6) — SHA-256 `5848d3c742383b20f623fbc97ecb50d6a142e03a602fa282cc6f3bc2ce7239f6`
- Exact SHA-256 values are included in `SHA256.txt`.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. Some VirusTotal engines may also report generic heuristic detections; the linked reports show the complete vendor results.
