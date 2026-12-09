; Rui – Windows-Setup (Inno Setup 6). Gebaut von scripts/package-windows.ps1:
;
;   ISCC.exe /DAppVersion=1.0.0-alpha.8 /DNumVersion=1.0.0.8 /DBinDir=... /DOutDir=... rui.iss
;
; Standard: Installation nur für den angemeldeten Benutzer, ohne Adminrechte,
; nach %LOCALAPPDATA%\Programs\Rui. Mit Adminrechten (Dialog oder /ALLUSERS)
; für alle nach Programme\Rui. Für Intune gibt es zusätzlich das MSI.
;
; Dazu: Startmenü, Deinstallation, `rui` im PATH, Anmeldung für Textdateien
; ("Öffnen mit", Standard-Apps). Zum Standard macht sich Rui nicht selbst.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef NumVersion
  #define NumVersion "0.0.0.0"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\release"
#endif
#ifndef OutDir
  #define OutDir "..\..\dist"
#endif

[Setup]
; Nie ändern: Daran erkennt ein neues Setup die alte Installation.
AppId={{FC478D2C-EC7D-4A28-B78D-C0D7386A8739}
AppName=Rui
AppVersion={#AppVersion}
AppVerName=Rui {#AppVersion}
AppPublisher=Jonas Gaiching
AppPublisherURL=https://github.com/jli-software/Rui
AppSupportURL=https://github.com/jli-software/Rui/issues
VersionInfoVersion={#NumVersion}
VersionInfoProductName=Rui
VersionInfoDescription=Rui Setup
DefaultDirName={autopf}\Rui
DefaultGroupName=Rui
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesEnvironment=yes
ChangesAssociations=yes
CloseApplications=yes
RestartApplications=no
OutputDir={#OutDir}
OutputBaseFilename=rui-setup
SetupIconFile=..\icons\rui.ico
UninstallDisplayIcon={app}\rui.exe
UninstallDisplayName=Rui
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
LicenseFile=..\..\LICENSE

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.TaskPath=Add the command "rui" to PATH (rui file.txt in a terminal)
de.TaskPath=Befehl "rui" in den PATH aufnehmen (rui datei.txt im Terminal)
en.TaskAssoc=Register Rui for text files (Open with, Default apps)
de.TaskAssoc=Rui für Textdateien anmelden (Öffnen mit, Standard-Apps)
en.TextFile=Text file
de.TextFile=Textdatei

[Tasks]
Name: "addtopath"; Description: "{cm:TaskPath}"
Name: "associate"; Description: "{cm:TaskAssoc}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#BinDir}\rui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Rui"; Filename: "{app}\rui.exe"
Name: "{autodesktop}\Rui"; Filename: "{app}\rui.exe"; Tasks: desktopicon

[Registry]
; HKA = HKCU bei Installation für einen Benutzer, HKLM für alle.
; Win+R "rui" findet Rui auch ohne PATH.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\rui.exe"; ValueType: string; ValueData: "{app}\rui.exe"; Flags: uninsdeletekey

; ProgID: wie Windows eine Datei mit Rui öffnet, mit Rui-Icon.
Root: HKA; Subkey: "Software\Classes\Rui.File"; ValueType: string; ValueData: "{cm:TextFile}"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Rui.File\DefaultIcon"; ValueType: string; ValueData: """{app}\rui.exe"",0"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Rui.File\shell\open\command"; ValueType: string; ValueData: """{app}\rui.exe"" ""%1"""; Tasks: associate

; "Öffnen mit" für jede Datei, auch ohne Endung aus der Liste.
Root: HKA; Subkey: "Software\Classes\Applications\rui.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Rui"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Applications\rui.exe\DefaultIcon"; ValueType: string; ValueData: """{app}\rui.exe"",0"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\Applications\rui.exe\shell\open\command"; ValueType: string; ValueData: """{app}\rui.exe"" ""%1"""; Tasks: associate

; Standard-Apps: Rui erscheint dort mit seinen Dateitypen.
Root: HKA; Subkey: "Software\Rui"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Rui\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Rui"; Tasks: associate
Root: HKA; Subkey: "Software\Rui\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "A fast, simple text editor"; Tasks: associate
Root: HKA; Subkey: "Software\Rui\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\rui.exe"",0"; Tasks: associate
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Rui"; ValueData: "Software\Rui\Capabilities"; Flags: uninsdeletevalue; Tasks: associate

; Pro Endung (aus extensions.txt erzeugt).
#include "associations.iss"

[Run]
Filename: "{app}\rui.exe"; Description: "{cm:LaunchProgram,Rui}"; Flags: nowait postinstall skipifsilent

[Code]
const
  SystemEnvKey = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';

function EnvRoot: Integer;
begin
  if IsAdminInstallMode then
    Result := HKEY_LOCAL_MACHINE
  else
    Result := HKEY_CURRENT_USER;
end;

function EnvKey: String;
begin
  if IsAdminInstallMode then
    Result := SystemEnvKey
  else
    Result := 'Environment';
end;

{ Ob Dir als ganzer Eintrag in Paths steht (Gross/klein egal). }
function PathHas(Paths, Dir: String): Boolean;
begin
  Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Paths) + ';') > 0;
end;

procedure AddToPath(Dir: String);
var
  Paths: String;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then
    Paths := '';
  if PathHas(Paths, Dir) then
    exit;
  if (Paths <> '') and (Copy(Paths, Length(Paths), 1) <> ';') then
    Paths := Paths + ';';
  { REG_EXPAND_SZ: fremde Einträge mit %USERPROFILE% bleiben auflösbar. }
  RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Paths + Dir);
end;

procedure RemoveFromPath(Dir: String);
var
  Paths: String;
  P: Integer;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then
    exit;
  Paths := ';' + Paths + ';';
  P := Pos(';' + Uppercase(Dir) + ';', Uppercase(Paths));
  if P = 0 then
    exit;
  Delete(Paths, P, Length(Dir) + 1);
  Paths := Copy(Paths, 2, Length(Paths) - 2);
  RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Paths);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddToPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveFromPath(ExpandConstant('{app}'));
end;
