; Aeroway — установщик Windows (Inno Setup 6)
; Продакшн: ISCC installer\Aeroway.iss
; Preview:  ISCC /DPreviewBuild installer\Aeroway.iss

#ifndef AppVersion
  #define AppVersion "3.0.0"
#endif
#ifndef SourceDir
  #ifdef PreviewBuild
    #define SourceDir "..\build\preview-staging"
  #else
    #define SourceDir "..\build\staging"
  #endif
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
#ifdef PreviewBuild
AppId={{A7C3E512-9B41-4D8A-8E21-5F6A7B8C9D0E}
AppName=Aeroway Preview
AppVerName=Aeroway Preview {#AppVersion}
DefaultDirName={localappdata}\Aeroway-Preview
OutputBaseFilename=Aeroway-Preview-Setup
UninstallDisplayName=Aeroway Preview
UninstallDisplayIcon={app}\Aeroway.exe
#else
AppId={{8F4E2A91-3C7D-4B6E-9F12-0A1B2C3D4E5F}
AppName=Aeroway
AppVerName=Aeroway {#AppVersion}
DefaultDirName={localappdata}\Aeroway
OutputBaseFilename=Aeroway-Setup
UninstallDisplayName=Aeroway
UninstallDisplayIcon={app}\Aeroway.exe
#endif
AppVersion={#AppVersion}
AppPublisher=Niko
AppPublisherURL=https://github.com/RaccoonLaptop/Aeroway
AppSupportURL=https://github.com/RaccoonLaptop/Aeroway
AppUpdatesURL=https://github.com/RaccoonLaptop/Aeroway/releases
UsePreviousAppDir=no
DisableDirPage=yes
PrivilegesRequired=admin
OutputDir={#OutputDir}
SetupIconFile=..\Assets\app.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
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
#ifndef PreviewBuild
Type: files; Name: "{autoprograms}\Aeroway Tauri.lnk"
Type: files; Name: "{autodesktop}\Aeroway Tauri.lnk"
Type: files; Name: "{autoprograms}\Aeroway Slint.lnk"
Type: files; Name: "{autodesktop}\Aeroway Slint.lnk"
#endif

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
#ifdef PreviewBuild
Name: "{autoprograms}\Aeroway Preview"; Filename: "{app}\Aeroway.exe"; IconFilename: "{app}\Aeroway.exe"; Comment: "Aeroway Preview — тестовая сборка"
Name: "{autodesktop}\Aeroway Preview"; Filename: "{app}\Aeroway.exe"; IconFilename: "{app}\Aeroway.exe"; Tasks: desktopicon; Comment: "Aeroway Preview"
#else
Name: "{autoprograms}\Aeroway"; Filename: "{app}\Aeroway.exe"; IconFilename: "{app}\Aeroway.exe"; Comment: "Aeroway — обход блокировок Discord, YouTube и др."
Name: "{autodesktop}\Aeroway"; Filename: "{app}\Aeroway.exe"; IconFilename: "{app}\Aeroway.exe"; Tasks: desktopicon; Comment: "Aeroway"
#endif

[Run]
#ifdef PreviewBuild
Filename: "{app}\Aeroway.exe"; Description: "Запустить Aeroway Preview"; Flags: nowait postinstall skipifsilent
#else
Filename: "{app}\Aeroway.exe"; Description: "Запустить Aeroway"; Flags: nowait postinstall skipifsilent
#endif

[Code]
#ifndef PreviewBuild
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
#endif

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
#ifdef PreviewBuild
    SaveStringToFile(ExpandConstant('{app}\.preview'), 'preview', False);
#else
    CopyUserListsFrom(ExpandConstant('{localappdata}\Aeroway-Tauri\lists'));
#endif
  end;
end;
