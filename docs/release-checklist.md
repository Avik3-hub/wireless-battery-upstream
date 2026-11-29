# Release checklist (Defender + VirusTotal)

Golden rule: **never cause unnecessary virus warnings.** Do not publish a GitHub release until every step below is done for the **final** Setup and Portable artifacts.

## 1. Build Setup + Portable

Produce the release binaries you will actually upload (do not rescan an intermediate build, then rebuild):

- `WirelessBattery-Setup.exe`
- `WirelessBattery-portable.zip` (scan the portable `WirelessBattery.exe` inside, matching README / release notes)
- `SHA256.txt` (or regenerate hashes for those final files)

Rebuilds change hashes — treat a new binary as a new release candidate and restart scans.

## 2. Windows Defender scan (required)

Update definitions, then custom-scan each final file. Prefer **MpCmdRun** (works on this machine):

```powershell
$Mp = "${env:ProgramFiles}\Windows Defender\MpCmdRun.exe"
& $Mp -SignatureUpdate

$Artifacts = @(
  '.\WirelessBattery-Setup.exe',
  '.\WirelessBattery.exe'   # portable payload; adjust path if still inside the ZIP extract folder
)

foreach ($f in $Artifacts) {
  if (-not (Test-Path $f)) { throw "Missing: $f" }
  Write-Host "Scanning $f ..."
  & $Mp -Scan -ScanType 3 -File (Resolve-Path $f).Path
  if ($LASTEXITCODE -ne 0) { throw "Defender flagged or failed: $f (exit $LASTEXITCODE)" }
}

Get-MpThreatDetection | Sort-Object InitialDetectionTime -Descending | Select-Object -First 20
Get-FileHash $Artifacts -Algorithm SHA256
```

Equivalent PowerShell Defender cmdlets (also available on this machine):

```powershell
Start-MpScan -ScanType CustomScan -ScanPath (Resolve-Path '.\WirelessBattery-Setup.exe').Path
Start-MpScan -ScanType CustomScan -ScanPath (Resolve-Path '.\WirelessBattery.exe').Path
Get-MpThreatDetection | Sort-Object InitialDetectionTime -Descending | Select-Object -First 20
```

**Do not ship if Defender flags.** Investigate (false positive vs real issue) before any release. Fix packaging or wait for definition updates; do not “release anyway.”

Optional: also scan the portable ZIP and any bundled compatibility helper included in the release package.

## 3. VirusTotal (required)

1. Upload **Setup** and **Portable** EXEs (or the exact files linked in notes) at https://www.virustotal.com/
2. Wait for the analysis to finish.
3. If a report already exists for the **exact** SHA-256, reuse that report URL.
4. Record for each file:
   - VirusTotal GUI link (`https://www.virustotal.com/gui/file/<sha256>`)
   - SHA-256 (must match `SHA256.txt` / `Get-FileHash`)

## 4. Update release notes AND README

Match the existing style (see `.github/release-v2.0.0.md` and the README VirusTotal bullets):

**Release notes** — Verification section, for example:

```markdown
## Verification

- Microsoft Defender: no threats found in the final app, compatibility helper, installer or portable ZIP.
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/<setup-sha256>)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/<portable-sha256>)
- Exact SHA-256 values are included in `SHA256.txt`.
```

**README** — keep the top download block links in sync:

```markdown
- **Wireless Battery - Setup:** [VirusTotal report](https://www.virustotal.com/gui/file/<setup-sha256>)
- **Wireless Battery - Portable:** [VirusTotal report](https://www.virustotal.com/gui/file/<portable-sha256>)
```

Use a documentation-only commit for README / notes hash updates when the release tag must stay on the build commit (see README “Publishing a release”).

## 5. Only then publish

- Publish the GitHub release with the scanned assets and notes that already contain VT links.
- Do not invent CI VirusTotal uploads or API secrets for this gate unless already configured; **local Defender + manual VT + README/notes** is the required bar.
- Avoid AV-bait packaging (unsigned weird packers/crypters). Stick to the project’s normal Inno Setup / release EXE flow. Code signing is optional and already noted as not yet done for the installer — do not invent a heavy signing pipeline unless the user asks.

## Quick gate

| Gate | Pass condition |
|------|----------------|
| Defender | Exit code 0 on custom file scans; no new threats in `Get-MpThreatDetection` for these artifacts |
| VirusTotal | Reports exist for exact Setup + Portable hashes |
| Docs | VT links + hashes in release notes **and** README |
| Publish | Only after the three rows above |
