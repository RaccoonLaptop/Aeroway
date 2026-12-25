; Aeroway — установщик Windows (Inno Setup 6)

#ifndef AppVersion
  #define AppVersion "3.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\build\staging"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{8F4E2A91-3C7D-4B6E-9F12-0A1B2C3D4E5F}
AppName=Aeroway
AppVersion={#AppVersion}
AppVerName=Aeroway {#AppVersion}
AppPublisher=Niko
AppPublisherURL=https://github.com/RaccoonLaptop/Aeroway
AppSupportURL=https://github.com/RaccoonLaptop/Aeroway
AppUpdatesURL=https://github.com/RaccoonLaptop/Aeroway/releases
DefaultDirName={localappdata}\Aeroway
UsePreviousAppDir=no
DisableDirPage=yes
PrivilegesRequired=admin
OutputDir={#OutputDir}
OutputBaseFilename=Aeroway-Setup
SetupIconFile=..\Assets\app.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=Aeroway
UninstallDisplayIcon={app}\Aeroway.exe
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
Type: files; Name: "{autoprograms}\Aeroway Tauri.lnk"
Type: files; Name: "{autodesktop}\Aeroway Tauri.lnk"
Type: files; Name: "{autoprograms}\Aeroway Slint.lnk"
Type: files; Name: "{autodesktop}\Aeroway Slint.lnk"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Aeroway"; Filename: "{app}\Aeroway.exe"; IconFilename: "{app}\Aeroway.exe"; Comment: "Aeroway — обход блокировок Discord, YouTube и др."
Name: "{autodesktop}\Aeroway"; Filename: "{app}\Aeroway.exe"; IconFilename: "{app}\Aeroway.exe"; Tasks: desktopicon; Comment: "Aeroway"

[Run]
Filename: "{app}\Aeroway.exe"; Description: "Запустить Aeroway"; Flags: nowait postinstall skipifsilent

[Code]
procedure CopyUserListsFrom(const SourceDir: String);
var
  DestDir, Name: String;
  FindRec: TFindRec;
begin
  DestDir := ExpandConstant('{app}\lists');
  if not DirExists(SourceDir) then
    Exit;
  ForceDirectories(DestDir);
  if FindFirst(SourceDir + '\*-user.txt', FindRec) then
  begin
    try
      repeat
        Name := FindRec.Name;
        FileCopy(SourceDir + '\' + Name, DestDir + '\' + Name, False);
      until not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    CopyUserListsFrom(ExpandConstant('{localappdata}\Aeroway-Tauri\lists'));
end;
