; Installs Featherfall for one person, without administrator rights. Built with Inno Setup:
;   iscc installer\featherfall.iss            (after cargo build --release)
; Registers it as a browser Windows can offer as the default. It never makes itself the
; default: only the person can, in Windows' own settings.

#define Exe "featherfall.exe"
#ifndef Version
  #define Version "0.1.0"
#endif
#define Client "Software\Clients\StartMenuInternet\Featherfall"

[Setup]
AppId={{7C1B2E0A-5D3F-4B7E-9A61-FEA7E12FA110}
AppName=Featherfall
AppVersion={#Version}
AppPublisher=Featherfall contributors
AppPublisherURL=https://github.com/Showmehun2/featherfall
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Featherfall
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesAssociations=yes
CloseApplications=yes
SetupIconFile=..\assets\featherfall.ico
UninstallDisplayIcon={app}\{#Exe}
OutputDir=..\dist
OutputBaseFilename=FeatherfallSetup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\NOTICE.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Featherfall"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\Featherfall"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Registry]
; The browser, as Windows' "Default apps" page lists it.
Root: HKCU; Subkey: "{#Client}"; ValueType: string; ValueData: "Featherfall"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Client}\DefaultIcon"; ValueType: string; ValueData: "{app}\{#Exe},0"
Root: HKCU; Subkey: "{#Client}\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"""
Root: HKCU; Subkey: "{#Client}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Featherfall"
Root: HKCU; Subkey: "{#Client}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "A light, private web browser."
Root: HKCU; Subkey: "{#Client}\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\{#Exe},0"
Root: HKCU; Subkey: "{#Client}\Capabilities\StartMenu"; ValueType: string; ValueName: "StartMenuInternet"; ValueData: "Featherfall"
Root: HKCU; Subkey: "{#Client}\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "FeatherfallURL"
Root: HKCU; Subkey: "{#Client}\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "FeatherfallURL"
Root: HKCU; Subkey: "{#Client}\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "FeatherfallHTML"
Root: HKCU; Subkey: "{#Client}\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "FeatherfallHTML"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Featherfall"; ValueData: "{#Client}\Capabilities"; Flags: uninsdeletevalue

; How links and pages are opened.
Root: HKCU; Subkey: "Software\Classes\FeatherfallURL"; ValueType: string; ValueData: "Featherfall web address"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\FeatherfallURL"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\FeatherfallURL\DefaultIcon"; ValueType: string; ValueData: "{app}\{#Exe},0"
Root: HKCU; Subkey: "Software\Classes\FeatherfallURL\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\FeatherfallHTML"; ValueType: string; ValueData: "Featherfall web page"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\FeatherfallHTML\DefaultIcon"; ValueType: string; ValueData: "{app}\{#Exe},0"
Root: HKCU; Subkey: "Software\Classes\FeatherfallHTML\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"" ""%1"""
; Only adds Featherfall to "Open with"; whatever opens these files now still does.
Root: HKCU; Subkey: "Software\Classes\.htm\OpenWithProgids"; ValueType: string; ValueName: "FeatherfallHTML"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.html\OpenWithProgids"; ValueType: string; ValueName: "FeatherfallHTML"; ValueData: ""; Flags: uninsdeletevalue

[Run]
; Featherfall runs this setup to update itself, and is then started again.
Filename: "{app}\{#Exe}"; Parameters: "--updated"; Flags: nowait; Check: AfterUpdate
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,Featherfall}"; Flags: nowait postinstall skipifsilent
Filename: "ms-settings:defaultapps?registeredAppUser=Featherfall"; Description: "Open Windows settings to choose Featherfall as the default browser"; Flags: shellexec nowait postinstall skipifsilent unchecked

[Code]
// True when Featherfall runs this setup to update itself (/RELAUNCH=1).
function AfterUpdate(): Boolean;
begin
  Result := ExpandConstant('{param:relaunch|0}') = '1';
end;

function WebView2In(Root: Integer; Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key + '\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version)
    and (Version <> '') and (Version <> '0.0.0.0');
end;

function InitializeSetup(): Boolean;
begin
  Result := True;
  if not (WebView2In(HKLM32, 'SOFTWARE\Microsoft\EdgeUpdate\Clients')
    or WebView2In(HKCU, 'Software\Microsoft\EdgeUpdate\Clients')) then
    SuppressibleMsgBox('Featherfall needs the Microsoft Edge WebView2 Runtime, which was not found.'
      + #13#10 + 'Get it from https://developer.microsoft.com/microsoft-edge/webview2/',
      mbInformation, MB_OK, IDOK);
end;

// Settings, history and cookies are kept unless the person says to delete them.
procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if (Step = usPostUninstall) and DirExists(ExpandConstant('{localappdata}\Featherfall')) then
    if SuppressibleMsgBox('Also delete your Featherfall data (settings, shortcuts, cookies and saved passwords)?',
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
      DelTree(ExpandConstant('{localappdata}\Featherfall'), True, True, True);
end;
