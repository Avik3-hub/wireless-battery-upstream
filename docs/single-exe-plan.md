# Single-EXE plan (kill Compat)

**Goal for next release (2.1.3 or 2.2.0):** ship **one** real program — `WirelessBattery.exe` only (+ license). No sibling `WirelessBattery-Compat.exe`, no second process, no TEMP helper extract.

**Rejected:** embedding Compat and extracting to `%TEMP%` (or beside the EXE). That is still two programs and AV/SmartScreen-sensitive. User wants one normal app.

**Out of scope for this doc:** cutting a GitHub release, inventing VirusTotal hashes, or experimental “any byte = battery” parsers.

---

## 1. How it works today

### Poll loop (UI → readings)

1. Taskbar worker (`rust/src/taskbar.rs`) polls about every 60s, sooner on USB plug/unplug.
2. Each poll spawns a worker that calls `compatible::poll()` (then appends PC battery).
3. Results are merge/collapse’d for the strip + flyout (`collapse_duplicates`, remembered gray rows, preference keys).

### Native first (`device::poll_all_devices`)

`rust/src/device.rs` enumerates HID collections and runs the vendor driver chain (Razer / HyperX / Logitech HID++ / CompX / SteelSeries GG / PlayStation / Bluetooth / XInput / …). Drivers that get a live `%` claim the VID:PID so later drivers skip it.

### When Compat runs (`compatible::poll` → `run_legacy`)

Compat is **not** always on. It runs only if:

| Trigger | Meaning |
|--------|---------|
| **LEGACY_IDS gap** | Any ID in `LEGACY_IDS` is HID-present **and** no native reading has `hw == that id`, `connected`, and `percent >= 0` |
| **G HUB up** | TCP connect to `127.0.0.1:9010` succeeds (G HUB local API listening) |

Then Rust looks for **sibling** `WirelessBattery-Compat.exe` next to the main EXE, runs:

`WirelessBattery-Compat.exe --compat-scan <temp.json>`

(hidden process, up to ~18s), parses JSON into `DeviceStatus`, **merges** into native (prefer live / G HUB when useful), then **collapse_duplicates** (ATK Nearlink ↔ X1 SE, Nova 4 cable/dongle, Superlight 2 vs SUPERSTRIKE SKU rules, etc.).

Compat itself is the v1.5.5 C# reader tree (`legacy/`, built by `rust/build-compat.ps1`) with only a headless `--compat-scan` entry point injected.

```text
taskbar poll
    └─ compatible::poll()
           ├─ device::poll_all_devices()     ← native Rust drivers
           ├─ if LEGACY_IDS gap OR G HUB :9010
           │     └─ spawn WirelessBattery-Compat.exe --compat-scan
           │            └─ Batteries.Poll(Native.Scan())  (C#)
           ├─ merge(native, legacy)
           └─ collapse_duplicates()
```

### What Compat’s `Batteries.Poll` covers

| C# module | Role |
|-----------|------|
| `Razer.cs` | BlackShark V3 Pro `1532:0577` |
| `HyperX.cs` | Cloud Alpha / Alpha 2 / Cloud III (`098D`, `08BE`, `05B7`/`06B7`) |
| `Aula.cs` | AULA F75 Max `05AC:024F` |
| `AsusRog.cs` | Harpe Ace / Omni |
| `PlayStation.cs` | DS4 / DualSense family |
| `IpiPiao.cs` | `372E:1014`/`1015` |
| `EightBitDo.cs` | Ultimate 2 (`310B`) + Ultimate 2C (`310A`/`301A`/`301B`) |
| CompX catch-all in `Battery.cs` | Any `3554`/`373B` report-08 mouse (minus exclusions) — broader than Rust product tables |
| PRO X Wireless HID++ | Dedicated `046D:0ABA` path |
| `SteelSeries.cs` | Apex Pro TKL via GG HTTPS loopback |
| **`GHub.cs`** | WebSocket `ws://127.0.0.1:9010` `/devices/list` + `/battery/.../state` |
| `LogitechReceivers.cs` | Unifying / Bolt / Lightspeed slot HID++ (incl. `C54D`) |
| G305 / G735 dedicated | `C53F`, `0AD8` |
| `WindowsDevices.cs` | BT SetupAPI battery + XInput (+ WinRT helper) |

`LEGACY_IDS` in `compatible.rs` is the exact set that can **wake** Compat when native did not already fill that hw id (plus the always-on G HUB probe).

---

## 2. Inventory: Compat-only vs already native

Legend: **Native OK** = Rust driver exists for the main path; Compat is fallback only. **Compat-critical** = no (or incomplete) Rust path; behavior is lost if Compat dies without a port.

### Compat-critical (must port before Compat can die)

| Family | Why Compat still owns it | Evidence |
|--------|--------------------------|----------|
| **Logitech G HUB** | No Rust WebSocket client to `:9010`. Any time G HUB is running, Compat is spawned even if HID++ already works. | `g_hub_running()` + `legacy/GHub.cs`; grep shows no `9010` / GHub client under `rust/src/drivers/` |
| **HyperX Cloud III cable `03F0:06B7`** | Rust `hyperx_core` lists `05B7` / `0C9D` only; C# also reads cable PID `06B7` (same `0x66` protocol). | `DEVICE-COVERAGE.md`; no `06B7` in Rust drivers |
| **8BitDo Ultimate 2C** | Native `extended_csharp` has Ultimate **2** `310B` only. Ultimate **2C** listen path (`310A`/`301A`/`301B`, usage page 1 / usage 5) is C#-only. | `EightBitDo.cs` vs `extended_csharp.rs` |
| **Unknown CompX / ATK / VXE PIDs** | C# tries **any** eligible `3554`/`373B` vendor collection with report-08. Rust only reads **listed** products in `compx.rs` / `compx_extra.rs`. Untabled mice that C# would still probe need either table rows or a careful generic probe. | `Battery.IsVxeMouse` vs explicit `PRODUCTS` tables |

### Native OK (Compat is redundant fallback when native succeeds)

| Family | Native home | Notes |
|--------|-------------|--------|
| Razer BlackShark V3 Pro `0577`/`0576` | `blackshark_v3pro_pc` | Keep LEGACY_IDS until hardcore parity tests pass |
| HyperX Cloud Alpha `098D`, Alpha 2 `08BE`, Cloud III dongle `05B7` | `hyperx_legacy` / `extended_csharp` / `hyperx_core` | Cable `06B7` still gap (above) |
| AULA F75 Max `05AC:024F` | `extended_csharp` (+ other AULA drivers) | |
| ASUS Harpe `1A92` / Omni `1ACE` | `asus_mouse` / `rog_omni` | |
| SteelSeries Apex / GG + Arctis HID | `steelseries_gg` / `steelseries` | GG path already native |
| VXE R1 / ATK X1 SE known IDs (`F58A`/`F58C`, `1272`/`1273`, `10C9`/`1107`, F1 PRO `101B`/`1014`) | `compx` / `compx_extra` | Catch-all unknowns still Compat |
| Logitech HID++ receivers + many headsets (incl. G735, PRO X curves, Unifying/Bolt/`C54D`) | `logitech` + dedicated `logitech_*` | **G HUB overlay** still Compat; multi-row dedupe already in Rust `compatible` merge/collapse |
| G305 `C53F` | HID++ native + C# dedicated fallback | |
| PlayStation DualShock/DualSense | `playstation` | |
| Ipi / Piao `372E` | `piao` | |
| Windows Bluetooth / XInput | `bluetooth` / `xinput` | C# WindowsDevices largely overlapped |

### Packaging today (to remove after parity)

- Setup (`rust/installer.iss`): ships Compat beside main EXE.
- Portable ZIP practice: main EXE + Compat + license.
- CI (`windows-build.yml`): `cargo` then `build-compat.ps1`; uploads Compat artifact.
- Runtime: sibling path required for `run_legacy()`.

---

## 3. Phased port plan

Prefer **correct port**, not packers/embed. Suggested version: **2.2.0** if G HUB lands (milestone); **2.1.3** only if a smaller Compat-free slice ships without G HUB (unlikely to meet “nothing lost”).

### Phase A — Stop the always-on Compat trigger (G HUB)

1. Port `legacy/GHub.cs` to a Rust driver (WinHTTP or tiny WS client; loopback only, `json` subprotocol, same paths as C#).
2. Register readings with stable keys compatible with existing merge/collapse (`ghub:…`, G305/headset key aliases).
3. Remove `g_hub_running()` → Compat spawn; keep TCP probe only if useful for diagnostics.
4. **Test:** G HUB on/off; Superlight 2 + SUPERSTRIKE SKU rules; no duplicate rows; G HUB-only devices still appear.

### Phase B — Close known Compat-only HID gaps

1. Add Cloud III `06B7` to `hyperx_core` (same protocol as `05B7`).
2. Port Ultimate 2C listen reader (`EightBitDo.ReadUltimate2C`).
3. Decide CompX strategy: expand product tables from reports **or** a tightly scoped report-08 probe with the same exclusions as `IsCompxExcluded` (no byte-fishing).
4. Shrink `LEGACY_IDS` as each ID proves native parity in hardcore tests.

### Phase C — Retire Compat process

1. Delete `run_legacy()` sibling spawn; `compatible::poll` becomes native + in-process G HUB only (merge/collapse stay).
2. Stop shipping Compat: `installer.iss`, portable zip, CI artifact list, `build-compat.ps1` from release path (keep under `legacy/` for reference / optional offline compare builds).
3. Docs: README / `rust/README.md` / release checklist — single EXE (+ license); no Compat scan bullet.
4. Hardcore regression matrix (below) must be green before publish.

### Phase D — Hardcore test matrix (gate)

| Case | Pass criteria |
|------|----------------|
| Cold start, no Compat on disk | App starts; tray/flyout OK |
| `--scan` / `--demo` | No crash; demo paints |
| G HUB **off** | Logitech via HID++ only; no second process |
| G HUB **on** | Same devices, one row each; Superlight 2 ≠ SUPERSTRIKE |
| Barracuda (native Razer path) | Still reads without Compat |
| G435 (`0ACB`/`0ADF`) | Native reader only |
| ATK X1 SE / F1 PRO dual path | One row after collapse |
| Cloud III dongle + cable if available | `%` on `05B7`/`0C9D`/`06B7` |
| 8BitDo Ultimate 2 / 2C if available | Live `%` |
| Maintainer / reporter devices | No regression vs 2.1.2 with Compat |
| Process list during poll | **Only** `WirelessBattery.exe` (no Compat child) |
| Setup + portable package | One EXE + license; no Compat file |

Do **not** publish until Defender + real VirusTotal for the new single EXE (golden release rule). This plan does not invent VT.

---

## 4. Success criteria

- [x] One shipped EXE (`WirelessBattery.exe`) + license in Setup and portable ZIP (packaging in tree for 2.2.0)  
- [x] No `WirelessBattery-Compat.exe` on disk for users (CI/portable no longer build/ship it)  
- [x] No Compat child process; no TEMP helper EXE extract (`run_legacy` removed)  
- [x] G HUB path works in-process when G HUB is installed (`drivers/ghub.rs`)  
- [x] Parity ports: Cloud III `06B7`, Ultimate 2C, CompX catch-all + existing native LEGACY coverage  
- [x] `run_legacy` removed; former wake list kept only as a test comment  
- [ ] Hardcore matrix above signed off before next GitHub release  

---

## 5. Recommended first port targets (priority)

1. **G HUB WebSocket client (Rust)** — largest behavior + removes continuous Compat spawn whenever G HUB runs.  
2. **HyperX Cloud III `06B7`** — small, same protocol as existing `hyperx_core`.  
3. **8BitDo Ultimate 2C** — clear C# listen path, missing from `extended_csharp`.  
4. **CompX catch-all audit** — table gaps vs C# probe; port only with checksummed report-08 (no experimental parsers).

After (1)–(3), re-measure how often `legacy_needed` is still true on real machines; then finish Phase C.
