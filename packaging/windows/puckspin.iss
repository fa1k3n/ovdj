; The installer for Windows 10 and 11, made by build.cmd with Inno Setup 6: Puckspin, the desk (#143), and OV DJ, the box
; (#144), both or one of them.
;   ISCC /DVersion=0.1.0 /DFiles=C:\...\dist\puckspin /DBox=C:\...\dist\ovdj puckspin.iss
[Setup]
AppId={{6F0B7C1E-5B1C-4C0B-9C39-0D8B0A1D5E43}
AppName=Puckspin
AppVersion={#Version}
AppPublisher=Puckspin
AppPublisherURL=https://github.com/fa1k3n/ovdj
; for the user alone, so that no administrator is needed; the first page lets one install it for everybody
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Puckspin
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=.
OutputBaseFilename=puckspin-{#Version}-windows-x64
SetupIconFile=puckspin.ico
UninstallDisplayIcon={app}\puckspin.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes

[Types]
Name: full; Description: "Both, on this computer"
Name: desk; Description: "Only Puckspin: OV DJ runs on another computer"
Name: box; Description: "Only OV DJ: it is run from tablets and other computers"
Name: custom; Description: "Custom"; Flags: iscustom

[Components]
Name: desk; Description: "Puckspin, the desk"; Types: full desk
Name: box; Description: "OV DJ, the box: plays the music, and has the web screen"; Types: full box

; The settings (%APPDATA%\puckspin and \ovdj) and the presets (Documents\Puckspin) are not the installer's: they stay.
[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion; Components: desk
Source: "{#Box}\*"; DestDir: "{app}\ovdj"; Flags: recursesubdirs ignoreversion; Components: box

; an update leaves no library behind that this version does not have
[InstallDelete]
Type: files; Name: "{app}\*.dll"
Type: filesandordirs; Name: "{app}\qml"
Type: filesandordirs; Name: "{app}\ovdj\web"

[Icons]
Name: "{autoprograms}\Puckspin"; Filename: "{app}\puckspin.exe"; Components: desk
Name: "{autoprograms}\OV DJ"; Filename: "{app}\ovdj\ovdj-tray.exe"; Components: box
Name: "{autostartup}\OV DJ"; Filename: "{app}\ovdj\ovdj-tray.exe"; Tasks: autostart
Name: "{autodesktop}\Puckspin"; Filename: "{app}\puckspin.exe"; Tasks: desktopicon

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked; Components: desk
Name: autostart; Description: "Start OV DJ with Windows"; Components: box
; needs an administrator, so only when it is installed for everybody; else Windows asks when OV DJ first lets others in
Name: firewall; Description: "Let tablets and other computers on private networks reach OV DJ (opens TCP 5270 and 5271 in the firewall)"; Components: box; Check: IsAdminInstallMode

[Run]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""OV DJ"""; Flags: runhidden; Tasks: firewall
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""OV DJ"" dir=in action=allow protocol=TCP localport=5270,5271 profile=private program=""{app}\ovdj\ovdj.exe"""; Flags: runhidden; Tasks: firewall
Filename: "{app}\ovdj\ovdj-tray.exe"; Description: "{cm:LaunchProgram,OV DJ}"; Flags: nowait postinstall skipifsilent; Components: box
Filename: "{app}\puckspin.exe"; Description: "{cm:LaunchProgram,Puckspin}"; Flags: nowait postinstall skipifsilent; Components: desk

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
