# Wireless Battery 2.0.1

Patch release focused on duplicate tray identities, SteelSeries Nova 4 accuracy, MageGee Light87 support, and flyout/menu polish.

## Highlights

- One tray entry for the same peripheral across cable charging and 2.4 GHz / Nearlink receiver paths (ATK X1 SE and the same CompX merge pattern used by Pulsar / VXE).
- Remembered disconnected devices no longer leave a second gray alias next to the live reading.
- Flyout: hover highlights; **Settings >** opens a custom dark cascading submenu to the left on hover (main flyout stays open); right-click menu dismisses on outside click.
- App updates remain silent background Inno installs (`/VERYSILENT`); no admin elevation.

## Device additions and fixes

- Fix SteelSeries Arctis Nova 4 battery (discrete 0–4; matches GG ~25% steps instead of misreading 1%/3%).
- One Nova 4 tray entry across dongle (`1038:12F2`) and USB-C charging (`1038:12F0`).
- Add MageGee Light87 support (`056D:C077` / `28E9:307E`, shared I-CHIP protocol with Yunzii B87).
- ATK X1 SE: merge `373B:10C9` Nearlink receiver and `373B:1107` USB-C charging identity into `compx:atk10c9`.

## Verification

- Microsoft Defender: no threats found in the final app, compatibility helper, installer or portable ZIP.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/e3a2ecd762cad189e4e798679e93769b9a9f10d2cb1b5b65d3c26e5b02fcef70)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/0e789caec784851b83b16b6e95bcd4acf0195b41036f7881699cb1c3346483e4)
- Exact SHA-256 values are included in `SHA256.txt`.

The installer is not yet code-signed. Microsoft Defender reports the files clean, but SmartScreen may still show an unknown-publisher warning until signing and reputation are established. Some VirusTotal engines may also report generic heuristic detections; the linked reports show the complete vendor results.

Thank you to everyone who submitted device reports (including issue #17) and tested builds.
