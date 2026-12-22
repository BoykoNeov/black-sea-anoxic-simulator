; Inno Setup script (D71): packages CLI + localhost GUI exes.
; Build on Windows: iscc installer\black-sea.iss
#define AppName "Black Sea Anoxic Simulator"
#define AppVersion "0.46.0"
[Setup]
AppName={#AppName}
AppVersion={#AppVersion}
DefaultDirName={autopf}\BlackSeaSimulator
DefaultGroupName=Black Sea Simulator
OutputBaseFilename=BlackSeaSimulator-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
[Files]
Source: "..\black-sea.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\black-sea-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{group}\Black Sea Simulator (GUI)"; Filename: "{app}\black-sea-gui.exe"
Name: "{group}\Black Sea Simulator (CLI)"; Filename: "{cmd}"; Parameters: "/K ""{app}\black-sea.exe"" validate"
[Run]
Filename: "{app}\black-sea-gui.exe"; Description: "Launch simulator GUI"; Flags: nowait postinstall skipifsilent
