; Oxiplane's Windows installer (Inno Setup 6): a per-user install, no
; administrator rights, into the same folder the one-line installer uses
; (%LOCALAPPDATA%\Programs\Oxiplane), with a Start menu shortcut and a Settings >
; Apps entry. The Chocolatey package installs this file. docs/decisions/distribution-channels.md
;
;   iscc /DVersion=0.1.0-canary.7600 /DNumericVersion=0.1.0.7600 /DPackage=dist\windows\oxi-windows-x86_64 ^
;        /DOutputDir=dist\windows packaging\windows\oxi.iss

#ifndef Version
  #error Pass /DVersion=<the version oxi --version prints>
#endif
#ifndef NumericVersion
  #error Pass /DNumericVersion=X.Y.Z.N
#endif
#ifndef Package
  #error Pass /DPackage=<the unpacked oxi-windows-x86_64 folder>
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif

[Setup]
; Inno keeps its uninstall entry under "id.my.rzlamrr.oxi_is1". The one-line installer's
; own "Oxiplane" entry is removed below, so Settings > Apps lists Oxiplane once.
AppId=id.my.rzlamrr.oxi
AppName=Oxiplane
AppVersion={#Version}
AppVerName=Oxiplane {#Version}
AppPublisher=Oxiplane (open source)
AppPublisherURL=https://github.com/rzlamrr/oxiplane
AppSupportURL=https://github.com/rzlamrr/oxiplane/issues
AppUpdatesURL=https://github.com/rzlamrr/oxiplane/releases
AppCopyright=MIT License
VersionInfoVersion={#NumericVersion}
VersionInfoProductName=Oxiplane
VersionInfoDescription=Oxiplane installer
PrivilegesRequired=lowest
DefaultDirName={userpf}\Oxiplane
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\..\assets\icons\Oxiplane.ico
UninstallDisplayIcon={app}\oxi.exe
UninstallDisplayName=Oxiplane
; Oxiplane updates itself in place file by file, which leaves unins000.exe alone.
CloseApplications=force
; The user PATH gains {app}, so new terminals find oxi-cli (agent access).
ChangesEnvironment=yes
RestartApplications=no
Compression=lzma2/ultra64
SolidCompression=yes
OutputDir={#OutputDir}
OutputBaseFilename=oxi-windows-x86_64-setup

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Package}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; The AppUserModelID matches the one Oxiplane's notifications use (src/main.rs).
Name: "{userprograms}\Oxiplane"; Filename: "{app}\oxi.exe"; WorkingDir: "{app}"; AppUserModelID: "id.my.rzlamrr.oxi"; Comment: "Oxiplane, a Telegram client"
Name: "{userdesktop}\Oxiplane"; Filename: "{app}\oxi.exe"; WorkingDir: "{app}"; AppUserModelID: "id.my.rzlamrr.oxi"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\id.my.rzlamrr.oxi"; ValueType: none; Flags: deletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\id.my.rzlamrr.oxi"; ValueType: none; Flags: uninsdeletekey
; oxi-cli on PATH, the same change as Settings > Agent access > Terminal
; command (src/agent/cli/command.rs). Kept REG_EXPAND_SZ so entries like
; %USERPROFILE%\bin keep expanding.
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Check: NeedsPathEntry

[Run]
Filename: "{app}\oxi.exe"; Description: "{cm:LaunchProgram,Oxiplane}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\oxi.exe"; Parameters: "--quit"; Flags: runhidden waituntilterminated; RunOnceId: "QuitOxiplane"

[UninstallDelete]
; Files Oxiplane's own updates leave behind (*.old, the update staging folder).
Type: filesandordirs; Name: "{app}"

[Code]
// Whether the user PATH lacks {app} (compared without case or a trailing \).
function PathHasApp(const Path: String): Boolean;
var
  Needle: String;
begin
  Needle := ';' + Lowercase(RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) + ';';
  Result := Pos(Needle, ';' + Lowercase(Path) + ';') > 0;
  if not Result then
    Result := Pos(';' + Lowercase(ExpandConstant('{app}')) + '\;', ';' + Lowercase(Path) + ';') > 0;
end;

function NeedsPathEntry(): Boolean;
var
  Path: String;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Path) then
    Path := '';
  Result := not PathHasApp(Path);
end;

// Take {app} back out of the user PATH, leaving every other entry as it was.
procedure RemovePathEntry();
var
  Path, Entry, Kept: String;
  At: Integer;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Path) then
    exit;
  Kept := '';
  Path := Path + ';';
  while Length(Path) > 0 do
  begin
    At := Pos(';', Path);
    Entry := Copy(Path, 1, At - 1);
    Delete(Path, 1, At);
    if (Entry <> '') and not PathHasApp(Entry) then
    begin
      if Kept <> '' then
        Kept := Kept + ';';
      Kept := Kept + Entry;
    end;
  end;
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Kept);
end;

// Oxiplane writes the tg: link handler and the start-at-login entry itself
// (Settings); remove them only when they still point at this install.
procedure RemoveIfOurs(const Key, Name: String);
var
  Value: String;
begin
  if RegQueryStringValue(HKCU, Key, Name, Value) and
     (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Value)) > 0) then
  begin
    if Name = '' then
      RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\tg')
    else
      RegDeleteValue(HKCU, Key, Name);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RemoveIfOurs('Software\Classes\tg\shell\open\command', '');
    RemoveIfOurs('Software\Microsoft\Windows\CurrentVersion\Run', 'Oxiplane');
    RemovePathEntry();
  end;
end;
