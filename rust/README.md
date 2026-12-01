# Wireless Battery

Wireless Battery draws battery levels next to the notification area or clock on each horizontal taskbar. Hover for device details. Left- or right-click the strip/tray icon to open the flyout: show or hide devices, choose displays under Settings, manage Windows startup, check for updates, copy a device report, or Exit. When the strip is hidden (Show on the taskbar off), a system tray icon remains so you can open the flyout. Hold the left button on a device, move it to another position, and release to save the order.

Charging readings and their lightning marks are green. A battery at 25% or below is red while discharging. Disconnected devices show their last reading in gray, including after a restart.

## Build and test on Windows

Use Rust 1.99 or later with the x64 MSVC toolchain and the Windows SDK. From the `rust` directory, run:

```powershell
cargo test --locked
cargo build --release --locked
.\build-compat.ps1
Start-Process .\target\release\wireless-battery.exe -ArgumentList '--demo'
```

`--demo` displays sample levels without querying devices. Launch without arguments to read connected devices. `--scan` prints readings in the terminal. `--languages` lists the built-in locale codes. The app selects a language from the Windows display locale and falls back to English.

The 21 languages are Chinese (Simplified and Traditional), Czech, Dutch, English, French, German, Hungarian, Indonesian, Italian, Japanese, Korean, Polish, Portuguese (Brazil), Romanian, Russian, Spanish, Swedish, Thai, Turkish, Ukrainian, and Vietnamese. See the locale files for the native language names.

## Contributors and sources

- [Wireless Battery contributors](https://github.com/cngksy/wireless-battery/graphs/contributors) maintain the application and its original Windows support. Device reporters and hardware testers help confirm compatibility.
- [Ferloom and the BatteryHub contributors](https://github.com/ferloom/Wireless-Device-Battery-Monitor/graphs/contributors) developed the Rust device readers, translations, and device protocol tests used here. The imported code is pinned to [e5ad2d92](https://github.com/ferloom/Wireless-Device-Battery-Monitor/tree/e5ad2d92ac3dfa75a3af7f95bbf589a40ca5b068).
- [Krisgfx9 and the original BatteryHub contributors](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/graphs/contributors) developed the C++ project that the upstream Rust readers are based on. Attribution for individual protocols is retained in the imported driver files.

The Rust source is distributed under [GPL-3.0-or-later](LICENSE). See [device coverage](DEVICE-COVERAGE.md) for tested paths and gaps.

Place the compiled C# compatibility helper alongside the Rust executable for released device paths that need it. The helper is built from the same C# readers as v1.5.5, with only a headless output entry point added. Rust uses its native drivers first and checks the helper for known hardware without a fresh reading or when G HUB is running. Build the optional installer with Inno Setup from `installer.iss`.
