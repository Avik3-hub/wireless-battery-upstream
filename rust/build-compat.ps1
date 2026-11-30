$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path $PSScriptRoot -Parent
$legacy = Join-Path $repoRoot 'legacy'
$buildScript = Join-Path $legacy 'build.ps1'
if (-not (Test-Path -LiteralPath $buildScript)) {
    throw "Legacy C# build script not found at $buildScript"
}
$target = Join-Path $PSScriptRoot 'target'
$scratch = Join-Path $target ('classic-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $scratch -Force | Out-Null
Copy-Item -Path (Join-Path $legacy '*') -Destination $scratch -Force
$assetsSrc = Join-Path $repoRoot 'assets'
$assetsDst = Join-Path $scratch 'assets'
New-Item -ItemType Directory -Path $assetsDst -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $assetsSrc 'WirelessBattery.ico') -Destination (Join-Path $assetsDst 'WirelessBattery.ico') -Force
$appPath = Join-Path $scratch 'App.cs'
$source = [IO.File]::ReadAllText($appPath)
$anchor = '  if(args.Contains("--scan"))'
if (-not $source.Contains($anchor)) { throw 'The released reader entry point was not found.' }
$entry = @'
  if(args.Length==2&&args[0]=="--compat-scan") {
   try {
    var readings=Batteries.Poll(Native.Scan());
    File.WriteAllText(args[1],new JavaScriptSerializer().Serialize(readings));
   }catch{Environment.ExitCode=1;}
   return;
  }
'@
[IO.File]::WriteAllText($appPath, $source.Replace($anchor, $entry + [Environment]::NewLine + $anchor))
Push-Location -LiteralPath $scratch
try {
    .\build.ps1
    $output = Join-Path $target 'release'
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    Copy-Item -LiteralPath 'WirelessBattery.exe' -Destination (Join-Path $output 'WirelessBattery-Compat.exe') -Force
} finally {
    Pop-Location
}
