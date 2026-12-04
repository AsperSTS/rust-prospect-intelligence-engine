#ifndef AppVersion
  #define AppVersion "0.2.1"
#endif

[Setup]
AppId={{7B6F5C4E-8A3B-4E91-9D4A-6F2E1A9B3C10}
AppName=Prospect Intelligence
AppVersion={#AppVersion}
AppPublisher=AsperSTS
AppPublisherURL=https://github.com/AsperSTS/rust-prospect-intelligence-engine
AppSupportURL=https://github.com/AsperSTS/rust-prospect-intelligence-engine/issues
DefaultDirName={localappdata}\Programs\Prospect Intelligence
DefaultGroupName=Prospect Intelligence
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\release-assets
OutputBaseFilename=Prospect-Intelligence-{#AppVersion}-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\ProspectIntelligence.exe
LicenseFile=..\..\LICENSE

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\dist\windows\app\ProspectIntelligence.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\windows\app\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\windows\app\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\dist\windows\app\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist

[Icons]
Name: "{group}\Prospect Intelligence"; Filename: "{app}\ProspectIntelligence.exe"
Name: "{group}\{cm:UninstallProgram,Prospect Intelligence}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Prospect Intelligence"; Filename: "{app}\ProspectIntelligence.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\ProspectIntelligence.exe"; Description: "{cm:LaunchProgram,Prospect Intelligence}"; Flags: nowait postinstall skipifsilent
