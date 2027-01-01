; Aeroway — установщик Windows (Inno Setup 6)
; Продакшн: ISCC installer\Aeroway.iss
; Preview:  ISCC /DPreviewBuild installer\Aeroway.iss
; AppId продакшна совпадает с Aeroway 2.1.20: {{8F4E2A91-3C7D-4B6E-9F12-0A1B2C3D4E5F}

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
DefaultDirName={code:ResolveInstallDir}
OutputBaseFilename=Aeroway-Setup
UninstallDisplayName=Aeroway
UninstallDisplayIcon={app}\Aeroway.exe
#endif
AppVersion={#AppVersion}
AppPublisher=Niko
AppPublisherURL=https://github.com/RaccoonLaptop/Aeroway
AppSupportURL=https://github.com/RaccoonLaptop/Aeroway
AppUpdatesURL=https://github.com/RaccoonLaptop/Aeroway/releases
UsePreviousAppDir=yes
DisableDirPage=yes
PrivilegesRequired=admin
OutputDir={#OutputDir}
SetupIconFile=..\Assets\app.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
WizardImageFile=..\Assets\installer-wizard.bmp
WizardSmallImageFile=..\Assets\installer-small.bmp
WizardImageBackColor=$050B1B
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE
CloseApplications=yes
CloseApplicationsFilter=Aeroway.exe,Aeroway-Preview.exe,ZapretUI.exe,Aeroway-Dev.exe,winws.exe,winws2.exe,*.dll
RestartApplications=no
#ifdef PreviewBuild
AppMutex=Global\Aeroway_Preview_SingleInstance
#else
AppMutex=Global\Aeroway_SingleInstance
#endif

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
Type: files; Name: "{autoprograms}\Zapret UI.lnk"
Type: files; Name: "{autodesktop}\Zapret UI.lnk"
Type: files; Name: "{app}\Aeroway.dll"
Type: files; Name: "{app}\Aeroway.deps.json"
Type: files; Name: "{app}\Aeroway.runtimeconfig.json"
Type: files; Name: "{app}\Aeroway.pdb"
Type: files; Name: "{app}\ZapretUI.exe"
Type: files; Name: "{app}\ZapretUI.dll"
Type: files; Name: "{app}\ZapretUI.deps.json"
Type: files; Name: "{app}\ZapretUI.runtimeconfig.json"
Type: files; Name: "{app}\ZapretUI.pdb"
Type: files; Name: "{app}\Aeroway-Dev.exe"
Type: files; Name: "{app}\Aeroway-Dev.dll"
Type: files; Name: "{app}\createdump.exe"
Type: files; Name: "{app}\*.pdb"
Type: files; Name: "{app}\*.dll"
Type: filesandordirs; Name: "{app}\Resources"
Type: filesandordirs; Name: "{app}\Scripts"
Type: filesandordirs; Name: "{app}\Assets"
Type: filesandordirs; Name: "{app}\packaging"
Type: filesandordirs; Name: "{app}\ru"
Type: filesandordirs; Name: "{app}\en"
Type: files; Name: "{app}\zapret\service.bat"
Type: files; Name: "{app}\zapret\bin\winws.exe"
Type: files; Name: "{app}\zapret\bin\cygwin1.dll"
Type: filesandordirs; Name: "{app}\zapret\bin\cygwin"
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
Filename: "{app}\Aeroway.exe"; Description: "Запустить Aeroway Preview"; Flags: nowait
#else
Filename: "{app}\Aeroway.exe"; Description: "Запустить Aeroway"; Flags: nowait
#endif

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F4E2A91-3C7D-4B6E-9F12-0A1B2C3D4E5F}_is1';

#ifndef PreviewBuild
procedure BackupLegacyUserData(); forward;
#endif

function SetupHasAdmin: Boolean;
begin
  Result := IsAdmin or IsAdminInstallMode;
end;

function NormalizeDir(const Value: String): String;
begin
  Result := Trim(Value);
  if (Length(Result) >= 2) and (Result[1] = '"') and (Result[Length(Result)] = '"') then
    Result := Copy(Result, 2, Length(Result) - 2);
  Result := RemoveBackslashUnlessRoot(Trim(Result));
end;

function LooksLikeInstallDir(const Dir: String): Boolean;
begin
  Result := (Dir <> '') and DirExists(Dir) and (
    FileExists(Dir + '\Aeroway.exe') or
    FileExists(Dir + '\ZapretUI.exe') or
    FileExists(Dir + '\Aeroway.dll'));
end;

function QueryInstallLocation(RootKey: Integer; var Dir: String): Boolean;
var
  Value: String;
begin
  Result := False;
  if RegQueryStringValue(RootKey, UninstallKey, 'InstallLocation', Value) then
  begin
    Value := NormalizeDir(Value);
    if LooksLikeInstallDir(Value) then
    begin
      Dir := Value;
      Result := True;
      Exit;
    end;
  end;
  if RegQueryStringValue(RootKey, UninstallKey, 'DisplayIcon', Value) then
  begin
    Value := NormalizeDir(Value);
    if Value <> '' then
    begin
      Dir := ExtractFileDir(Value);
      if LooksLikeInstallDir(Dir) then
        Result := True;
    end;
  end;
end;

function FindPreviousInstallDir(var Dir: String): Boolean;
begin
  Result :=
    QueryInstallLocation(HKLM64, Dir) or
    QueryInstallLocation(HKLM32, Dir) or
    QueryInstallLocation(HKLM, Dir) or
    QueryInstallLocation(HKCU, Dir);
end;

function FindRunningAerowayDir(var Dir: String): Boolean;
var
  ResultCode: Integer;
  OutFile: String;
  Lines: TArrayOfString;
  Path: String;
begin
  Result := False;
  OutFile := ExpandConstant('{tmp}\aeroway-running-path.txt');
  DeleteFile(OutFile);
  if not Exec(
    ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -ExecutionPolicy Bypass -Command "' +
    '$p = Get-Process -Name Aeroway,ZapretUI -ErrorAction SilentlyContinue | ' +
    'Where-Object { $_.Path } | Select-Object -ExpandProperty Path -First 1; ' +
    'if ($p) { Set-Content -LiteralPath ''' + OutFile + ''' -Value $p -Encoding ASCII }"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    Exit;
  if not LoadStringsFromFile(OutFile, Lines) then
    Exit;
  if GetArrayLength(Lines) < 1 then
    Exit;
  Path := NormalizeDir(Lines[0]);
  if Path = '' then
    Exit;
  Dir := ExtractFileDir(Path);
  Result := LooksLikeInstallDir(Dir);
end;

function FindKnownInstallDir(var Dir: String): Boolean;
var
  Candidate: String;
begin
  Candidate := NormalizeDir(ExpandConstant('{localappdata}\Aeroway'));
  if LooksLikeInstallDir(Candidate) then
  begin
    Dir := Candidate;
    Result := True;
    Exit;
  end;
  Candidate := NormalizeDir(ExpandConstant('{autopf}\Aeroway'));
  if LooksLikeInstallDir(Candidate) then
  begin
    Dir := Candidate;
    Result := True;
    Exit;
  end;
  Result := False;
end;

function ResolveInstallDir(Param: String): String;
var
  Dir: String;
begin
  Dir := NormalizeDir(ExpandConstant('{param:DIR|}'));
  if LooksLikeInstallDir(Dir) or ((Dir <> '') and DirExists(Dir)) then
  begin
    Result := Dir;
    Exit;
  end;
  if FindPreviousInstallDir(Dir) then
  begin
    Result := Dir;
    Exit;
  end;
  if FindRunningAerowayDir(Dir) then
  begin
    Result := Dir;
    Exit;
  end;
  if FindKnownInstallDir(Dir) then
  begin
    Result := Dir;
    Exit;
  end;
  Result := ExpandConstant('{localappdata}\Aeroway');
end;

procedure StopProcess(const ImageName: String);
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM ' + ImageName, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

procedure StopService(const ServiceName: String);
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\sc.exe'), 'stop ' + ServiceName, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function ProcessRunning(const ImageName: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(
    ExpandConstant('{cmd}'),
    '/C tasklist /FI "IMAGENAME eq ' + ImageName + '" | find /I "' + ImageName + '"',
    '',
    SW_HIDE,
    ewWaitUntilTerminated,
    ResultCode) and (ResultCode = 0);
end;

function ServiceBusy(const ServiceName: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(
    ExpandConstant('{cmd}'),
    '/C sc query ' + ServiceName + ' | find /I "RUNNING"',
    '',
    SW_HIDE,
    ewWaitUntilTerminated,
    ResultCode) and (ResultCode = 0);
  if not Result then
    Result := Exec(
      ExpandConstant('{cmd}'),
      '/C sc query ' + ServiceName + ' | find /I "STOP_PENDING"',
      '',
      SW_HIDE,
      ewWaitUntilTerminated,
      ResultCode) and (ResultCode = 0);
end;

function FileLocked(const FilePath: String): Boolean;
var
  Probe: String;
begin
  Result := False;
  if not FileExists(FilePath) then
    Exit;
  Probe := FilePath + '.unlock';
  if RenameFile(FilePath, Probe) then
    RenameFile(Probe, FilePath)
  else
    Result := True;
end;

function DriverFileLocked(const FileName: String): Boolean;
begin
  Result := FileLocked(ExpandConstant('{app}\zapret\bin\') + FileName);
end;

function AppExeLocked: Boolean;
begin
  Result :=
    FileLocked(ExpandConstant('{app}\Aeroway.exe')) or
    FileLocked(ExpandConstant('{app}\ZapretUI.exe'));
end;

function RuntimeNeedsUnlock: Boolean;
begin
  Result :=
    ProcessRunning('Aeroway.exe') or
    ProcessRunning('Aeroway-Preview.exe') or
    ProcessRunning('ZapretUI.exe') or
    ProcessRunning('Aeroway-Dev.exe') or
    ProcessRunning('winws2.exe') or
    ProcessRunning('winws.exe') or
    ServiceBusy('Aeroway') or
    ServiceBusy('AerowayService') or
    ServiceBusy('zapret') or
    ServiceBusy('WinDivert') or
    ServiceBusy('WinDivert14') or
    ServiceBusy('Monkey') or
    AppExeLocked or
    DriverFileLocked('WinDivert64.sys') or
    DriverFileLocked('Monkey64.sys');
end;

procedure StopRuntimeDirect;
begin
  StopProcess('Aeroway.exe');
  StopProcess('Aeroway-Preview.exe');
  StopProcess('ZapretUI.exe');
  StopProcess('Aeroway-Dev.exe');
  StopProcess('winws2.exe');
  StopProcess('winws.exe');
  StopService('Aeroway');
  StopService('AerowayService');
  StopService('zapret');
  StopService('WinDivert');
  StopService('WinDivert14');
  StopService('Monkey');
end;

function WriteUnlockScript: String;
var
  Script: String;
begin
  Result := ExpandConstant('{tmp}\aeroway-unlock.cmd');
  Script :=
    '@echo off' + #13#10 +
    'taskkill /F /T /IM Aeroway.exe' + #13#10 +
    'taskkill /F /T /IM Aeroway-Preview.exe' + #13#10 +
    'taskkill /F /T /IM ZapretUI.exe' + #13#10 +
    'taskkill /F /T /IM Aeroway-Dev.exe' + #13#10 +
    'taskkill /F /T /IM winws2.exe' + #13#10 +
    'taskkill /F /T /IM winws.exe' + #13#10 +
    'sc stop Aeroway' + #13#10 +
    'sc stop AerowayService' + #13#10 +
    'sc stop zapret' + #13#10 +
    'sc stop WinDivert' + #13#10 +
    'sc stop WinDivert14' + #13#10 +
    'sc stop Monkey' + #13#10 +
    'ping -n 2 127.0.0.1 >nul' + #13#10;
  SaveStringToFile(Result, Script, False);
end;

function ElevateUnlock: Boolean;
var
  ErrorCode: Integer;
  Script: String;
begin
  Script := WriteUnlockScript;
  Result := ShellExec(
    'runas',
    ExpandConstant('{cmd}'),
    '/D /C "' + Script + '"',
    '',
    SW_HIDE,
    ewWaitUntilTerminated,
    ErrorCode);
end;

procedure WaitUntilStopped(const ImageName: String);
var
  Attempt: Integer;
begin
  for Attempt := 1 to 40 do
  begin
    if not ProcessRunning(ImageName) then
      Exit;
    Sleep(250);
  end;
end;

procedure WaitUntilServiceIdle(const ServiceName: String);
var
  Attempt: Integer;
begin
  for Attempt := 1 to 40 do
  begin
    if not ServiceBusy(ServiceName) then
      Exit;
    Sleep(250);
  end;
end;

function WaitUntilFileFree(const FilePath: String): Boolean;
var
  Attempt: Integer;
begin
  Result := True;
  if not FileExists(FilePath) then
    Exit;
  for Attempt := 1 to 40 do
  begin
    if not FileLocked(FilePath) then
      Exit;
    Sleep(250);
  end;
  Result := not FileLocked(FilePath);
end;

function WaitForDriverRelease: Boolean;
begin
  WaitUntilStopped('Aeroway.exe');
  WaitUntilStopped('Aeroway-Preview.exe');
  WaitUntilStopped('ZapretUI.exe');
  WaitUntilStopped('Aeroway-Dev.exe');
  WaitUntilStopped('winws2.exe');
  WaitUntilStopped('winws.exe');
  WaitUntilServiceIdle('zapret');
  WaitUntilServiceIdle('WinDivert');
  WaitUntilServiceIdle('WinDivert14');
  WaitUntilServiceIdle('Monkey');
  Sleep(1000);
  Result :=
    WaitUntilFileFree(ExpandConstant('{app}\Aeroway.exe')) and
    WaitUntilFileFree(ExpandConstant('{app}\ZapretUI.exe')) and
    (not ProcessRunning('Aeroway.exe')) and
    (not ProcessRunning('winws.exe')) and
    (not ProcessRunning('winws2.exe'));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Attempt: Integer;
  Unlocked: Boolean;
begin
  NeedsRestart := False;
  Result := '';
  Unlocked := False;
  for Attempt := 1 to 3 do
  begin
    if SetupHasAdmin then
      StopRuntimeDirect
    else if RuntimeNeedsUnlock then
    begin
      if not ElevateUnlock then
      begin
        Result := 'Не удалось получить права администратора, чтобы выгрузить WinDivert и закрыть Aeroway. Повторите установку и подтвердите запрос UAC.';
        Exit;
      end;
    end;
    if WaitForDriverRelease then
    begin
      Unlocked := True;
      Break;
    end;
  end;
  if not Unlocked then
  begin
    Result := 'Не удалось закрыть Aeroway.exe или winws. Закройте программу и повторите установку.';
    Exit;
  end;
#ifndef PreviewBuild
  BackupLegacyUserData();
#endif
end;

#ifndef PreviewBuild
procedure CopyMatchingFiles(const SourceDir, DestDir, Mask: String);
var
  Name: String;
  FindRec: TFindRec;
begin
  if not DirExists(SourceDir) then
    Exit;
  ForceDirectories(DestDir);
  if FindFirst(SourceDir + '\' + Mask, FindRec) then
  begin
    try
      repeat
        Name := FindRec.Name;
        if (Name <> '.') and (Name <> '..') then
          FileCopy(SourceDir + '\' + Name, DestDir + '\' + Name, False);
      until not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
  end;
end;

procedure BackupLegacyUserData();
var
  BackupDir: String;
begin
  BackupDir := ExpandConstant('{tmp}\aeroway-upgrade');
  CopyMatchingFiles(ExpandConstant('{app}\zapret\lists'), BackupDir + '\lists', '*-user.txt');
  CopyMatchingFiles(ExpandConstant('{app}\lists'), BackupDir + '\lists', '*-user.txt');
  CopyMatchingFiles(ExpandConstant('{app}\zapret'), BackupDir + '\strategies', '*.bat');
  if FileExists(ExpandConstant('{app}\zapret\lists\ipset-all.txt')) then
  begin
    ForceDirectories(BackupDir + '\lists');
    FileCopy(ExpandConstant('{app}\zapret\lists\ipset-all.txt'), BackupDir + '\lists\ipset-all.txt', False);
  end;
  if FileExists(ExpandConstant('{app}\zapret\utils\youtube_ws.enabled')) then
  begin
    ForceDirectories(BackupDir);
    FileCopy(ExpandConstant('{app}\zapret\utils\youtube_ws.enabled'), BackupDir + '\youtube_ws.enabled', False);
  end;
  if FileExists(ExpandConstant('{app}\zapret\utils\game_filter.enabled')) then
  begin
    ForceDirectories(BackupDir);
    FileCopy(ExpandConstant('{app}\zapret\utils\game_filter.enabled'), BackupDir + '\game_filter.enabled', False);
  end;
  if FileExists(ExpandConstant('{localappdata}\Aeroway\settings.json')) then
  begin
    ForceDirectories(BackupDir);
    FileCopy(ExpandConstant('{localappdata}\Aeroway\settings.json'), BackupDir + '\settings.json', False);
  end;
end;

procedure RestoreLegacyUserData();
var
  BackupDir: String;
begin
  BackupDir := ExpandConstant('{tmp}\aeroway-upgrade');
  CopyMatchingFiles(BackupDir + '\lists', ExpandConstant('{app}\lists'), '*-user.txt');
  CopyMatchingFiles(BackupDir + '\strategies', ExpandConstant('{app}\zapret'), '*.bat');
  if FileExists(BackupDir + '\lists\ipset-all.txt') then
  begin
    ForceDirectories(ExpandConstant('{app}\lists'));
    FileCopy(BackupDir + '\lists\ipset-all.txt', ExpandConstant('{app}\lists\ipset-all.txt'), True);
  end;
  if FileExists(BackupDir + '\youtube_ws.enabled') and (not FileExists(ExpandConstant('{app}\youtube_ws.enabled'))) then
    FileCopy(BackupDir + '\youtube_ws.enabled', ExpandConstant('{app}\youtube_ws.enabled'), False);
  if FileExists(BackupDir + '\game_filter.enabled') and (not FileExists(ExpandConstant('{app}\game_filter.enabled'))) then
    FileCopy(BackupDir + '\game_filter.enabled', ExpandConstant('{app}\game_filter.enabled'), False);
  if FileExists(BackupDir + '\settings.json') and (not FileExists(ExpandConstant('{localappdata}\Aeroway\settings.json'))) then
  begin
    ForceDirectories(ExpandConstant('{localappdata}\Aeroway'));
    FileCopy(BackupDir + '\settings.json', ExpandConstant('{localappdata}\Aeroway\settings.json'), False);
  end;
end;

procedure CopyUserListsFrom(const SourceDir: String);
begin
  CopyMatchingFiles(SourceDir, ExpandConstant('{app}\lists'), '*-user.txt');
end;

procedure RemoveDuplicateUninstallKeys;
begin
  if IsAdminInstallMode then
  begin
    if RegKeyExists(HKCU, UninstallKey) then
      RegDeleteKeyIncludingSubkeys(HKCU, UninstallKey);
  end;
end;
#endif

function InitializeSetup(): Boolean;
begin
  Result := True;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
#ifndef PreviewBuild
    BackupLegacyUserData();
#endif
  end;
  if CurStep = ssPostInstall then
  begin
#ifdef PreviewBuild
    SaveStringToFile(ExpandConstant('{app}\.preview'), 'preview', False);
#else
    RestoreLegacyUserData();
    CopyUserListsFrom(ExpandConstant('{localappdata}\Aeroway-Tauri\lists'));
    RemoveDuplicateUninstallKeys;
#endif
  end;
end;
