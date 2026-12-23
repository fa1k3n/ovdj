; The installer of Puckspin, the desk, for Windows 10 and 11 (#143): made by build.cmd with Inno Setup 6.
;   ISCC /DVersion=0.1.0 /DFiles=C:\...\dist\puckspin puckspin.iss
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

; The settings (%APPDATA%\puckspin) and the presets (Documents\Puckspin) are not the installer's: they stay.
[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

; an update leaves no library behind that this version does not have
[InstallDelete]
Type: files; Name: "{app}\*.dll"
Type: filesandordirs; Name: "{app}\qml"

[Icons]
Name: "{autoprograms}\Puckspin"; Filename: "{app}\puckspin.exe"
Name: "{autodesktop}\Puckspin"; Filename: "{app}\puckspin.exe"; Tasks: desktopicon

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Run]
Filename: "{app}\puckspin.exe"; Description: "{cm:LaunchProgram,Puckspin}"; Flags: nowait postinstall skipifsilent
