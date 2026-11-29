# Wireless Battery 2.0.0

Battery levels of your wireless headset, mouse, keyboard and controller, right on the Windows 10/11 taskbar.

[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support-FFDD00?logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/cangoksoy)
[![GitHub Sponsors](https://img.shields.io/badge/GitHub-Sponsor-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/cngksy)
[![Latest release](https://badgen.net/github/tag/cngksy/wireless-battery?label=Release&color=2ea44f)](https://github.com/cngksy/wireless-battery/releases/latest)
[![Downloads](https://badgen.net/github/assets-dl/cngksy/wireless-battery/total?label=Downloads&color=0a84ff)](https://github.com/cngksy/wireless-battery/releases)
[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=white)](https://github.com/cngksy/wireless-battery/releases/latest)
[![GitHub Stars](https://img.shields.io/github/stars/cngksy/wireless-battery?label=Star&logo=github&color=yellow)](https://github.com/cngksy/wireless-battery/stargazers)
[![License](https://img.shields.io/github/license/cngksy/wireless-battery?label=License&color=lightgrey)](LICENSE)
[![VirusTotal](https://img.shields.io/badge/VirusTotal-latest%20scan%20reports-394EFF?logo=virustotal&logoColor=white)](https://github.com/cngksy/wireless-battery/releases/latest)
[![Report a device](https://img.shields.io/badge/Report-a%20device-2ea44f?logo=github)][device-report]
[![Report a bug](https://img.shields.io/badge/Report-a%20bug-d73a49?logo=github)](https://github.com/cngksy/wireless-battery/issues/new?title=Bug%3A%20)
[![Share on Reddit](https://img.shields.io/badge/Reddit-Share-FF4500?logo=reddit&logoColor=white)](https://www.reddit.com/submit?url=https%3A%2F%2Fgithub.com%2Fcngksy%2Fwireless-battery&title=Wireless%20Battery%20-%20see%20your%20wireless%20device%20batteries%20on%20the%20Windows%20taskbar)

**Download:** https://github.com/cngksy/wireless-battery/releases/latest — `WirelessBattery-Setup.exe` (recommended) or `WirelessBattery-portable.zip`. No GitHub account needed.

- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/7f086cd33ce99a78e6e46b788f234fdcc994c35a5e60651814f28aa6b21113d7)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/06477638d9919b9eb330708eff82dea8a3c8e9a83303ed3eebcb6fe719afeca5)

## What's new in 2.0.0

- Rebuilt the application in **Rust** for a smaller background footprint and more efficient device polling.
- Greatly expanded native device support by combining Wireless Battery's verified readers with the pinned BatteryHub/Ferloom driver set. The previous 1.5.5 reader remains bundled as a compatibility fallback for already verified devices.
- Hold a device indicator, drag it, and release to arrange devices directly on the taskbar.
- Charging indicators and lightning marks are green; a discharging device at 25% or below turns red.
- Disconnected devices keep their last reading in gray by default.
- Added 21 localization packs alongside English, selected automatically from the Windows display language.
- Added or expanded support for IPI PIAO / Float 88, SteelSeries Arctis Nova 4, Aerox 5, Razer BlackShark V2 Pro, Viper V2 Pro, AJAZZ 2.4G 8K, AttackShark X11/V3 and Endgame Gear OP1w 4K v2. Hardware confirmation is still requested for newly reported models.

[Read the full release notes](https://github.com/cngksy/wireless-battery/releases/tag/v2.0.0)

The installer upgrades the existing Wireless Battery installation for your user account; it does not install a second application. It needs no administrator rights and adds a Start menu shortcut and an uninstaller. For portable use, extract the ZIP and run `WirelessBattery.exe`.
Before installing or updating, any running copy of Wireless Battery is closed automatically and safely; there is no need to choose Exit from the tray menu first.

## How it works

**Battery indicator on the taskbar.** Battery levels of wireless devices such as headsets, mice and keyboards appear next to the clock, just left of the system icons. A charging device is shown in green with a ⚡ mark. Discharging batteries at 25% or lower turn red.

![Headset, mouse and keyboard battery levels on the taskbar](docs/taskbar.png)

**Device details.** Hold the pointer over a device for 1.2 seconds to see its name, battery level, time of the last reading and where the data comes from (G HUB, SteelSeries GG, Bluetooth, etc.).

![Details shown when hovering over a device](docs/hover.png)

**Right-click menu.** Right-click the battery indicator to open the menu. From there you can show or hide each device, turn the indicator off, and manage starting with Windows and update checks. You can also open Wireless Battery from Start or launch the portable EXE again to access the menu when the indicator is hidden.

![Right-click menu](docs/menu.png)

## Usage

- Supported devices that report a battery level are detected automatically. The indicator appears on every monitor with a taskbar by default. Use **Show on display** in the right-click menu to toggle individual displays or return to **All displays**. A selected monitor keeps its check mark when unplugged and shows the indicator again when it reconnects and its Windows taskbar is available.
- Hovering over a device shows only that device's name, battery level and last reading.
- Hold the left mouse button on a device, drag it to a new position, and release to save the taskbar order.
- Click a device in the right-click menu to show or hide it; the check mark shows its visibility. Choices are saved locally.
- If your device does not show up, choose **Copy device report** in the menu. The IDs of connected USB devices are copied to the clipboard; paste the report wherever you want with Ctrl+V. No browser page is opened. The report contains no device paths, serial numbers or Bluetooth device names. It also listens for 10 seconds to the vendor channels of devices that are not supported yet and includes what they send; nothing is sent to any device. For a headset, one report while charging and one while not charging helps the most.
- The app checks GitHub for the latest version 30 seconds after starting and every 6 hours after that. When a new version is out, it shows one notification. Clicking **Check for updates**, **New version: … — Install**, or the update notification downloads the official installer, checks its SHA-256 against the release checksums, and installs it in the background. The app closes during installation, restarts, and confirms the new version with an "Updated successfully" notification. Versions older than 1.4.7 need one final manual update to enable this flow.
- Opening the menu silently refreshes update availability when the last successful check was over five minutes ago.
- When already up to date, the result appears in the update menu item. Wireless Battery displays update and low-battery notifications in a small pop-up.
- "Start with Windows" manages the startup entry for your user account; clicking it again removes the check mark and the entry.
- The app includes English plus 21 localization packs and follows the Windows display language automatically.
- While the right-click menu is open, a left or right click on the indicator closes it.
- Device details appear after the pointer rests on the indicator for 1.2 seconds, and never while the menu is open.
- Battery levels refresh automatically every 60 seconds. Taskbar and monitor changes are tracked separately.
- After plugging in a new device, use **Refresh now** to scan right away.
- If Windows reports a system battery, enable **PC battery** from the device list to show it on the taskbar.
- Disconnected devices keep their last reported battery level in gray, including after an app restart. To hide a device, uncheck it in the menu. Low battery alerts use current readings.

<a name="supported-devices"></a>

## Device compatibility

**Your device may work even if it isn't listed below.** Wireless Battery automatically looks for battery data on connected devices. Plug in or pair your device, turn it on, and choose **Refresh now** from the tray menu.

### Other devices

- Bluetooth devices that report battery information to Windows
- XInput controllers that report battery information (some show a level such as Low or Full)
- Logitech devices that report battery information through G HUB or HID++ 2.0 on a compatible Unifying, Bolt, Lightspeed, or Nano receiver
- ATK / VXE mice that use a compatible USB receiver

If your device still doesn't appear, [send a device report](#bug-report).

### Approved devices

These models have built-in support in Wireless Battery.

- **8BitDo** Ultimate 2 Wireless for PC
- **AJAZZ** 2.4G 8K
- **ASUS** ROG Harpe Ace Aim Lab Edition
- **AttackShark** X11 / V3
- **ATK** X1 SE
- **AULA** F75 Max
- **Endgame Gear** OP1w 4K v2
- **HyperX** Cloud Alpha Wireless
- **HyperX** Cloud Alpha 2 Wireless
- **HyperX** Cloud III Wireless
- **Logitech** G305 LIGHTSPEED
- **Logitech** G535 LIGHTSPEED
- **Logitech** G735 LIGHTSPEED
- **Logitech** PRO X Wireless
- **Logitech** PRO X2 SUPERSTRIKE
- **Razer** BlackShark V3 Pro
- **Razer** BlackShark V2 Pro
- **Razer** Viper V2 Pro
- **Sony** DualShock 4
- **Sony** DualSense
- **Sony** DualSense Edge
- **SteelSeries** Apex Pro TKL Wireless
- **SteelSeries** Aerox 5 Wireless
- **SteelSeries** Arctis Nova 4
- **IPI** PIAO / Float 88
- **VXE** R1 / NordicMouse

### Known limitations

- 8BitDo Ultimate 2C Wireless<br>
  The tested 2.4 GHz receiver provides no usable battery reading, so the indicator shows `--`.
- Sony DualShock 4, DualSense and DualSense Edge<br>
  In basic Bluetooth mode, the short reports carry no battery data.

## Bug Report

Is your device not showing up, or showing the wrong battery level? Let us know and we will try to add it:

1. Right-click the Wireless Battery icon and choose **Copy device report** while the device is **not charging**. Note the battery level the device or its own software shows, if you can.
2. Plug the device in to charge and choose **Copy device report** again.
3. Open a [bug report][device-report] and paste both reports with Ctrl+V, together with the brand and model.

[device-report]: https://github.com/cngksy/wireless-battery/issues/new?title=Device%20Support&body=Brand%20%2F%20model%3A%0A%0A%0AConnection%20%28USB%20receiver%20%2F%20Bluetooth%20%2F%20USB%20cable%29%3A%0A%0A%0ASoftware%20used%20%28if%20any%29%3A%0A%0A%0ABattery%20level%20shown%20by%20the%20device%20or%20its%20software%3A%0A%0A%0AReport%20while%20NOT%20charging%20%28right-click%20the%20battery%20indicator%20in%20the%20taskbar%20%3E%20Copy%20device%20report%2C%20wait%20for%20the%20%22Device%20report%20copied%20to%20clipboard%22%20notification%2C%20then%20paste%20here%20with%20Ctrl%2BV%29%3A%0A%0A%0AReport%20while%20charging%20%28plug%20in%20the%20device%2C%20right-click%20the%20battery%20indicator%20in%20the%20taskbar%20%3E%20Copy%20device%20report%2C%20wait%20for%20the%20%22Device%20report%20copied%20to%20clipboard%22%20notification%2C%20then%20paste%20here%20with%20Ctrl%2BV%29%3A%0A%0A%0A

Each report takes about 10 seconds. It contains only device IDs and the data your devices send on their own; no device paths, serial numbers or Bluetooth device names. Nothing is sent to your devices while the report is made. Opening an issue needs a free GitHub account.

## Local data and privacy

Battery readings, settings and error/layout logs are written to `%LOCALAPPDATA%\Wireless Battery`. Settings next to an older portable copy are moved there automatically on first run. The shared ZIP and the installer contain no personal settings or device reports.
Depending on your menu choice, the app can add or remove a Windows startup entry for the current user only. It uploads no data, downloads and installs an update only when you click the update action, and never changes device settings or firmware.
It uses GitHub's public API (api.github.com) to check this project's latest version. When you request an update, it also downloads the installer and checksums from this repository's release assets. No device, battery or personal information is sent.
Only local devices, the G HUB WebSocket at 127.0.0.1:9010 and the 127.0.0.1 GG HTTPS services listed in `coreProps.json` are read. Remote servers, proxies or redirects are not accepted for the GG address; GG's local self-signed certificate is allowed for that request only.
The EXE is built locally and is not digitally signed, so no antivirus can be guaranteed to stay silent. If Windows SmartScreen warns you, choose "More info → Run anyway".

## Source code and building

The complete corresponding source code is in this repository; every release also has a "Source code" archive. The main application is built with Rust and the x64 MSVC toolchain. The compatibility helper is built from the released 1.5.5 C# readers. The logo and icon sources are in the `assets` folder.

    cd rust
    cargo test --locked
    cargo build --release --locked
    .\build-compat.ps1

The installer is built with Inno Setup 6 from `rust/installer.iss`.

`--scan` prints the current device readings. `--languages` lists the built-in languages. `--demo` draws sample indicators without querying hardware.

### Publishing a release

Before publishing, scan the final `WirelessBattery-Setup.exe` and the `WirelessBattery.exe` from the portable ZIP with Microsoft Defender and submit both to VirusTotal. If a VirusTotal report already exists for the exact file, reuse it. Verify both report hashes against `SHA256.txt` and link the completed reports under **VirusTotal** in the release notes. Rebuilding or signing the files changes their hashes and requires scanning the final files again.

Use the versioned GitHub release page for scan links in the README bundled with the installer and portable ZIP. After scanning the final files, update both direct links and the What's new summary at the top of the repository README in a documentation-only commit. Keep the release tag on the commit used to build the scanned files.

## Contributors

Thanks to everyone who has contributed code, device reports, or hardware testing. [Wireless Battery contributors](https://github.com/cngksy/wireless-battery/graphs/contributors)

The [Rust implementation](rust/README.md) credits Ferloom's BatteryHub project and the original BatteryHub contributors. See the [device coverage comparison](rust/DEVICE-COVERAGE.md) for imported readers and remaining gaps.

## License and references

The application code is GPL-3.0-or-later. The full license is in the `LICENSE` file.
Protocol references:
- BatteryHub / Wireless Device Battery Monitor: https://github.com/krisgfx9/Wireless-Device-Battery-Monitor
- Logitech HID++ / Solaar: https://github.com/pwr-Solaar/Solaar
- Logitech PRO X2 SUPERSTRIKE battery reports on Windows: https://github.com/LukeLikesGit/logitech-battery-widget#how-it-reads-the-battery
- Sony controller input reports: https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c
- Windows system battery: https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-system_power_status
- Logitech G735 HID protocol and USB capture by erzhenin-alex: https://github.com/erzhenin-alex/Wireless-Device-Battery-Monitor/commit/6ff09641e99b68b647f034f2ed91cb6aac75c292
- HeadsetControl: https://github.com/Sapd/HeadsetControl
- 8BitDo Ultimate 2C receiver: https://github.com/ascendedent/8bitdo-Linux-Software/blob/main/spec/protocol.md
- 8BitDo Ultimate 2 Wireless battery protocol: https://github.com/MiguelSanzBr/8bitdo-ultimate2-linux/blob/main/docs/PROTOCOL.md
- 8BitDo gamepad input report: https://github.com/notjiccu/wireless-device-battery-monitor/blob/main/src/drivers/eightbitdo.cpp
- IPI PIAO feature report: https://github.com/ferloom/Wireless-Device-Battery-Monitor/blob/main/src/drivers/piao.rs and https://github.com/DillanCidral/Joule
- Windows peripheral battery property: https://learn.microsoft.com/en-us/windows/win32/properties/props-system-devices-batterylife
- Xbox battery fallback: https://learn.microsoft.com/en-us/uwp/api/windows.gaming.input.igamecontrollerbatteryinfo.trygetbatteryreport
- Razer BlackShark V3 Pro receiver protocol: https://github.com/openrazer/openrazer/issues/2838
- HyperX Cloud Alpha Wireless receiver protocol: https://github.com/FedeltaMedia/hyperx-cloud-alpha-battery
- HyperX Cloud Alpha 2 Wireless base station protocol: USB captures and hardware testing by azizen12 in [HaloBattery issue #26](https://github.com/HeyOkay/HaloBattery/issues/26) and the [protocol notes](https://github.com/HeyOkay/HaloBattery/blob/main/docs/protocols.md#hyperx-cloud-alpha-2).
- AULA F75 Max battery query: [F75 Max protocol catalog](https://github.com/tarikmanoar/aula-f75-max/blob/main/docs/packet-catalog.md#dongle-battery--experimental) and [aula-f75 Linux implementation](https://github.com/c0deJedi/aula-f75/blob/main/aula.py).
- ASUS ROG Harpe Ace Aim Lab Edition battery and receiver pairing protocol: [G-Helper](https://github.com/seerge/g-helper/tree/main/app/Peripherals) and [RIGStats battery protocol notes](https://github.com/dvalfrid/rigstats/blob/main/docs/control-architecture.md#battery).
- HyperX Cloud III Wireless battery protocol: https://lists.openwall.net/linux-kernel/2026/10/22/2247 and https://github.com/LennardKittner/HyperHeadset
- LogiBAT local G HUB messages: https://github.com/someweirdhuman/LogiBAT
- Microsoft documentation for Windows XInputGetBatteryInformation and SetupAPI.

The logo was created with the built-in image_gen tool. The source PNG, the multi-size ICO and the generation prompt are in the `assets` folder.
