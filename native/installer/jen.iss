; Jen native installer. The app downloads the large models on first launch.
#define MyAppName "Jen"
#define MyAppVersion "{{VERSION}}"
#define MyAppPublisher "Sehajveer Singh"
#define MyAppExeName "jen-native.exe"

[Setup]
AppId={{7F3E3F4C-6F2E-4C63-9C1A-6D5D2D8B8A10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\Jen
DefaultGroupName=Jen
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Jen-Setup-{#MyAppVersion}
SetupIconFile=..\..\src-tauri\icons\icon.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\{#MyAppExeName}
CloseApplications=yes
RestartApplications=no
LicenseFile=..\..\LICENSE

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\release\Jen\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\Jen\backend\*"; DestDir: "{app}\backend"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\release\Jen\README-native.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\Jen\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch Jen"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; User data (settings and downloaded models) lives in %LOCALAPPDATA%\Jen and is
; intentionally left in place so uninstalling does not discard a multi-GB setup.
