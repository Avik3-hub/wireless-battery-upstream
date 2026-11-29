$ErrorActionPreference = 'Stop'
$sourceRevision = '9d18950df542a9cb8f9564564a6bd673099f5b3c'
$target = Join-Path $PSScriptRoot 'target'
$scratch = Join-Path $target ('classic-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $scratch -Force | Out-Null
$archive = Join-Path $scratch 'source.zip'
git -C (Split-Path $PSScriptRoot -Parent) archive --format=zip --output=$archive $sourceRevision
if ($LASTEXITCODE -ne 0) { throw 'Could not export the released C# source.' }
Expand-Archive -LiteralPath $archive -DestinationPath $scratch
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
