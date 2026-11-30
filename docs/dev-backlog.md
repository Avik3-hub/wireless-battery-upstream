# Dev backlog / notes (living)

Use this while developing. Update when scanning links (OP + **all** comments) or landing fixes.  
Reply copy-paste text lives in `device-support-replies-pending.md`.  
**Release:** user asked to ship **v2.1.2** (Defender + real SHA-256; VirusTotal left to maintainer).

---

## Process reminders

- Links: read **entire** thread (comments/replies/images/reports), not just OP.
- **Note + fix** both — notes help development; fixes ship the product.
- No experimental “any byte 1..=100 = battery” parsers.
- No fake VirusTotal hashes; no release without Defender + real VT.

---

## Full thread audit 2026-12-01

Sources this pass: all **OPEN** GH (#18–#22) full bodies; closed #13/#14/#17/#10/#9 comments; Reddit **r/windowsapps** `1y1hpy3` (OP + nested replies incl. Own_Attorney / itsadmiral / wasr_33); Donanım Arşivi forum (xFxem + furkangorur); Mrtenbelovv DM from chat.  
**Partial:** r/coolgithubprojects + r/CodingTR — live re-fetch 403/blank this pass (earlier: NULLKOMMA_0 / transparency). Confirm no new comments before release replies.

### GitHub — open (0 comments each)

| Who | Ask (quote) | Status |
|-----|-------------|--------|
| **#18** Josh-Twist | AULA F108ProV2C sticky **80%** hub closed; correct with hub.aulacn.com; dongle `0C45:FEFC`, cable `38A6:273A` | **need data** — paired hub reports; draft ready, **not posted** |
| **#19** Levandowsci | “razer barracuda 2.4g only”; `1532:0535`/`0536` | **fixed local** — reply after release |
| **#20** sqwi-ty | G435 LIGHTSPEED `046d:0acb` | **fixed local** — reply after release |
| **#21** NoahBK | ATK F1 PRO dual rows (`373B:101B` + mouse) | **fixed local** — reply after release |
| **#22** theuz14 | Baseus AeQur GH02 `10D6:4802` | **need data** — draft ready, **not posted** |

### GitHub — closed (recent)

| Who | Ask (quote) | Status |
|-----|-------------|--------|
| **#13** vuongbrian59-wq | In-app update error → manual GH DL; headphones OK | SHA **fixed local**; optional thanks **not posted** |
| **#14** Piro771 | Aerox “shows **90%**, but actually **85%**” | Fix in 2.1.0+; **verify nudge not posted** |
| **#17** sush1trxsh | Nova4 + MageGee → “Everything is working perfectly” | **already replied** — done |
| **#10** mozgdeepblue-Maximus | Attack Shark + K230 works | **already replied** — done |
| **#9** theoxygenn | “and charge icon pls”; Fuxi-H3 `040B:0897` | charge/Fuxi **skipped gap** if still wanted |

### Reddit r/windowsapps (`…/comments/1y1hpy3/`)

| Who | Ask (quote) | Status |
|-----|-------------|--------|
| lolloberga | monitor 2 only | **already replied** (1.4.13 Show on display) |
| **itsadmiral** | HyperX OK; “detecting **multiple mouse**” (PRO X 2 / SUPERSTRIKE / SUPERLIGHT 2 @ ~87%); Exit/Task Manager via maintainer recall + redesign | multi-mouse + Exit **fixed local**; replies after release |
| NagiSage | 1.5 lost devices; then Trojan → uninstalled | **skipped gap** — no AV/VT follow-up |
| **Own_Attorney8697** | H510 PRO + **King Ultra** (dock); report Detected (none) `040B:0897` / `320F:226F` / `320F:5000` | **need fix/blocked**; King Ultra under-tracked; POST NOW unfinished |
| **ServeNo3137** | same H510 + **M913** dongle | **verify** path; draft **not posted** *(not Orbital)* |
| Representative_Fan87 | Model O 2 PRO `258A:2035` | **already replied** — wait |
| Zealousideal_Pear964 | DeathAdder V3 Hyperspeed | **already replied** — wait |
| Valuable-Ad5506 | Vaxee E1 4K + Keychron K8 Pro report | **need data** follow-up **not posted** |
| MelodicMycologist484 | strip white on light Windows → want black | auto contrast **fixed local** — after release |
| **wasr_33** | Refresh closes flyout; **Orbital V2** `1915:080B`; QK80 in HID | Refresh **fixed local**; Orbital blocked; QK80 **skipped**; draft **not posted** |

### Reddit DM / forum

| Who | Ask | Status |
|-----|-----|--------|
| Mrtenbelovv | G435 + Keychron Link `3434:D030` | G435 fixed local; Link limited; **DM not replied** |
| Forum xFxem | Defender; G930 dongle; tray %; Claws BT | **already replied** TR — wait |
| Forum furkangorur | Basilisk X / MX Keys | **already replied** TR — wait |

### PREVIOUSLY SKIPPED

1. **#18 / #22** POST NOW drafts never posted on GitHub  
2. **#14** Aerox verify nudge on 2.1.1 never posted  
3. **Valuable-Ad5506** E1+Keychron follow-up never posted after report  
4. **wasr_33** mislabeled as ServeNo3137; Orbital/Refresh reply never posted  
5. **Own_Attorney King Ultra** under-named (only H510 tracked)  
6. **ServeNo3137 M913** verify reply never posted  
7. **NagiSage Trojan/AV** — no reassurance after uninstall  
8. **Mrtenbelovv DM** never answered  
9. **#13** optional thanks never posted  
10. **QK80 MK2** in wasr_33 report never inventoried  
11. **coolgithub / CodingTR** live re-scan blocked this pass  
12. Exit public text thin — mainly multi-mouse on itsadmiral; Exit from maintainer + redesign  

---

## Local WIP (unreleased 2.1.2) — done in tree

| Item | Notes |
|------|--------|
| Light mode (flyout/chart/toast) | Settings → Light mode; mint chrome → bold black on light |
| Auto strip contrast | Dark taskbar → white glyphs; light → black |
| Flyout/header brand icon | `WirelessBattery.ico` via `app_icon::draw` (not mint bolt) |
| EXE/tray/installer icon | Same ico resource |
| Footer overlap | Width from footer_need; clip labels |
| Refresh keep-open | `Action::Refresh` in keep_open |
| Settings → Exit | Quits app (tray+strips); no Task Manager |
| Chart light mode | Dark series/% text; Day/Week/Month vertically centered |
| SHA256 updater | Accepts hash-first and file-first; scripts write sha256sum order |
| #20 G435 `046D:0ACB` | First-discovery despite audio gate |
| #19 Barracuda `0535`/`0536` | Strict YS-Tech GET path |
| #21 ATK F1 PRO duplicate | Dongle/cable collapse |
| itsadmiral Superlight 2 multi-row | Dual-path dedupe only (same `logi:unit:` / G HUB+HID+BT same model). Compat no longer hardcodes C54D as SUPERSTRIKE. SUPERSTRIKE SKU never renamed to Superlight. |

---

## Open GitHub (public)

| # | Who | Ask (incl. comments) | Status |
|---|-----|----------------------|--------|
| 18 | Josh-Twist | AULA F108ProV2C sticky 80% when hub closed; cable `38A6:273A` | Need hub-open vs hub-closed Copy device reports; cannot invent reject-80 |
| 19 | Levandowsci | Barracuda 2.4G | Fixed in tree — reply after release |
| 20 | sqwi-ty | G435 LIGHTSPEED | Fixed in tree — reply after release |
| 21 | NoahBK | ATK F1 PRO dual tray rows | Fixed in tree — reply after release |
| 22 | theuz14 | Baseus AeQur GH02 `10D6:4802` | Need capture / protocol; draft ready |
| 13 closed | vuongbrian59-wq | BlackShark OK after manual DL; in-app update SHA error | SHA fixed in tree; optional thanks after release |
| 14 closed | Piro771 | Aerox 90% vs 85% | Fix in 2.1.0+; nudge verify on 2.1.1 |

---

## Reddit / forum (scan comments too)

| Who | Asks found | Status |
|-----|------------|--------|
| MelodicMycologist484 | Strip white on light Windows taskbar | Auto contrast in tree — reply after release |
| itsadmiral | (1) headphones OK (2) one **PRO X SUPERLIGHT 2** as three names @ same % (3) Exit | Exit + same-instance dedupe **fixed local** (no SUPERSTRIKE↔Superlight SKU merge) |
| **wasr_33** | Refresh closes flyout; Orbital V2 `1915:080B` | Refresh keep-open done; Orbital need capture; reply not posted |
| ServeNo3137 | H510 (shared) + M913 dongle | Verify M913; reply not posted |
| Own_Attorney8697 | H510 PRO + **King Ultra** report | Need protocol; reply not posted |
| Representative_Fan87 | Model O 2 PRO | Already replied need capture — wait |
| Zealousideal_Pear964 | DeathAdder V3 HS | Already replied verify — wait |
| Valuable-Ad5506 | Vaxee E1 4K + Keychron K8 Pro | Need follow-up after report — not posted |
| Mrtenbelovv DM | G435 + Keychron Link | G435 fixed in tree; Link limited; DM not replied |
| Forum xFxem | G930 / Claws / tray % | TR reply already posted |
| Forum furkangorur | Basilisk X / MX Keys | TR reply already posted |

---

## Blocked / cannot invent

- AULA sticky 80 vs real 80 — indistinguishable without paired reports  
- Orbital / Model O `2035` / Vaxee E1 / H510+King Ultra / Baseus — no safe frame  
- Synapse process scraping — no (AV); use HID  
- ~~Logitech multi-mouse~~ — same-unit / same-model dual-path collapse in tree; SUPERSTRIKE and Superlight stay distinct SKUs

---

## Release gate (when user says go)

1. All critical fixes in (incl. multi-mouse if landed)  
2. Setup + Portable + `scripts/write-sha256-manifest.ps1` + verify  
3. Defender clean  
4. Real VT links in `release-v2.1.2.md` + README  
5. Tag + publish → post FIXED / need-data replies from pending.md  

Local note: branch may be ahead with WIP commits; artifacts may exist under `rust/target/release/` — rebuild after new fixes before any future publish.
