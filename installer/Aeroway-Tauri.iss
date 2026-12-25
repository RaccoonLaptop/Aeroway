; Aeroway Tauri — установщик для личной проверки
#ifndef AppVersion
  #define AppVersion "3.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\build\tauri-staging"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{A1B2C3D4-1111-4B6E-9F12-0A1B2C3D4E01}
AppName=Aeroway Tauri
AppVersion={#AppVersion}
AppPublisher=Niko
DefaultDirName={localappdata}\Aeroway-Tauri
DisableDirPage=yes
PrivilegesRequired=admin
OutputDir={#OutputDir}
OutputBaseFilename=Aeroway-Tauri-Setup
SetupIconFile=..\Assets\app.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=Aeroway Tauri
UninstallDisplayIcon={app}\Aeroway-Tauri.exe
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Дополнительно:"; Flags: unchecked

[InstallDelete]
Type: filesandordirs; Name: "{app}\zapret\lists"
Type: filesandordirs; Name: "{app}\zapret\utils"
Type: files; Name: "{app}\lists\*.backup"
Type: files; Name: "{app}\windivert\README.md"
Type: filesandordirs; Name: "{app}\windivert\upstream"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Aeroway Tauri"; Filename: "{app}\Aeroway-Tauri.exe"
Name: "{autodesktop}\Aeroway Tauri"; Filename: "{app}\Aeroway-Tauri.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Aeroway-Tauri.exe"; Description: "Запустить Aeroway Tauri"; Flags: nowait postinstall skipifsilent
