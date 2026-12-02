; One installer script for both editions (build.ps1 passes the defines).
; Both use the same AppId, so installing one cleanly replaces the other
; and settings in %LOCALAPPDATA%\DropAir stay.
; The wizard artwork is drawn by make_wizard_images.py.
#ifndef SourceDir
#define SourceDir "..\dist\app"
#endif
#ifndef AppVersion
#define AppVersion "2.0.0"
#endif

[Setup]
AppId={{B4EBC2F9-28A9-4675-9A4D-CE3A13E8B4E7}
AppName=Drop Air
AppVersion={#AppVersion}
AppVerName=Drop Air {#AppVersion}
AppPublisher=Drop Air
AppPublisherURL=https://github.com/B1progame/drop-air
AppSupportURL=https://github.com/B1progame/drop-air/issues
AppUpdatesURL=https://github.com/B1progame/drop-air/releases
AppComments=Local file and text sharing for your Wi-Fi
VersionInfoVersion={#AppVersion}.0
VersionInfoDescription=Drop Air Setup
DefaultDirName={autopf}\DropAir
DisableProgramGroupPage=yes
ShowLanguageDialog=no
DisableWelcomePage=no
OutputDir=..\dist\release
OutputBaseFilename=DropAir-Setup-{#AppVersion}
SetupIconFile=..\assets\icon\drop_air_brand.ico
UninstallDisplayIcon={app}\DropAir.exe
UninstallDisplayName=Drop Air
Compression=lzma2/ultra
SolidCompression=yes
WizardStyle=modern dark
WizardImageFile={#SourcePath}wizard-large.png,{#SourcePath}wizard-large-150.png,{#SourcePath}wizard-large-200.png
WizardSmallImageFile={#SourcePath}wizard-small.png,{#SourcePath}wizard-small-150.png,{#SourcePath}wizard-small-200.png
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WelcomeLabel1=Welcome to Drop Air
WelcomeLabel2=Send files and text between this PC and any phone, tablet or computer on your Wi-Fi.%n%nNothing goes through the cloud, and nobody needs an account.%n%nSetup installs [name/ver] in a few seconds. Your settings are kept if Drop Air is already installed.
FinishedHeadingLabel=Drop Air is ready
FinishedLabel=Open Drop Air, then scan its QR code with your phone to connect.%n%nIf Windows asks about the firewall, allow Drop Air on private networks.
FinishedLabelNoIcons=Open Drop Air, then scan its QR code with your phone to connect.%n%nIf Windows asks about the firewall, allow Drop Air on private networks.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; Remove everything older releases installed, including the ~385 MB Qt runtime.
Type: filesandordirs; Name: "{app}\_internal"
Type: filesandordirs; Name: "{app}\templates"
Type: filesandordirs; Name: "{app}\assets"
Type: filesandordirs; Name: "{app}\licenses"
Type: files; Name: "{app}\DropAirCore.exe"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\DropAir"; Filename: "{app}\DropAir.exe"
Name: "{autodesktop}\DropAir"; Filename: "{app}\DropAir.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\DropAir.exe"; Description: "Start Drop Air"; Flags: nowait postinstall skipifsilent runasoriginaluser

[Code]
// Some old installs ended up inside the data folder (…\DropAir\rollback).
// A normal, visible install moves back to Program Files. Silent updates keep
// the folder they were given, because the old updater checks the files there.
procedure InitializeWizard;
begin
  if (not WizardSilent) and (Pos('\dropair\rollback', Lowercase(WizardForm.DirEdit.Text)) > 0) then
    WizardForm.DirEdit.Text := ExpandConstant('{autopf}\DropAir');
end;
