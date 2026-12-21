; Per-user Windows installer for MixJam Techno (Inno Setup 6).
; Installs into %LOCALAPPDATA%\Programs\MixJam Techno without UAC elevation
; and leaves user data in %LOCALAPPDATA%\MixJam Techno untouched on upgrade
; and uninstall.

#ifndef MyAppVersion
  #error "Pass /DMyAppVersion=<major.minor.patch> to ISCC."
#endif
#ifndef SourceDir
  #error "Pass /DSourceDir=<staged-core-folder> to ISCC."
#endif
#ifndef OutputDir
  #error "Pass /DOutputDir=<dist-folder> to ISCC."
#endif
#ifndef IconFile
  #error "Pass /DIconFile=<path-to-mixjam-techno.ico> to ISCC."
#endif
#ifndef LicenseFile
  #error "Pass /DLicenseFile=<path-to-LICENSE> to ISCC."
#endif

#define MyAppName "MixJam Techno"
#define MyAppPublisher "satyrlord"
#define MyAppURL "https://github.com/satyrlord/mixjam-techno"
#define MyAppExeName "mixjam-techno.exe"

[Setup]
AppId={{7B6E8E4A-5C21-4B6B-9E3A-9D8C7A42F10E}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile={#LicenseFile}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
OutputDir={#OutputDir}
OutputBaseFilename=mixjam-techno-v{#MyAppVersion}-windows-x64-setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
CloseApplications=yes
RestartApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associate_mixjam"; Description: "Add {#MyAppName} to Open with for .mixjam files"; GroupDescription: "File associations:"

[Files]
Source: "{#SourceDir}\*"; Excludes: "assets\album-review\*.json"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
; The review editor saves changes in these same files.
Source: "{#SourceDir}\assets\album-review\*.json"; DestDir: "{app}\assets\album-review"; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; Per-user .mixjam file association under HKCU\Software\Classes.
Root: HKCU; Subkey: "Software\Classes\.mixjam\OpenWithProgids"; ValueType: string; ValueName: "MixJamTechno.Song"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: associate_mixjam
Root: HKCU; Subkey: "Software\Classes\MixJamTechno.Song"; ValueType: string; ValueName: ""; ValueData: "MixJam Techno Song"; Flags: uninsdeletekey; Tasks: associate_mixjam
Root: HKCU; Subkey: "Software\Classes\MixJamTechno.Song\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Tasks: associate_mixjam
Root: HKCU; Subkey: "Software\Classes\MixJamTechno.Song\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" --mix ""%1"""; Tasks: associate_mixjam

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#MyAppExeName}"; Flags: nowait skipifnotsilent; Check: RestartAfterUpdate

[Code]
function RestartAfterUpdate: Boolean;
begin
  Result := ExpandConstant('{param:MIXJAMRESTART|0}') = '1';
end;
