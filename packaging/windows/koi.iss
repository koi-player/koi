; Koi's Windows installer, built with Inno Setup 6 by
; .github/workflows/release.yml:
;
;   iscc /DAppVersion=0.1.0 /DSourceDir=<folder with koi.exe, libmpv-2.dll and koi.ico> packaging\windows\koi.iss
;
; The build puts all three there; koi.ico is the logo's own, and the
; installer's icon.
;
; Installs for the current user only (no admin prompt), into
; %LOCALAPPDATA%\Programs\Koi, with a Start menu shortcut and, if chosen, one
; on the desktop. Running a newer installer over an installed Koi updates it
; in place. The app's own updater (crates/app/src/update.rs) runs it with
;   /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RELAUNCH=1
; and closes; /RELAUNCH=1 starts the new Koi when the install is done.
;
; Settings, the cache and the sign-in are kept by an uninstall: they live in
; the user's AppData, not in the install folder.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
; Windows' file-version field takes numbers only: X.Y.Z (a beta's
; AppVersion is X.Y.Z-<commit>).
#ifndef FileVersion
  #define FileVersion AppVersion
#endif
; Which Windows this installer is for, in its name: x64 or arm64.
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\target\release"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\target\installer"
#endif

[Setup]
; Never change this: it is how an update finds the Koi it replaces.
AppId={{7C3E9A51-4B2D-4F6E-9A8C-0D1E2F3A4B5C}
AppName=Koi
AppVersion={#AppVersion}
AppVerName=Koi {#AppVersion}
AppPublisher=Koi
AppPublisherURL=https://github.com/koi-player/koi
AppSupportURL=https://github.com/koi-player/koi/issues
AppUpdatesURL=https://github.com/koi-player/koi/releases
VersionInfoVersion={#FileVersion}
VersionInfoProductName=Koi
VersionInfoDescription=Koi installer
PrivilegesRequired=lowest
DefaultDirName={autopf}\Koi
DisableDirPage=auto
DisableProgramGroupPage=yes
DefaultGroupName=Koi
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename=Koi-Setup-{#AppVersion}-{#Arch}
SetupIconFile={#SourceDir}\koi.ico
UninstallDisplayIcon={app}\koi.exe
UninstallDisplayName=Koi
WizardStyle=modern
Compression=lzma2/ultra64
SolidCompression=yes
; Close a running Koi before replacing its files; an update closes it
; itself, this is for an installer started by hand.
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\koi.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
; The application id Koi gives itself (crates/app/src/os_media/win.rs): Windows
; names an app in its media card by the Start menu shortcut carrying its id, and
; without one says "Unknown app".
Name: "{autoprograms}\Koi"; Filename: "{app}\koi.exe"; AppUserModelID: "Koi.Koi"
Name: "{autodesktop}\Koi"; Filename: "{app}\koi.exe"; Tasks: desktopicon; AppUserModelID: "Koi.Koi"

[Run]
; Installed by hand: offer to start Koi on the last page.
Filename: "{app}\koi.exe"; Description: "{cm:LaunchProgram,Koi}"; Flags: nowait postinstall skipifsilent
; Updated from inside Koi: start it again.
Filename: "{app}\koi.exe"; Flags: nowait runasoriginaluser; Check: Relaunch

[Code]
function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
