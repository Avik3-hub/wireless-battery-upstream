#define VersionFile FileOpen(AddBackslash(SourcePath) + "VERSION")
#define Version Trim(FileRead(VersionFile))
#expr FileClose(VersionFile)

[Setup]
AppId={{D6195BA7-D34B-43F4-96B7-A0E34ED9AEBB}
AppName=Wireless Battery
AppVersion={#Version}
AppVerName=Wireless Battery {#Version}
AppPublisher=Wireless Battery
AppPublisherURL=https://github.com/cngksy/wireless-battery
AppSupportURL=https://github.com/cngksy/wireless-battery/issues
AppUpdatesURL=https://github.com/cngksy/wireless-battery/releases
VersionInfoVersion={#Version}.0
VersionInfoProductVersion={#Version}
VersionInfoCompany=Wireless Battery
VersionInfoDescription=Wireless Battery Setup
VersionInfoProductName=Wireless Battery
VersionInfoCopyright=GPL-3.0-or-later
VersionInfoOriginalFileName=WirelessBattery-Setup.exe
VersionInfoTextVersion={#Version}
DefaultDirName={localappdata}\Programs\Wireless Battery
DefaultGroupName=Wireless Battery
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=target\release
OutputBaseFilename=WirelessBattery-Setup
SetupIconFile=res\WirelessBattery.ico
UninstallDisplayIcon={app}\WirelessBattery.exe
UninstallDisplayName=Wireless Battery
CloseApplications=no
RestartApplications=no
; Uncompressed payload: avoids LZMA “ObfuscatedPoly” heuristics that flag solid/compressed Inno stubs.
; Do not enable SignedUninstaller without a real SignTool / code-signing certificate (Inno aborts otherwise).
Compression=none
SolidCompression=no
Encryption=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[Files]
; Pack only the main EXE in Setup. Embedding WirelessBattery-Compat.exe beside it inside the
; Inno stub pushed VirusTotal Trojan heuristics (Avira/WithSecure) above the project bar.
; Portable ZIP still ships Compat; existing installs keep any already-present Compat on upgrade.
Source: "target\release\wireless-battery.exe"; DestDir: "{app}"; DestName: "WirelessBattery.exe"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Wireless Battery"; Filename: "{app}\WirelessBattery.exe"

[Registry]
; Default Start with Windows = On for new installs; do not overwrite if the user already removed it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Wireless Battery"; ValueData: """{app}\WirelessBattery.exe"""; Flags: uninsdeletevalue createvalueifdoesntexist

[Run]
Filename: "{app}\WirelessBattery.exe"; Flags: nowait postinstall skipifsilent
Filename: "{app}\WirelessBattery.exe"; Parameters: "--updated"; Flags: nowait skipifnotsilent; Check: RestartAfterUpdate

[Code]
function RestartAfterUpdate(): Boolean;
begin
  Result := ExpandConstant('{param:AUTORESTART|0}') = '1';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ExitCode: Integer;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\WirelessBattery.exe')) then
  begin
    Exec(ExpandConstant('{app}\WirelessBattery.exe'), '--exit', '', SW_HIDE, ewWaitUntilTerminated, ExitCode);
    Sleep(750);
  end;
end;
