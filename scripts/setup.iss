[Setup]
AppId=NkShawa.Ripple
AppName=NkShawa Ripple
AppVersion=10.0.0
AppPublisher=NkShawa
AppPublisherURL=https://github.com/NkShawa/NkShawa-Ripple
DefaultDirName={localappdata}\Programs\NkShawa Ripple
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
WizardStyle=modern
ShowLanguageDialog=no
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\NkShawa-Ripple.exe
OutputDir=..\out
OutputBaseFilename=NkShawa-Setup
Compression=lzma2/fast
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "ukrainian"; MessagesFile: "compiler:Languages\Ukrainian.isl"
[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
[Files]
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\payload\NkShawa-Ripple\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
[Icons]
Name: "{userprograms}\NkShawa Ripple"; Filename: "{app}\NkShawa-Ripple.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\NkShawa Ripple"; Filename: "{app}\NkShawa-Ripple.exe"; WorkingDir: "{app}"; Tasks: desktopicon
[Run]
Filename: "{app}\NkShawa-Ripple.exe"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,NkShawa Ripple}"; Flags: nowait postinstall skipifsilent
