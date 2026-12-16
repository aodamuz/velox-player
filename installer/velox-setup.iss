; Velox Player — Windows 11 x64 Installer Script (Inno Setup 6.3+)
; Registers Windows 11 Default Apps Capabilities, SupportedTypes, OpenWithProgids,
; and ProgIDs for all major video and audio formats.

#define MyAppName "Velox Player"
#define MyAppVersion "1.1.0"
#define MyAppPublisher "Velox Media"
#define MyAppURL "https://github.com/"
#define MyAppExeName "velox-player.exe"

[Setup]
AppId={{8C7A4D21-6E1F-4A9E-9B42-3D5C1E8A7F10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
OutputDir=Output
OutputBaseFilename=velox-player-setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
; When SignTool is configured via ISCC (/SVeloxSign=...), Inno Setup signs setup + uninstaller:
#ifdef UseSignTool
SignTool=VeloxSign
SignedUninstaller=yes
#endif

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associateall"; Description: "Registrar Velox Player para todos los archivos de video y audio (Windows 11)"; GroupDescription: "Asociaciones de archivos:"

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Desinstalar {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; ---------------------------------------------------------------------------
; 1. Windows 10/11 Default Apps Capabilities + RegisteredApplications
; ---------------------------------------------------------------------------
Root: HKLM; Subkey: "Software\VeloxMedia"; Flags: uninsdeletekeyifempty; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer"; Flags: uninsdeletekey; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#MyAppName}"; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Reproductor nativo ultrarrápido de video y audio con compresor transparente 0 dB"; Tasks: associateall

Root: HKLM; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: "Software\VeloxMedia\VeloxPlayer\Capabilities"; Flags: uninsdeletevalue; Tasks: associateall

; ---------------------------------------------------------------------------
; 2. Register Application Entry & SupportedTypes for "Open With"
; ---------------------------------------------------------------------------
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: associateall

; Supported Video Types
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".m4v"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".mkv"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".mov"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".avi"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".wmv"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".ts"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".m2ts"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".3gp"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".flv"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".mpg"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".mpeg"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".ogv"; ValueData: ""; Tasks: associateall

; Supported Audio Types
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".mp3"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".flac"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".wav"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".aac"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".m4a"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".ogg"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".opus"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".wma"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".alac"; ValueData: ""; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".aiff"; ValueData: ""; Tasks: associateall

; ---------------------------------------------------------------------------
; 3. ProgIDs + Capabilities\FileAssociations + OpenWithProgids
; ---------------------------------------------------------------------------
Root: HKLM; Subkey: "Software\Classes\VeloxPlayer.Video"; ValueType: string; ValueName: ""; ValueData: "Archivo de video (Velox Player)"; Flags: uninsdeletekey; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\VeloxPlayer.Video\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\VeloxPlayer.Video\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: associateall

Root: HKLM; Subkey: "Software\Classes\VeloxPlayer.Audio"; ValueType: string; ValueName: ""; ValueData: "Archivo de audio (Velox Player)"; Flags: uninsdeletekey; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\VeloxPlayer.Audio\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Tasks: associateall
Root: HKLM; Subkey: "Software\Classes\VeloxPlayer.Audio\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: associateall

; Video Associations (explicit static entries — zero preprocessor fragility)
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp4"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".mp4\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m4v"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".m4v\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mkv"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".mkv\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".webm"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".webm\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mov"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".mov\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".avi"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".avi\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".wmv"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".wmv\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ts"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".ts\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m2ts"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".m2ts\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".3gp"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".3gp\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".flv"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".flv\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mpg"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".mpg\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mpeg"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".mpeg\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ogv"; ValueData: "VeloxPlayer.Video"; Tasks: associateall
Root: HKCR; Subkey: ".ogv\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Video"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall

; Audio Associations
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp3"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".mp3\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".flac"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".flac\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".wav"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".wav\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".aac"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".aac\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".m4a"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".m4a\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ogg"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".ogg\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".opus"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".opus\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".wma"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".wma\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".alac"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".alac\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall
Root: HKLM; Subkey: "Software\VeloxMedia\VeloxPlayer\Capabilities\FileAssociations"; ValueType: string; ValueName: ".aiff"; ValueData: "VeloxPlayer.Audio"; Tasks: associateall
Root: HKCR; Subkey: ".aiff\OpenWithProgids"; ValueType: string; ValueName: "VeloxPlayer.Audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: associateall

[Run]
Filename: "ms-settings:defaultapps"; Flags: shellexec runasoriginaluser postinstall skipifsilent unchecked; Description: "Abrir Configuración de Aplicaciones Predeterminadas de Windows 11 para fijar Velox Player"
Filename: "{app}\{#MyAppExeName}"; Flags: nowait postinstall skipifsilent; Description: "Iniciar {#MyAppName}"

[Code]
const
  SHCNE_ASSOCCHANGED = $08000000;
  SHCNF_FLUSH        = $1000;

procedure SHChangeNotify(wEventId: Integer; uFlags: Integer; dwItem1: Integer; dwItem2: Integer);
  external 'SHChangeNotify@shell32.dll stdcall';

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH, 0, 0);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH, 0, 0);
  end;
end;
