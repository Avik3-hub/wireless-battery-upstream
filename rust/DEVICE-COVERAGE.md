# Device coverage

Wireless Battery 2.0 combines device readers from [Ferloom's pinned BatteryHub source](https://github.com/ferloom/Wireless-Device-Battery-Monitor/tree/e5ad2d92ac3dfa75a3af7f95bbf589a40ca5b068#supported-devices) with readers from Wireless Battery 1.5.5. When a listed legacy USB device has no fresh native reading, the bundled compatibility reader uses the released C# protocol. It also reads Logitech G HUB when the local service is running. Hardware confirmation is tracked per connection.

## Existing Wireless Battery models

| Device | Wireless Battery 2.0 coverage |
|---|---|
| 8BitDo Ultimate 2 Wireless for PC | Ported the existing `2DC8:310B` receiver reader and packet test. |
| ASUS ROG Harpe Ace Aim Lab Edition | Imported ROG Omni and direct USB readers. |
| ATK X1 SE | The imported CompX reader covers the `373B:10C9` receiver. Exact X1 SE identification needs hardware confirmation. |
| AULA F75 Max | Ported the existing `05AC:024F` / `FF60:0061` receiver reader. Charging-state validation is pending. |
| HyperX Cloud Alpha Wireless | Imported legacy reader matches `03F0:098D`. |
| HyperX Cloud Alpha 2 Wireless | Ported the existing `03F0:08BE` base station reader and packet test. |
| HyperX Cloud III Wireless | Imported `05B7` / `0C9D` receiver reader. The compatibility reader covers the existing `06B7` USB path. |
| Logitech G305 LIGHTSPEED | Generic HID++ receiver support with the dedicated 1.5.5 `046D:C53F` reader as fallback. |
| Logitech G535 LIGHTSPEED | Native HID++ ADC support for `046D:0AC4`, including its model-specific voltage curve and charging/full power states. |
| Logitech G735 LIGHTSPEED | Imported dedicated HID++ receiver reader. |
| Logitech PRO X Wireless | Imported HID++ reader includes its voltage calibration. The compatibility reader preserves the G HUB path. |
| Logitech PRO X2 SUPERSTRIKE | Generic HID++ Unified Battery reader is available. Verify the `C54D` receiver and model name. |
| Logitech G435 (`046D:0ACB` / `0ADF`) | Native reader: older Realtek dongle uses FFC0 feature/report-6 bridge (audio-gated); newer Holtek uses FF00 CRC frames. Shown as **G435 Wireless Gaming Headset**. |
| Keychron Link (`3434:D030` / `D031`) | Mice via 008C feature report 51. Keyboards via FF60 B2/A4 — stock firmware does **not** answer A4 over 2.4 GHz (listen-only stays empty); needs Bluetooth or patched A4-push firmware. Guided Launcher capture still wanted if stock ever exposes %. |
| Razer BlackShark V3 Pro | Ported the C# `1532:0577` PC receiver reader and added packet tests. |
| Sony DualShock 4, DualSense, DualSense Edge | Imported PlayStation readers. Basic Bluetooth reports can omit battery information. |
| SteelSeries Apex Pro TKL Wireless | Ported the existing SteelSeries GG reader. It reads the installed GG service over loopback. |
| VXE R1 / NordicMouse | Supports the `3554:F58A` and `373B:1272` receivers and the `3554:F58C` and `373B:1273` cable interfaces. The `373B:1273` cable returned a live 100% reading on hardware. |

## Additional families in the imported reader set

Examples worth testing first are SteelSeries Arctis Nova and GameBuds, Corsair Virtuoso and HS80 MAX, Redragon M913 and M915, Endgame Gear OP1w and XM2w, Sony INZONE H5 and PULSE 3D, Audeze Maxwell, and Apple AirPods. The upstream table specifies receiver variants, firmware conditions, and coarse readings. The BlackShark V2 Pro PlayStation driver is inactive in this preview because its read temporarily changes dongle mode.

The [complete upstream family index](UPSTREAM-DEVICES.md) includes distinctions such as Logitech **PRO X 2** headset versus the **PRO X2 SUPERSTRIKE** mouse, and Razer **BlackShark V3** versus **BlackShark V3 Pro**. Each model belongs in the public approved list after checking an actual reading on its listed connection.
