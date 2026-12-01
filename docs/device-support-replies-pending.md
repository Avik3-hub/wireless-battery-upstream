# Device-support replies

Voice: Dear @user → thanks → status → what we need / what to do → Have fun.

---

## POST AFTER RELEASE — Exit missing (Task Manager) — generic / itsadmiral

Dear u/…,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable. Exit was missing after the flyout redesign. In the new build: open the battery strip/tray icon → **Settings** → **Exit** at the bottom. That quits cleanly (tray + strips), no Task Manager needed—please **Check for updates**.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST AFTER RELEASE — Reddit u/itsadmiral (multi mouse + Exit) — FIXED

Dear u/itsadmiral,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

**Exit:** Settings now includes **Exit** so you can quit Wireless Battery without Task Manager—please **Check for updates** for **2.1.2**.

**Multiple mice:** Your PRO X SUPERLIGHT 2 was showing more than once via G HUB / receiver / Bluetooth dual paths. Those same-instance rows now collapse to one tray entry (real PRO X2 SUPERSTRIKE owners still keep the SUPERSTRIKE name). HyperX stays separate.

Could you update through **Check for updates** and confirm you only see one mouse row next to the HyperX headset?

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST AFTER RELEASE — Reddit u/MelodicMycologist484 (strip on light taskbar)

Dear u/MelodicMycologist484,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable. You’re right that Settings → Light mode only themes the flyout/chart, not the strip. Strip icons/text now follow the taskbar automatically: white on a dark taskbar, black on a light one.

Could you update through **Check for updates** (or install the latest release) and confirm the strip is readable next to the clock on your light taskbar? If anything still washes out, a screenshot helps.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---


**FIXED (#19 #20 #21):** post only after the GitHub release that ships those commits is live. Then say Check for updates.
**NEED DATA / VERIFY / BLOCKED:** can post now on current 2.1.1.
**Do not invent VirusTotal hashes here.**

---

## POST AFTER RELEASE — GitHub #20 @sqwi-ty (G435 LIGHTSPEED) — FIXED

Dear [@sqwi-ty](https://github.com/sqwi-ty),

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable. Wireless Battery now allows a one-time first discovery read on the G435 LIGHTSPEED path (`046D:0ACB`) even when the audio gate briefly looks busy, so the headset can appear in the tray (later polls still refuse to cut live audio).

Could you update through **Check for updates** (or install the latest release) and test again while unplugged and charging? Please tell us whether the percentage, charging state and disconnect behavior are correct.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST AFTER RELEASE — GitHub #19 @Levandowsci (Barracuda 2.4G) — FIXED

Dear [@Levandowsci](https://github.com/Levandowsci),

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable. Wireless Battery now reads your Barracuda 2.4 GHz receiver on `1532:0536` (with companion `0535`) using the same strict remote-mode + battery GET validation as the other Barracuda X paths.

Could you update through **Check for updates** and test again while unplugged and charging? Please tell us whether the percentage, charging state and disconnect behavior are correct. If it still fails, a fresh **Copy device report** will help.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST AFTER RELEASE — GitHub #21 @NoahBK (ATK F1 PRO duplicate) — FIXED

Dear [@NoahBK](https://github.com/NoahBK),

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable. The ATK F1 PRO 2.4 GHz dongle and the cable identity are now collapsed to one tray entry, so the receiver should no longer appear as a second “ATK Mouse 8K • USB HID” battery device.

Could you update through **Check for updates** and confirm you only see one ATK mouse line while on the receiver?

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — GitHub #18 @Josh-Twist (AULA F108ProV2C) — NEED CAPTURE

Dear [@Josh-Twist](https://github.com/Josh-Twist),

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

We can name the FEFC dongle correctly, but we **cannot** safely fix the sticky **80%** yet. When the web hub is closed, the HID reports we have look the same as a real 80%, so inventing a filter would guess wrong on other AULA boards. The cable path in your report also has no battery frames we can decode.

To finish this we need two **Copy device report** pastes from Wireless Battery (right-click the tray battery → Copy device report), ideally with full HID listen if the app offers it:

1. Hub **closed**, stuck at 80%.
2. Hub **open** at [hub.aulacn.com](https://hub.aulacn.com) showing the **real** percentage (unplugged, then again while charging if you can).

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — GitHub #22 @theuz14 (Baseus AeQur GH02) — NEED CAPTURE

Dear [@theuz14](https://github.com/theuz14),

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

Baseus AeQur GH02 (`10D6:4802`) is not on a known battery protocol in Wireless Battery yet, so we cannot invent a reader from the product id alone. Please send a **Copy device report** while the headset is on (unplugged), and if any Baseus / vendor app shows a %, another report while that app shows the level. Charging vs not charging helps too.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — GitHub #14 @Piro771 (Aerox verify nudge)

Dear [@Piro771](https://github.com/Piro771),

Thank you again for the Aerox screenshot and the 90% vs 85% catch. That percentage fix shipped in **2.1.0+** and is in the current **2.1.2** release.

Could you update through **Check for updates** (or install the latest release) and confirm the tray % now matches SteelSeries GG while unplugged and charging? If it still drifts, a fresh **Copy device report** plus the GG % next to it helps.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit u/wasr_33 (Refresh + Orbital V2 + QK80) — MIXED

Dear u/wasr_33,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

**Refresh:** the flyout no longer closes when you tap Refresh—please **Check for updates** for **2.1.2** and try again.

**Orbital V2** (`1915:080B`): not supported yet—no documented battery frame, only the product id. Please send **Copy device report** on 2.4 GHz unplugged and charging, and the % from Orbital software if it shows one.

**Keychron QK80** (in your HID list): also not on a known battery path yet. A separate Copy device report while QK80 is the focus (and Keychron software % if any) helps us inventory it properly.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit u/Own_Attorney8697 (H510 PRO + King Ultra) — NEED CAPTURE

Dear u/Own_Attorney8697,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

We see your **H510-PRO** / `040B:0897` and dock ids `320F:226F` / `320F:5000` (**King Ultra**) with Detected (none). We do not have a safe battery decode for those yet and will not invent one.

Please send fresh **Copy device report** pastes while Redragon / King Ultra software shows a real %, unplugged and charging if possible (headset and dock called out separately if both appear). That is what we need to finish support.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit u/ServeNo3137 (H510 + M913) — VERIFY / NEED CAPTURE

Dear u/ServeNo3137,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

**M913** should already hit our Areson / CompX-family path—please retest on the current release and Refresh. If it is still wrong, paste **Copy device report** unplugged/charging with Redragon’s %.

**H510** is still blocked without a capture-backed frame (same ask as above if it stays missing).

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit u/NagiSage (Trojan / AV scare) — REASSURANCE

Dear u/NagiSage,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

Sorry the Trojan warning scared you off. Wireless Battery is open source; each GitHub release publishes Microsoft Defender results and the exact Setup/Portable SHA-256 values in `SHA256.txt` (VirusTotal links are added as soon as the maintainer uploads those exact files). False positives on new unsigned builds happen; please trust the release SHA-256 / VT reports rather than a random AV popup alone. If you reinstall and devices are still missing, send a **Copy device report** and we will dig in.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit Orbital V2 (legacy placeholder — prefer wasr_33 draft above)

Dear u/wasr_33,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

Orbital V2 (`1915:080B`) is not supported yet because we do not have a documented battery frame for that receiver—only the product id. We will not ship a guessy reader.

Please reply with a Wireless Battery **Copy device report** (tray → Copy device report) while the mouse is on 2.4 GHz, unplugged, and again while charging if possible. If Orbital software shows a %, note that % next to each paste.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit Glorious Model O 2 PRO 4K/8K — NEED CAPTURE

Dear u/…,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

`258A:2035` is not confirmed on our SinoWealth battery feature path with a real hardware answer, so we have not enabled it (a PID-only guess would be unreliable).

Please send **Copy device report** on 2.4 GHz unplugged and charging, and tell us the % shown by Glorious Core / the mouse software at the same time.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit u/Valuable-Ad5506 (Vaxee E1 4K + Keychron K8 Pro) — NEED CAPTURE

Dear u/Valuable-Ad5506,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

**Vaxee E1** (`3057:2001`): we still do not have a strict, documented battery frame. We will not scan for “any byte between 1 and 100”—that produces random percentages. Please send **Copy device report** unplugged and charging on 2.4 GHz, plus the % from Vaxee / vendor software if it shows one.

**Keychron K8 Pro:** many boards stay silent for battery over 2.4 GHz on stock firmware. A separate Copy device report for the receiver while Keychron software (or the OS) shows a % tells us whether we can extend the existing path.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit Vaxee E1 4K — NEED CAPTURE (legacy placeholder — prefer Valuable-Ad5506)

Dear u/…,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

We do not have a strict, documented battery frame for Vaxee E1 (`3057:2001`). We will not scan for “any byte between 1 and 100”—that produces random percentages.

Please send **Copy device report** unplugged and charging on 2.4 GHz, plus the % from Vaxee / vendor software if it shows one. A USB capture while the official app reads battery is even better if you can share one.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit Keychron K8 Pro / Link — NEED CAPTURE / LIMITS

Dear u/…,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

Keychron already has a probe path; many boards stay silent for battery over 2.4 GHz on stock firmware, and Link is often Bluetooth-oriented for level reporting.

Please send **Copy device report** for the K8 Pro receiver (`3434:0280`) and for Link (`3434:D030`) separately, each while Keychron’s own software (or OS) shows a %, unplugged and charging if possible. That tells us whether we can extend the existing path or whether the radio simply never reports %.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit Redragon H510-PRO (+ 320F) — NEED CAPTURE

Dear u/…,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

We do not have a solid battery protocol for `040B:0897` / `320F:226F`/`5000` beyond the request, so it stays unsupported for now.

Please send **Copy device report** unplugged and charging, and the % from Redragon / vendor software. A capture while that software reads battery helps most.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit Redragon Impact Elite M913 — VERIFY

Dear u/…,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

M913 should already be covered by our existing Areson / CompX-family path (`25A7:FA07` / `FA08` / `FA4A`). Please try the current Wireless Battery release, use **Refresh devices**, and send a **Copy device report** if it is still missing or wrong (unplugged and charging), with the % from Redragon software.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Reddit DeathAdder V3 Hyperspeed — VERIFY

Dear u/…,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

DeathAdder V3 Hyperspeed should use our existing Razer HyperSpeed HID path (we read the device over HID, not by scraping Synapse). Please test on the current release with Synapse closed if the tray stays empty, then **Copy device report** unplugged and charging, and note Synapse’s % if it differs.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Forum xFxem (G930 / Claws / tray %) — VERIFY

Dear xFxem,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

G930 / Claws should already hit existing Logitech / related paths. Please retest on the current Wireless Battery build, **Refresh devices**, and if the tray % is still wrong paste **Copy device report** (unplugged + charging) and what G HUB / the headset shows at the same time.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST NOW — Forum furkangorur (Basilisk X HyperSpeed / MX Keys) — VERIFY

Dear furkangorur,

Thank you for sharing the report and helping us improve the application. Your feedback helps us make device support more dependable.

Basilisk X HyperSpeed and MX Keys should already use our Razer / Logitech paths. Please retest on the current release (Synapse / Logi Options+ closed if the device does not appear), then send **Copy device report** for each device unplugged and charging, with the % from the vendor app.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## Reddit DM Mrtenbelovv — reply (G435 confirmed; Keychron pending)

Dear u/Mrtenbelovv,

Great to hear the G435 showed up on **2.1.2**, and thanks for the follow-up that the real charge appeared after a short while. The first read on that dongle can briefly look empty while the radio wakes; later polls settle on the real %. If **0%** sticks for more than a couple of minutes again, another **Copy device report** at that moment would help.

Whenever you try the keyboard on **Keychron Link** (`3434:D030`), please send **Copy device report** while Link / Keychron software shows a battery % (if it does). Stock Link setups often only expose battery over Bluetooth, so that report tells us what is left on the USB path.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## POST AFTER NEXT RELEASE — GitHub #12 @pikikaki777 (PRO X 2, OP1w charge, language)

Dear [@pikikaki777](https://github.com/pikikaki777),

Thank you for the 2.1.2 report and for confirming the OP1w 4k reads while it is wireless.

**PRO X 2 LIGHTSPEED:** the receiver row and the G HUB row were the same headset (`046D:0AF7`). They now collapse to one tray line. Please **Check for updates** for **2.1.3** and confirm you only see one headset at 79% (or whatever G HUB shows).

**OP1w 4k while charging:** on the cable the mouse shows up as its own USB device (`3367:1984`) and the receiver reports the radio asleep, which is why the tray said off. **2.1.3** reads the same battery command on that cable device and shows it as charging. Please **Check for updates** and confirm the percent (and the charging mark) while it is plugged in.

**Language:** the app follows your Windows language by default (Automatic). Settings → **Language** is a side list like **Show widget on**, so you can pick English or another pack. The chart, setup wizard, and the other lines that were still English are translated in every pack. Please **Check for updates** for **2.1.3** and tell us if any line is still in the wrong language.

Please don't hesitate to write to us again—if anything comes up, we're only a message away. Have fun!

---

## Snapshot (audit 2026-12-01 evening — forums re-read)

| Who | Status | When to post |
|-----|--------|--------------|
| #12 PRO X 2 duplicate, OP1w cable charge, Language setting | **fixed in tree**, not released | post the draft above **after** the next release |
| #21 NoahBK | user confirmed, closed | **do not re-post** |
| #20 #19 #18 #22 #14 | replies already on GitHub | **do not re-post** until they answer |
| itsadmiral / Melodic / wasr_33 / Valuable-Ad5506 | 2.1.2 replies **are on Reddit** (~18h) | **do not re-post** |
| ServeNo3137 | 2.0.0 PT verify reply is up | short 2.1.2 nudge still optional |
| lolloberga | confirmed earbuds + no double kbm | **done** |
| NagiSage | older AV replies are up; they were on krisgfx’s app | 2.1.2 nudge optional |
| Own_Attorney8697 | image report; need-data paste not seen as a new reply | still optional |
| CodingTR Impressive-Cry2839 | praise + signing wish | no device ask |
| NULLKOMMA_0 | no new comment | **do not re-post** |
| Forum xFxem / furkangorur | no new posts | **do not re-post** |

---

## Snapshot (audit 2026-12-01 — v2.1.2 published)

| Who | Status | When to post |
|-----|--------|--------------|
| #20 G435 | **posted** on GitHub after v2.1.2 | done |
| #19 Barracuda | **posted** on GitHub after v2.1.2 | done |
| #21 ATK F1 PRO | **posted** on GitHub after v2.1.2 | done |
| #18 AULA | **posted** need-data ask | done |
| #22 Baseus GH02 | **posted** need-data ask | done |
| #14 Aerox | **posted** verify nudge | done |
| itsadmiral Superlight 2 aliases + Exit | fixed in 2.1.2 | **Reddit not posted** (browser logged out) — paste under comment `19teu1yddwywz` |
| MelodicMycologist strip auto | fixed in 2.1.2 | **Reddit not posted** — paste under `19teyksmvpark` |
| wasr_33 Refresh + Orbital + QK80 | refresh fixed; Orbital need data | **Reddit not posted** — paste under `19tfntogb7mpx` |
| Own_Attorney8697 H510/King Ultra | need capture | **Reddit not posted** — paste under `19t916qtfh5mq` |
| ServeNo3137 H510/M913 | verify / need data | **Reddit not posted** — paste under `19t9oa2tbh6f5` |
| NagiSage Trojan/AV | reassurance | **Reddit not posted** — paste under `19t8nauq9klaa` |
| Valuable-Ad5506 Vaxee/Keychron | need capture | **Reddit not posted** — paste under `19tf2m2g5r5j9` |
| Mrtenbelovv DM | G435 **confirmed** (brief 0% then OK); Keychron keyboard later | paste the updated DM draft when you reply |
| Model O / DA V3 Reddit | already replied on thread | **do not re-post** |
| Forum xFxem / furkangorur | already replied in Turkish | **do not re-post** |
| #17 Nova4 etc. closed happy | done | — |
