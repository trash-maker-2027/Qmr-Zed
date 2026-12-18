[Setup]
AppId={#AppId}
AppName={#AppName}
AppVerName={#AppDisplayName}
AppPublisher=QMR Zed
AppPublisherURL=https://github.com/trash-maker-2027/Qmr-Zed
AppSupportURL=https://github.com/trash-maker-2027/Qmr-Zed/issues
AppUpdatesURL=https://github.com/trash-maker-2027/Qmr-Zed/releases
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableReadyPage=yes
AllowNoIcons=yes
OutputDir={#OutputDir}
OutputBaseFilename={#AppSetupName}
Compression=lzma
SolidCompression=yes
AppMutex={#AppMutex}
SetupMutex={#AppMutex}Setup
SetupIconFile={#ResourcesDir}\{#AppIconName}.ico
UninstallDisplayIcon={app}\{#AppExeName}.exe
; Older QMR logs contain an unconditional delete of the shared zed:// key.
; Keep previous task selections, but never replay obsolete uninstall actions.
UninstallLogMode=overwrite
UsePreviousTasks=yes
ChangesEnvironment=true
ChangesAssociations=true
MinVersion=10.0.16299
SourceDir={#SourceDir}
AppVersion={#Version}
VersionInfoVersion={#NumericVersion}
VersionInfoTextVersion={#Version}
ShowLanguageDialog=auto
WizardStyle=modern

CloseApplications=force

#if GetEnv("ZED_SIGN_BUNDLE") != ""
SignTool=Defaultsign
#endif

DefaultDirName={autopf}\{#AppName}
PrivilegesRequired=lowest

ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl,{#ResourcesDir}\messages\en.isl"
Name: "simplifiedChinese"; MessagesFile: "{#ResourcesDir}\messages\Default.zh-cn.isl,{#ResourcesDir}\messages\zh-cn.isl"

[UninstallDelete]
; Delete newer files which may not have been added by the initial installation
Type: filesandordirs; Name: "{app}\x64"
Type: filesandordirs; Name: "{app}\arm64"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "addcontextmenufiles"; Description: "{cm:AddContextMenuFiles,{#AppDisplayName}}"; GroupDescription: "{cm:Other}"
Name: "addcontextmenufolders"; Description: "{cm:AddContextMenuFolders,{#AppDisplayName}}"; GroupDescription: "{cm:Other}"
Name: "associatewithfiles"; Description: "{cm:AssociateWithFiles,{#AppDisplayName}}"; GroupDescription: "{cm:Other}"
Name: "addtopath"; Description: "{cm:AddToPath}"; GroupDescription: "{cm:Other}"

[Dirs]
Name: "{app}"; AfterInstall: DisableAppDirInheritance

[Files]
Source: "LICENSE-GPL"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ResourcesDir}\{#AppExeName}.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ResourcesDir}\bin\*"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "{#ResourcesDir}\appx\explorer_command_helper.exe"; DestDir: "{app}\appx"; Flags: ignoreversion; Check: IsWindows11OrLater
Source: "{#ResourcesDir}\appx\zed_explorer_command_injector.appx"; DestDir: "{app}\appx"; Flags: ignoreversion; Check: IsWindows11OrLater; BeforeInstall: RemoveAppxPackage
Source: "{#ResourcesDir}\appx\zed_explorer_command_injector.dll"; DestDir: "{app}\appx"; Flags: ignoreversion; Check: IsWindows11OrLater
#ifexist ResourcesDir + "\x64\OpenConsole.exe"
Source: "{#ResourcesDir}\x64\OpenConsole.exe"; DestDir: "{app}\x64"; Flags: ignoreversion
#endif
#ifexist ResourcesDir + "\arm64\OpenConsole.exe"
Source: "{#ResourcesDir}\arm64\OpenConsole.exe"; DestDir: "{app}\arm64"; Flags: ignoreversion
#endif
Source: "{#ResourcesDir}\conpty.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}.exe"; AppUserModelID: "{#AppUserId}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}.exe"; Tasks: desktopicon; AppUserModelID: "{#AppUserId}"

[Run]
; Launch from the desktop so the editor and its terminals don't inherit Setup's PATH or RedirectionGuard.
Filename: "{win}\explorer.exe"; Parameters: """{app}\{#AppExeName}.exe"""; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall; Check: WizardNotSilent

#define UnregisterExplorerExtension "--unregister-explorer-extension"
[UninstallRun]
Filename: "{app}\appx\explorer_command_helper.exe"; Parameters: "{#UnregisterExplorerExtension}"; RunOnceId: "Remove-{#AppxName}"; Check: IsWindows11OrLater; Flags: waituntilterminated runhidden

; Use Windows' text document icon, not the icon of the user's default .txt editor.
#define TextFileIcon "{reg:HKLM\Software\Classes\SystemFileAssociations\text\DefaultIcon,|{sys}\shell32.dll%2c0}"

#define FileAssociation(str Extension, str FileType, int AlwaysShowExtension = 0) \
  'Root: HKCU; Subkey: "Software\Classes\.' + Extension + '\OpenWithProgids"; ValueType: none; ValueName: "' + RegValueName + '"; Flags: deletevalue uninsdeletevalue; Tasks: associatewithfiles' + NewLine + \
  'Root: HKCU; Subkey: "Software\Classes\.' + Extension + '\OpenWithProgids"; ValueType: string; ValueName: "' + RegValueName + '.' + Extension + '"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associatewithfiles' + NewLine + \
  'Root: HKCU; Subkey: "Software\Classes\' + RegValueName + '.' + Extension + '"; ValueType: string; ValueName: ""; ValueData: "{cm:SourceFile,' + FileType + '}"; Flags: uninsdeletekey; Tasks: associatewithfiles' + NewLine + \
  'Root: HKCU; Subkey: "Software\Classes\' + RegValueName + '.' + Extension + '"; ValueType: string; ValueName: "AppUserModelID"; ValueData: "' + AppUserId + '"; Flags: uninsdeletekey; Tasks: associatewithfiles' + NewLine + \
  (AlwaysShowExtension ? 'Root: HKCU; Subkey: "Software\Classes\' + RegValueName + '.' + Extension + '"; ValueType: string; ValueName: "AlwaysShowExt"; ValueData: ""; Flags: uninsdeletekey; Tasks: associatewithfiles' + NewLine : '') + \
  'Root: HKCU; Subkey: "Software\Classes\' + RegValueName + '.' + Extension + '\DefaultIcon"; ValueType: expandsz; ValueName: ""; ValueData: "' + TextFileIcon + '"; Flags: uninsdeletekey; Tasks: associatewithfiles' + NewLine + \
  'Root: HKCU; Subkey: "Software\Classes\' + RegValueName + '.' + Extension + '\shell\open"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\' + AppExeName + '.exe"""; Tasks: associatewithfiles' + NewLine + \
  'Root: HKCU; Subkey: "Software\Classes\' + RegValueName + '.' + Extension + '\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\' + AppExeName + '.exe"" ""%1"""; Tasks: associatewithfiles'

; PerceivedType describes the format, not the application. Leave it on uninstall and let
; Explorer fall back to the text previewer only when no specific handler exists.
#define TextFileAssociation(str Extension, str FileType, int AlwaysShowExtension = 0) \
  FileAssociation(Extension, FileType, AlwaysShowExtension) + NewLine + \
  'Root: HKCU; Subkey: "Software\Classes\.' + Extension + '"; ValueType: string; ValueName: "PerceivedType"; ValueData: "text"; Flags: createvalueifdoesntexist; Tasks: associatewithfiles; Check: NeedsTextType(''.' + Extension + ''')'

[Registry]
; The same list generates the cleanup for previously selected tasks below.
#include "file-associations.iss"

Root: HKCU; Subkey: "Software\Classes\{#RegValueName}SourceFile"; ValueType: string; ValueName: ""; ValueData: "{cm:SourceFile,{#AppName}}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\{#RegValueName}SourceFile\DefaultIcon"; ValueType: none; Flags: deletekey
Root: HKCU; Subkey: "Software\Classes\{#RegValueName}SourceFile\shell\open"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}.exe"""
Root: HKCU; Subkey: "Software\Classes\{#RegValueName}SourceFile\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}.exe"" ""%1"""

Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExeName}.exe"; ValueType: none; ValueName: ""; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExeName}.exe\DefaultIcon"; ValueType: none; Flags: deletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExeName}.exe\shell\open"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExeName}.exe"""
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExeName}.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}.exe"" ""%1"""

Root: HKCU; Subkey: "Software\Classes\{#RegValueName}ContextMenu"; ValueType: expandsz; ValueName: "Title"; ValueData: "{cm:OpenWithContextMenu,{#ShellNameShort}}"; Tasks: addcontextmenufiles; Flags: uninsdeletekey; Check: IsWindows11OrLater
; Keep classic verbs on Windows 11 too: unsigned Explorer packages cannot register.
Root: HKCU; Subkey: "Software\Classes\*\shell\{#RegValueName}"; ValueType: expandsz; ValueName: ""; ValueData: "{cm:OpenWithContextMenu,{#ShellNameShort}}"; Tasks: addcontextmenufiles; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\*\shell\{#RegValueName}"; ValueType: expandsz; ValueName: "Icon"; ValueData: "{app}\{#AppExeName}.exe"; Tasks: addcontextmenufiles
Root: HKCU; Subkey: "Software\Classes\*\shell\{#RegValueName}\command"; ValueType: expandsz; ValueName: ""; ValueData: """{app}\{#AppExeName}.exe"" ""%1"""; Tasks: addcontextmenufiles
Root: HKCU; Subkey: "Software\Classes\directory\shell\{#RegValueName}"; ValueType: expandsz; ValueName: ""; ValueData: "{cm:OpenWithContextMenu,{#ShellNameShort}}"; Tasks: addcontextmenufolders; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\directory\shell\{#RegValueName}"; ValueType: expandsz; ValueName: "Icon"; ValueData: "{app}\{#AppExeName}.exe"; Tasks: addcontextmenufolders
Root: HKCU; Subkey: "Software\Classes\directory\shell\{#RegValueName}\command"; ValueType: expandsz; ValueName: ""; ValueData: """{app}\{#AppExeName}.exe"" ""%1"""; Tasks: addcontextmenufolders
Root: HKCU; Subkey: "Software\Classes\directory\background\shell\{#RegValueName}"; ValueType: expandsz; ValueName: ""; ValueData: "{cm:OpenWithContextMenu,{#ShellNameShort}}"; Tasks: addcontextmenufolders; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\directory\background\shell\{#RegValueName}"; ValueType: expandsz; ValueName: "Icon"; ValueData: "{app}\{#AppExeName}.exe"; Tasks: addcontextmenufolders
Root: HKCU; Subkey: "Software\Classes\directory\background\shell\{#RegValueName}\command"; ValueType: expandsz; ValueName: ""; ValueData: """{app}\{#AppExeName}.exe"" ""%V"""; Tasks: addcontextmenufolders
Root: HKCU; Subkey: "Software\Classes\Drive\shell\{#RegValueName}"; ValueType: expandsz; ValueName: ""; ValueData: "{cm:OpenWithContextMenu,{#ShellNameShort}}"; Tasks: addcontextmenufolders; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Drive\shell\{#RegValueName}"; ValueType: expandsz; ValueName: "Icon"; ValueData: "{app}\{#AppExeName}.exe"; Tasks: addcontextmenufolders
Root: HKCU; Subkey: "Software\Classes\Drive\shell\{#RegValueName}\command"; ValueType: expandsz; ValueName: ""; ValueData: """{app}\{#AppExeName}.exe"" ""%1"""; Tasks: addcontextmenufolders

; Environment
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{code:AddToPath|{app}\bin}"; Tasks: addtopath; Check: NeedsAddToPath(ExpandConstant('{app}\bin'))

; URI Scheme
Root: HKCU; Subkey: "Software\Classes\{#UrlScheme}"; ValueType: "string"; ValueData: "URL:{#UrlScheme} Protocol"
Root: HKCU; Subkey: "Software\Classes\{#UrlScheme}"; ValueType: "string"; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\{#UrlScheme}\DefaultIcon"; ValueType: "string"; ValueData: "{app}\{#AppExeName}.exe,1"
Root: HKCU; Subkey: "Software\Classes\{#UrlScheme}\shell\open\command"; ValueType: "string"; ValueData: """{app}\{#AppExeName}.exe"" ""%1"""

[Code]
var
  PreviousTasks: String;

function NeedsTextType(Extension: String): Boolean;
begin
  // createvalueifdoesntexist only checks HKCU. Don't shadow a machine-wide type.
  Result := not RegValueExists(HKLM, 'Software\Classes\' + Extension, 'PerceivedType');
end;

function WizardNotSilent(): Boolean;
begin
  Result := not WizardSilent();
end;

function IsWindows11OrLater(): Boolean;
begin
  Result := (GetWindowsVersion >= $0A0055F0);
end;

// https://stackoverflow.com/a/23838239/261019
procedure Explode(var Dest: TArrayOfString; Text: String; Separator: String);
var
  i, p: Integer;
begin
  i := 0;
  repeat
    SetArrayLength(Dest, i+1);
    p := Pos(Separator,Text);
    if p > 0 then begin
      Dest[i] := Copy(Text, 1, p-1);
      Text := Copy(Text, p + Length(Separator), Length(Text));
      i := i + 1;
    end else begin
      Dest[i] := Text;
      Text := '';
    end;
  until Length(Text)=0;
end;

function NeedsAddToPath(path: string): boolean;
var
  OrigPath: string;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', OrigPath)
  then begin
    Result := True;
    exit;
  end;
  Result := Pos(';' + path + ';', ';' + OrigPath + ';') = 0;
end;

function AddToPath(path: string): string;
var
  OrigPath: string;
begin
  RegQueryStringValue(HKCU, 'Environment', 'Path', OrigPath);

  if (Length(OrigPath) > 0) and (OrigPath[Length(OrigPath)] = ';') then
    Result := OrigPath + path
  else
    Result := OrigPath + ';' + path
end;

function DeleteMatchingValue(Key, ValueName, Expected: String): Boolean;
var
  Actual: String;
begin
  Result := RegQueryStringValue(HKCU, Key, ValueName, Actual) and
            (CompareText(Actual, Expected) = 0);
  if Result then begin
    Result := RegDeleteValue(HKCU, Key, ValueName);
    if not Result then
      Log('Could not remove registry value: ' + Key + '\' + ValueName);
  end;
end;

procedure RemoveOwnedProtocol(Scheme: String);
var
  Key: String;
begin
  // Older QMR installers claimed zed://. Only retire our exact command,
  // never another installation, another channel, or a customized handler.
  Key := 'Software\Classes\' + Scheme;
  if not DeleteMatchingValue(Key + '\shell\open\command', '', ExpandConstant('"{app}\{#AppExeName}.exe" "%1"')) then
    Exit;

  RegDeleteKeyIfEmpty(HKCU, Key + '\shell\open\command');
  RegDeleteKeyIfEmpty(HKCU, Key + '\shell\open');
  RegDeleteKeyIfEmpty(HKCU, Key + '\shell');
  DeleteMatchingValue(Key + '\DefaultIcon', '', ExpandConstant('{app}\{#AppExeName}.exe,1'));
  RegDeleteKeyIfEmpty(HKCU, Key + '\DefaultIcon');
  DeleteMatchingValue(Key, '', 'URL:' + Scheme + ' Protocol');
  DeleteMatchingValue(Key, 'URL Protocol', '');
  RegDeleteKeyIfEmpty(HKCU, Key);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Path: string;
  InstalledPath: string;
  Parts: TArrayOfString;
  NewPath: string;
  i: Integer;
begin
  if CurUninstallStep <> usUninstall then begin
    exit;
  end;
  RemoveOwnedProtocol('{#UrlScheme}');
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Path)
  then begin
    exit;
  end;
  NewPath := '';
  InstalledPath := ExpandConstant('{app}\bin');
  Explode(Parts, Path, ';');
  for i:=0 to GetArrayLength(Parts)-1 do begin
    if CompareText(Parts[i], InstalledPath) <> 0 then begin
      NewPath := NewPath + Parts[i];

      if i < GetArrayLength(Parts) - 1 then begin
        NewPath := NewPath + ';';
      end;
    end;
  end;
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', NewPath);
end;

// https://docs.microsoft.com/en-us/windows-server/administration/windows-commands/icacls
// https://docs.microsoft.com/en-US/windows/security/identity-protection/access-control/security-identifiers
procedure DisableAppDirInheritance();
var
  ResultCode: Integer;
  Permissions: string;
begin
  Permissions := '/grant:r "*S-1-5-18:(OI)(CI)F" /grant:r "*S-1-5-32-544:(OI)(CI)F" /grant:r "*S-1-5-11:(OI)(CI)RX" /grant:r "*S-1-5-32-545:(OI)(CI)RX"';

  Permissions := Permissions + Format(' /grant:r "*S-1-3-0:(OI)(CI)F" /grant:r "%s:(OI)(CI)F"', [GetUserNameString()]);

  Exec(ExpandConstant('{sys}\icacls.exe'), ExpandConstant('"{app}" /inheritancelevel:r ') + Permissions, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function RunAppxHelper(Argument: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(ExpandConstant('{app}\appx\explorer_command_helper.exe'),
    Argument, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0);
  if not Result then
    Log(Format('Explorer helper %s failed (code %d).', [Argument, ResultCode]));
end;

procedure AddAppxPackage();
begin
  // Files and folders are one extension. A partial selection needs only classic verbs.
  if WizardIsTaskSelected('addcontextmenufiles') and WizardIsTaskSelected('addcontextmenufolders') then
    if not RunAppxHelper('--register-explorer-extension') then
      Log('Explorer package registration failed; classic context menus remain available.');
end;

procedure RemoveAppxPackage();
begin
  // Run the new helper before replacing the external package or its COM DLL.
  if not RunAppxHelper('{#UnregisterExplorerExtension}') then
    Log('Could not remove the previous Explorer package.');
end;

procedure DeleteContextMenuKey(Key: String);
begin
  if RegKeyExists(HKCU, Key) then begin
    if not RegDeleteKeyIncludingSubkeys(HKCU, Key) then
      Log('Could not remove context menu registry key: ' + Key);
  end;
end;

procedure RemoveDeselectedContextMenus();
begin
  // Tasks skip new entries but do not remove ones created by an earlier install.
  if not WizardIsTaskSelected('addcontextmenufiles') then begin
    DeleteContextMenuKey('Software\Classes\*\shell\{#RegValueName}');
    DeleteContextMenuKey('Software\Classes\{#RegValueName}ContextMenu');
  end;
  if not WizardIsTaskSelected('addcontextmenufolders') then begin
    DeleteContextMenuKey('Software\Classes\directory\shell\{#RegValueName}');
    DeleteContextMenuKey('Software\Classes\directory\background\shell\{#RegValueName}');
    DeleteContextMenuKey('Software\Classes\Drive\shell\{#RegValueName}');
  end;
end;

procedure RemoveOwnedAssociation(Extension, Caption: String; AlwaysShowExtension: Boolean);
var
  ProgId, Key, AppId, OpenWith: String;
begin
  ProgId := '{#RegValueName}' + Extension;
  Key := 'Software\Classes\' + ProgId;
  if not RegQueryStringValue(HKCU, Key, 'AppUserModelID', AppId) or
     (CompareText(AppId, '{#AppUserId}') <> 0) then
    Exit;
  if not DeleteMatchingValue(Key + '\shell\open\command', '', ExpandConstant('"{app}\{#AppExeName}.exe" "%1"')) then
    Exit;

  OpenWith := 'Software\Classes\' + Extension + '\OpenWithProgids';
  DeleteMatchingValue(OpenWith, ProgId, '');
  RegDeleteKeyIfEmpty(HKCU, Key + '\shell\open\command');
  DeleteMatchingValue(Key + '\shell\open', 'Icon', ExpandConstant('"{app}\{#AppExeName}.exe"'));
  RegDeleteKeyIfEmpty(HKCU, Key + '\shell\open');
  RegDeleteKeyIfEmpty(HKCU, Key + '\shell');
  DeleteMatchingValue(Key + '\DefaultIcon', '', ExpandConstant('{#TextFileIcon}'));
  RegDeleteKeyIfEmpty(HKCU, Key + '\DefaultIcon');
  if AlwaysShowExtension then
    DeleteMatchingValue(Key, 'AlwaysShowExt', '');
  DeleteMatchingValue(Key, 'AppUserModelID', '{#AppUserId}');
  DeleteMatchingValue(Key, '', Caption);
  RegDeleteKeyIfEmpty(HKCU, Key);
end;

procedure RemoveOwnedDesktopIcon();
var
  Path, Target, Arguments, Description, WorkingDir, Hotkey, Icon: String;
  Shell, Shortcut: Variant;
begin
  Path := ExpandConstant('{autodesktop}\{#AppName}.lnk');
  if not FileExists(Path) then
    Exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Shortcut := Shell.CreateShortcut(Path);
    Target := Shortcut.TargetPath;
    Arguments := Shortcut.Arguments;
    Description := Shortcut.Description;
    WorkingDir := Shortcut.WorkingDirectory;
    Hotkey := Shortcut.Hotkey;
    Icon := Shortcut.IconLocation;
    if (CompareText(Target, ExpandConstant('{app}\{#AppExeName}.exe')) = 0) and
       (CompareText(WorkingDir, ExpandConstant('{app}')) = 0) and
       ((Icon = '') or (Icon = ',0') or
        (CompareText(Icon, ExpandConstant('{app}\{#AppExeName}.exe,0')) = 0)) and
       (Hotkey = '') and (Shortcut.WindowStyle = 1) and
       (Arguments = '') and (Description = '') then
      if not DeleteFile(Path) then
        Log('Could not remove the old QMR Zed desktop shortcut.');
  except
    Log('Could not verify the old desktop shortcut. Leaving it in place.');
  end;
end;

procedure ReadPreviousTasks();
var
  Key, InstalledPath, Tasks: String;
begin
  // The same shortcut name and target can also belong to a user-created link.
  // Read the previous selection before Setup replaces the uninstall record.
  PreviousTasks := '';
  Key := ExpandConstant('Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppId}_is1');
  if RegQueryStringValue(HKCU, Key, 'Inno Setup: App Path', InstalledPath) and
     (CompareText(InstalledPath, ExpandConstant('{app}')) = 0) and
     RegQueryStringValue(HKCU, Key, 'Inno Setup: Selected Tasks', Tasks) then
    PreviousTasks := ',' + Lowercase(Tasks) + ',';
end;

function TaskWasRemoved(TaskName: String): Boolean;
begin
  Result := (Pos(',' + TaskName + ',', PreviousTasks) > 0) and not WizardIsTaskSelected(TaskName);
end;

procedure RemoveDeselectedTasks();
begin
  // The new uninstall log cannot remove components skipped by this upgrade.
  if TaskWasRemoved('desktopicon') then
    RemoveOwnedDesktopIcon();
  if TaskWasRemoved('associatewithfiles') then begin
#undef TextFileAssociation
#undef FileAssociation
#define FileAssociation(str Extension, str FileType, int AlwaysShowExtension = 0) \
  "    RemoveOwnedAssociation('." + Extension + "', ExpandConstant('{cm:SourceFile," + FileType + "}'), " + (AlwaysShowExtension ? "True" : "False") + ");"
#define TextFileAssociation(str Extension, str FileType, int AlwaysShowExtension = 0) \
  FileAssociation(Extension, FileType, AlwaysShowExtension)
#include "file-associations.iss"
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then begin
    ReadPreviousTasks();
  end;
  if CurStep = ssPostInstall then
  begin
    RemoveOwnedProtocol('zed');
    RemoveDeselectedTasks();
    RemoveDeselectedContextMenus();
    if IsWindows11OrLater() then
      AddAppxPackage();
  end;
end;
