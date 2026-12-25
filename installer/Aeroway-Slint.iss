; Aeroway Slint — установщик для личной проверки
#ifndef AppVersion
  #define AppVersion "3.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\build\slint-staging"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{A1B2C3D4-2222-4B6E-9F12-0A1B2C3D4E02}
AppName=Aeroway Slint
AppVersion={#AppVersion}
AppPublisher=Niko
DefaultDirName={localappdata}\Aeroway-Slint
DisableDirPage=yes
PrivilegesRequired=admin
OutputDir={#OutputDir}
OutputBaseFilename=Aeroway-Slint-Setup
SetupIconFile=..\Assets\app.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=Aeroway Slint
UninstallDisplayIcon={app}\Aeroway-Slint.exe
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
Name: "{autoprograms}\Aeroway Slint"; Filename: "{app}\Aeroway-Slint.exe"
Name: "{autodesktop}\Aeroway Slint"; Filename: "{app}\Aeroway-Slint.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Aeroway-Slint.exe"; Description: "Запустить Aeroway Slint"; Flags: nowait postinstall skipifsilent
