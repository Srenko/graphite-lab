; Build from the repository with ISCC.exe installer\GraphiteLab.iss
#ifndef AppExe
  #define AppExe "..\target\release\graphite-lab.exe"
#endif
#ifndef OutputName
  #define OutputName "GraphiteLab-" + GetVersionNumbersString(AppExe) + "-win-x64-Setup"
#endif
#ifndef IconFile
  #define IconFile "..\graphite.ico"
#endif
#ifndef Notices
  #define Notices "..\THIRD-PARTY-NOTICES.txt"
#endif
[Setup]
AppId={{1DC9685A-1CB5-45B0-A938-8523DA563557}
AppName=Graphite Lab
AppVerName=Graphite Lab {#GetVersionNumbersString(AppExe)}
AppVersion={#GetVersionNumbersString(AppExe)}
VersionInfoVersion={#GetVersionNumbersString(AppExe)}
AppPublisher=Graphite Lab
UninstallDisplayIcon={app}\Graphite Lab.exe
SetupIconFile={#IconFile}
#ifdef ImportDrivers
  #ifndef TestPayload
PrivilegesRequired=admin
DefaultDirName={autopf}\Graphite Lab
  #else
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Graphite Lab
  #endif
MinVersion=10.0.22000
ArchitecturesAllowed=x64os
ArchiveExtraction=full
#else
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Graphite Lab
MinVersion=10.0
ArchitecturesAllowed=x64compatible
#endif
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename={#OutputName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes
DisableWelcomePage=no
UsePreviousTasks=no
AllowNoIcons=yes
#ifdef TestPayload
CreateUninstallRegKey=no
Uninstallable=no
UsePreviousAppDir=no
CloseApplications=no
#endif

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "Graphite Lab.exe"; Flags: ignoreversion
Source: "{#Notices}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

#ifndef TestPayload
[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Icons]
Name: "{autoprograms}\Graphite Lab"; Filename: "{app}\Graphite Lab.exe"
Name: "{autodesktop}\Graphite Lab"; Filename: "{app}\Graphite Lab.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Graphite Lab.exe"; Description: "{cm:LaunchProgram,Graphite Lab}"; Flags: nowait postinstall skipifsilent runasoriginaluser
#endif

#ifdef ImportDrivers
  #include "DriverImport.iss"
#endif
