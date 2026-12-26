; RSSwift Windows installer (Inno Setup 6).
; Compiled by bundle-windows.ps1 with /D defines:
;   AppVersion, VersionInfoVersion, StageDir, OutputDir, OutputName

#ifndef AppVersion
  #error Missing /DAppVersion
#endif
#ifndef VersionInfoVersion
  #error Missing /DVersionInfoVersion
#endif

[Setup]
AppId={{B7E2C4A1-9F38-4D6E-A1C5-8E2F0D47B9C3}
AppName=RSSwift
AppVersion={#AppVersion}
VersionInfoVersion={#VersionInfoVersion}
AppPublisher=RSSwift contributors
AppPublisherURL=https://github.com/yuhangch/panda-reader
AppSupportURL=https://github.com/yuhangch/panda-reader/issues
AppUpdatesURL=https://github.com/yuhangch/panda-reader/releases
DefaultDirName={autopf}\RSSwift
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile={#StageDir}\LICENSE.txt
SetupIconFile=..\..\apps\panda-reader\assets\app-icon.ico
UninstallDisplayIcon={app}\readers.exe
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
Type: files; Name: "{autoprograms}\Reader.lnk"; Check: HasLegacyExecutable
Type: files; Name: "{autodesktop}\Reader.lnk"; Check: HasLegacyExecutable
Type: files; Name: "{app}\panda-reader.exe"

[Files]
Source: "{#StageDir}\readers.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\panda-reader-updater.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD_PARTY_LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD_PARTY_ASSET_LICENSES\*"; DestDir: "{app}\THIRD_PARTY_ASSET_LICENSES"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\RSSwift"; Filename: "{app}\readers.exe"
Name: "{autodesktop}\RSSwift"; Filename: "{app}\readers.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\readers.exe"; Description: "{cm:LaunchProgram,RSSwift}"; Flags: nowait postinstall skipifsilent

[Code]
function HasLegacyExecutable: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\panda-reader.exe'));
end;
