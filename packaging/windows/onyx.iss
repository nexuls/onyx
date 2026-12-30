; The installer for Windows, made with Inno Setup 6 by package.sh:
;
;   ISCC /DVersion=1.2.3 /DNumber=1.2.3.0 /DProgram=C:\path\onyx.exe packaging\windows\onyx.iss
;
; Windows takes only numbers for the version of a file, so `Number` is that of a test too.
;
; It installs for one user and asks for no administrator, so that Onyx can later update
; itself: it runs the next installer with /VERYSILENT /STARTONYX=yes, which closes Onyx,
; replaces it in the same folder, keeps the choices made here, and starts it again.

[Setup]
; Windows finds the installed Onyx by this. It must never change.
AppId={{7B0C9E1D-52A4-4B8E-9E0B-3F6E0D7A41C6}
AppName=Onyx
AppVersion={#Version}
AppVerName=Onyx {#Version}
AppPublisher=Onyx
AppPublisherURL=https://github.com/nexuls/onyx
AppSupportURL=https://github.com/nexuls/onyx/issues
VersionInfoVersion={#Number}
PrivilegesRequired=lowest
DefaultDirName={autopf}\Onyx
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes
RestartApplications=no
WizardStyle=modern
SetupIconFile=..\..\assets\brand\onyx\onyx.ico
UninstallDisplayIcon={app}\onyx.ico
Compression=lzma2
SolidCompression=yes
OutputDir=..\..\dist
OutputBaseFilename=onyx-{#Version}-windows-x86_64-setup

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Program}"; DestDir: "{app}"; DestName: "onyx.exe"; Flags: ignoreversion
Source: "..\..\assets\brand\onyx\onyx.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Onyx"; Filename: "{app}\onyx.exe"; IconFilename: "{app}\onyx.ico"
Name: "{autodesktop}\Onyx"; Filename: "{app}\onyx.exe"; IconFilename: "{app}\onyx.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\onyx.exe"; Description: "{cm:LaunchProgram,Onyx}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\onyx.exe"; Flags: nowait skipifnotsilent; Check: IsUpdate

[Code]
// Whoever installs without a window, such as an administrator, does not want it to start.
function IsUpdate: Boolean;
begin
  Result := ExpandConstant('{param:STARTONYX|no}') = 'yes';
end;
