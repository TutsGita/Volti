; SPDX-License-Identifier: AGPL-3.0-only
#ifndef AppVersion
  #error Pass the version with /DAppVersion=x.y.z (scripts/package.ps1 does it)
#endif
#ifndef BuildDir
  #define BuildDir "..\dist\Volti"
#endif

[Setup]
; The same since the first version: an update replaces the old program.
AppId={{C09F5E69-BD13-420C-AAB7-79630B2658CF}
AppName=Volti
AppVersion={#AppVersion}
AppVerName=Volti {#AppVersion}
AppPublisher=TutsGita
AppPublisherURL=https://github.com/TutsGita/Volti
AppSupportURL=https://github.com/TutsGita/Volti/issues
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Volti
DefaultGroupName=Volti
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0.14393
OutputDir=..\dist
OutputBaseFilename=Volti-{#AppVersion}-Setup
SetupIconFile=..\assets\Volti.ico
UninstallDisplayIcon={app}\Volti.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
; Updates started by Volti in a folder nobody installed do not register an uninstaller.
Uninstallable=not IsPortableUpdate

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
en.DesktopIcon=Create a desktop shortcut
pt.DesktopIcon=Criar um atalho na área de trabalho
en.Startup=Start Volti with Windows
pt.Startup=Iniciar o Volti com o Windows
en.Open=Open Volti
pt.Open=Abrir o Volti

[Tasks]
Name: "startup"; Description: "{cm:Startup}"; Check: not IsPortableUpdate and not IsVoltiUpdate
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked; Check: not IsPortableUpdate and not IsVoltiUpdate

; What Volti 1.x installed and 2.0 does not use.
[InstallDelete]
Type: files; Name: "{app}\Volti.UI.exe"
Type: files; Name: "{app}\assets\lang\pt-BR.json"
Type: files; Name: "{app}\assets\lang\zh-CN.json"
Type: files; Name: "{app}\assets\Volti.ico"
Type: files; Name: "{app}\assets\volti-icon.png"
Type: files; Name: "{app}\assets\LICENSE-MingCute.txt"
Type: files; Name: "{app}\assets\headphone-svgrepo-com.png"
Type: files; Name: "{app}\assets\headphone-svgrepo-com.svg"
Type: files; Name: "{app}\assets\mouse-svgrepo-com.png"
Type: files; Name: "{app}\assets\mouse-svgrepo-com.svg"
; These names could belong to somebody else in a folder that was only unpacked.
Type: files; Name: "{app}\docs\banner.png"; Check: not IsPortableUpdate
Type: files; Name: "{app}\docs\preview-panel.png"; Check: not IsPortableUpdate
Type: files; Name: "{app}\docs\release-*.md"; Check: not IsPortableUpdate
Type: files; Name: "{app}\README.md"; Check: not IsPortableUpdate
Type: files; Name: "{app}\CHANGELOG.md"; Check: not IsPortableUpdate
Type: dirifempty; Name: "{app}\assets\lang"
Type: dirifempty; Name: "{app}\assets"
Type: dirifempty; Name: "{app}\docs"

[Files]
Source: "{#BuildDir}\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Volti"; Filename: "{app}\Volti.exe"; Check: not IsPortableUpdate
Name: "{autodesktop}\Volti"; Filename: "{app}\Volti.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Volti"; ValueData: """{app}\Volti.exe"" --background"; Tasks: startup

[Run]
Filename: "{app}\Volti.exe"; Description: "{cm:Open}"; Flags: nowait postinstall skipifsilent
; After an update started by Volti it comes back beside the clock.
Filename: "{app}\Volti.exe"; Parameters: "--background"; Flags: nowait runasoriginaluser; Check: IsVoltiUpdate

[UninstallRun]
Filename: "{app}\Volti.exe"; Parameters: "--quit"; Flags: runhidden; RunOnceId: "Quit"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Volti\update"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  EventModifyState = 2;

function OpenEvent(Access: Cardinal; Inherit: Boolean; Name: String): THandle;
  external 'OpenEventW@kernel32.dll stdcall';
function SetEvent(Event: THandle): Boolean;
  external 'SetEvent@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

function HasSwitch(Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
      Result := True;
end;

function IsVoltiUpdate: Boolean;
begin
  Result := HasSwitch('/VOLTIUPDATE');
end;

function IsPortableUpdate: Boolean;
begin
  Result := HasSwitch('/PORTABLEUPDATE');
end;

// Volti 1.x does not close when Windows asks it to, as Setup does next. It listens to this signal.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Event: THandle;
  I: Integer;
begin
  Result := '';
  Event := OpenEvent(EventModifyState, False, 'Local\Volti.03.UpdateExit');
  if Event <> 0 then begin
    SetEvent(Event);
    CloseHandle(Event);
    for I := 1 to 100 do
      if CheckForMutexes('Local\Volti.App') then
        Sleep(100);
  end;
end;

// Takes out "start with Windows" only when it starts this copy.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Line: String;
begin
  if CurUninstallStep = usUninstall then
    if RegQueryStringValue(HKCU, RunKey, 'Volti', Line) then
      if Pos(Lowercase(ExpandConstant('{app}\Volti.exe')), Lowercase(Line)) > 0 then
        RegDeleteValue(HKCU, RunKey, 'Volti');
end;
