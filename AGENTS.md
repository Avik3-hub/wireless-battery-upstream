# Agent guidance

## Golden release rule (mandatory)

Never cause unnecessary virus warnings. Before every public release:

1. Scan the final Setup and Portable artifacts with Windows Defender (must be clean).
2. Submit both EXEs to VirusTotal and wait for finished reports.
3. **VT hard bar (each file):** no Trojan or named malware-family labels (generic labels such as `Malware/Win.Generic.*`, `BehavesLike.*.ObfuscatedPoly*`, bare `Unsafe`/`Malicious`/ML scores are accepted by owner decision 2026-12-02; they count toward the total); **≤ 5** vendor detections (target like v2.1.2, never like withdrawn v2.1.3’s 8/69 Trojan heuristics). Fail → do not publish / withdraw if already up.
4. Put VT report links and SHA-256 into the release notes **and** the README.
5. Only then publish the GitHub release.

Do not invent fake VT hashes for unreleased builds. Do not cut a release unless the user asked **and** the VT bar passed.  
Do **not** ship or spawn `WirelessBattery-Compat.exe` (retired in 2.2.0 — native G HUB + HID ports). Never embed Compat in Setup.

Persistent Cursor rule: `.cursor/rules/golden-release-antivirus.mdc`  
Full checklist and exact Defender commands: `docs/release-checklist.md`
