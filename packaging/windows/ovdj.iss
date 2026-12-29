; The installer for Windows 10 and 11, made by build.cmd with Inno Setup 6: OV DJ Desktop (#143) and OV DJ Engine
; (#144), both or one of them.
;   ISCC /DVersion=0.1.0 /DFiles=C:\...\dist\ovdj-desktop /DBox=C:\...\dist\ovdj-engine ovdj.iss
[Setup]
; the same as when it was called Puckspin (#254), so that this updates it, in the folder it is in
AppId={{6F0B7C1E-5B1C-4C0B-9C39-0D8B0A1D5E43}
AppName=OV DJ
AppVersion={#Version}
AppPublisher=OV DJ
AppPublisherURL=https://github.com/fa1k3n/ovdj
; for the user alone, so that no administrator is needed; the first page lets one install it for everybody
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\OV DJ
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=.
OutputBaseFilename=ovdj-{#Version}-windows-x64
SetupIconFile=ovdj.ico
UninstallDisplayIcon={uninstallexe}
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes

[Types]
Name: full; Description: "Both, on this computer"
Name: desk; Description: "Only OV DJ Desktop: OV DJ Engine runs on another computer"
Name: box; Description: "Only OV DJ Engine: it is run from tablets and other computers"
Name: custom; Description: "Custom"; Flags: iscustom

[Components]
Name: desk; Description: "OV DJ Desktop: the app the music operator uses"; Types: full desk
Name: box; Description: "OV DJ Engine: plays the music, and has the web screen"; Types: full box

; The settings (%APPDATA%\ovdj-desktop and \ovdj) and the presets (Documents\OV DJ) are not the installer's: they stay.
[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion; Components: desk
Source: "{#Box}\*"; DestDir: "{app}\ovdj"; Flags: recursesubdirs ignoreversion; Components: box

; an update leaves no library behind that this version does not have
[InstallDelete]
; the names before #254
Type: files; Name: "{app}\puckspin.exe"
Type: files; Name: "{app}\ovdj\ovdj.exe"
Type: files; Name: "{autoprograms}\Puckspin.lnk"
Type: files; Name: "{autoprograms}\OV DJ.lnk"
Type: files; Name: "{autostartup}\OV DJ.lnk"
Type: files; Name: "{autodesktop}\Puckspin.lnk"
Type: files; Name: "{app}\*.dll"
Type: filesandordirs; Name: "{app}\qml"
Type: filesandordirs; Name: "{app}\ovdj\web"
; what was chosen the last time and is not now (#142): Inno Setup leaves it by itself
Type: files; Name: "{app}\ovdj-desktop.exe"; Components: not desk
Type: files; Name: "{autoprograms}\OV DJ Desktop.lnk"; Components: not desk
Type: files; Name: "{autodesktop}\OV DJ Desktop.lnk"; Tasks: not desktopicon
Type: filesandordirs; Name: "{app}\ovdj"; Components: not box
Type: files; Name: "{autoprograms}\OV DJ Engine.lnk"; Components: not box
Type: files; Name: "{autostartup}\OV DJ Engine.lnk"; Tasks: not autostart

[Icons]
Name: "{autoprograms}\OV DJ Desktop"; Filename: "{app}\ovdj-desktop.exe"; Components: desk
Name: "{autoprograms}\OV DJ Engine"; Filename: "{app}\ovdj\ovdj-tray.exe"; Components: box
Name: "{autostartup}\OV DJ Engine"; Filename: "{app}\ovdj\ovdj-tray.exe"; Tasks: autostart
Name: "{autodesktop}\OV DJ Desktop"; Filename: "{app}\ovdj-desktop.exe"; Tasks: desktopicon

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked; Components: desk
Name: autostart; Description: "Start OV DJ Engine with Windows"; Components: box
; needs an administrator, so only when it is installed for everybody; else Windows asks when OV DJ Engine first lets others in
Name: firewall; Description: "Let tablets and other computers on private networks reach OV DJ Engine (opens TCP 5270 and 5271 in the firewall)"; Components: box; Check: IsAdminInstallMode

[Run]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""OV DJ"""; Flags: runhidden; Check: IsAdminInstallMode
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""OV DJ"" dir=in action=allow protocol=TCP localport=5270,5271 profile=private program=""{app}\ovdj\ovdj-engine.exe"""; Flags: runhidden; Tasks: firewall
Filename: "{app}\ovdj\ovdj-tray.exe"; Description: "{cm:LaunchProgram,OV DJ Engine}"; Flags: nowait postinstall skipifsilent; Components: box
Filename: "{app}\ovdj-desktop.exe"; Description: "{cm:LaunchProgram,OV DJ Desktop}"; Flags: nowait postinstall skipifsilent; Components: desk

[UninstallRun]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""OV DJ"""; Flags: runhidden; RunOnceId: "firewall"; Check: IsAdminInstallMode

[Code]
// The box is stopped by its own window, so that it writes its state: before files are replaced, and before they go.
procedure StopTheBox;
var
  W: HWND;
  I: Integer;
begin
  W := FindWindowByClassName('ovdj-tray');
  if W <> 0 then begin
    PostMessage(W, 16 { WM_CLOSE }, 0, 0);
    for I := 1 to 60 do begin
      Sleep(100);
      if FindWindowByClassName('ovdj-tray') = 0 then break;
    end;
    Sleep(500);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopTheBox;
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then StopTheBox;
end;
