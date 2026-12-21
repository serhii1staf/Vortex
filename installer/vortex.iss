#define AppName "Vortex"
#define AppVersion "0.1.0"
#define AppPublisher "Vortex contributors"

[Setup]
AppId={{7D3D6F52-7A4C-4E6B-9D2F-VORTEX001}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=Vortex-Setup-Windows-x64
SetupVersion={#AppVersion}
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=lowest
PrivilegesRequiredOverride=dialog
Compression=lzma
SolidCompression=yes
WizardStyle=modern
LanguageDetectionMethod=none
LicenseFile=..\THIRD_PARTY_NOTICES.md

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a Vortex desktop shortcut"; GroupDescription: "Additional icons:"

[Files]
Source: "..\dist\Vortex\*"; DestDir: "{app}"; Flags: recursesubdirs

[Icons]
Name: "{group}\Vortex"; Filename: "{app}\Vortex.exe"
Name: "{autodesktop}\Vortex"; Filename: "{app}\Vortex.exe"; Tasks: desktopicon

[Run]
Name: "Open Vortex"; Filename: "{app}\Vortex.exe"; Description: "Launch Vortex"; Flags: nowait postinstall skipifsilent
