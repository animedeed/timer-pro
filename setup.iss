; Версия приходит из Cargo.toml через scripts\package.ps1.
#ifndef AppVersion
  #define AppVersion "2.0.1"
#endif
#define WaveExe "TimerPro2-Wave-MiniBlocks.exe"

[Setup]
; У 2.0 свои идентификатор, каталог установки, профиль и ярлыки.
; Версии 0.x могут остаться на компьютере.
AppId={{C674C537-CFC5-4D4E-ACAC-B5EE5E193A47}
AppName=Timer Pro 2
AppVersion={#AppVersion}
AppVerName=Timer Pro {#AppVersion} — Волна
AppPublisher=animedeed
AppPublisherURL=https://github.com/animedeed/timer-pro
AppSupportURL=https://github.com/animedeed/timer-pro/issues
DefaultDirName={autopf}\TimerPro2
DefaultGroupName=Timer Pro 2
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
OutputDir=.\installer
OutputBaseFilename=TimerPro-{#AppVersion}-Setup
SetupIconFile=resources\timer.ico
UninstallDisplayIcon={app}\{#WaveExe}
LicenseFile=LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "target\release\timer_pro_wave.exe"; DestDir: "{app}"; DestName: "{#WaveExe}"; Flags: ignoreversion
Source: "resources\vosk\*"; DestDir: "{app}\vosk"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "THIRD_PARTY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "resources\fonts\*-LICENSE.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Timer Pro 2 Волна"; Filename: "{app}\{#WaveExe}"; AppUserModelID: "TimerProWave2.Widget"
Name: "{userdesktop}\Timer Pro 2 — Волна"; Filename: "{app}\{#WaveExe}"; AppUserModelID: "TimerProWave2.Widget"; Tasks: desktopicon

[Run]
Filename: "{app}\{#WaveExe}"; Description: "{cm:LaunchProgram,Timer Pro 2}"; Flags: nowait postinstall skipifsilent
