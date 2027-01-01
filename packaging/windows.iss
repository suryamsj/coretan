; Installer Windows (Inno Setup 6). Dipasang per pengguna, jadi nggak butuh izin admin.
; iscc /DVersion=0.1.0 packaging\windows.iss  ->  dist\Coretan-windows-setup.exe
#ifndef Version
  #error Kasih versinya: /DVersion=x.y.z
#endif

[Setup]
; Jangan diganti: dari sini Windows tahu ini pembaruan, bukan aplikasi baru.
AppId={{EC5D4FB4-3A5A-415F-9BBE-FB65570719A1}
AppName=Coretan
AppVersion={#Version}
AppVerName=Coretan {#Version}
AppPublisher=Coretan
AppPublisherURL=https://github.com/suryamsj/coretan
AppSupportURL=https://github.com/suryamsj/coretan/issues
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Coretan
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SourceDir=..
OutputDir=dist
OutputBaseFilename=Coretan-windows-setup
SetupIconFile=packaging\coretan.ico
UninstallDisplayIcon={app}\coretan.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
ChangesAssociations=yes
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\coretan.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "THIRD_PARTY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Coretan"; Filename: "{app}\coretan.exe"
Name: "{autodesktop}\Coretan"; Filename: "{app}\coretan.exe"; Tasks: desktopicon

[Registry]
; File .coretan dibuka dengan Coretan. Format lain cuma muncul di "Open with".
Root: HKA; Subkey: "Software\Classes\.coretan"; ValueType: string; ValueData: "Coretan.Diagram"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.coretan\OpenWithProgids"; ValueType: string; ValueName: "Coretan.Diagram"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.drawio\OpenWithProgids"; ValueType: string; ValueName: "Coretan.Diagram"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.excalidraw\OpenWithProgids"; ValueType: string; ValueName: "Coretan.Diagram"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.mmd\OpenWithProgids"; ValueType: string; ValueName: "Coretan.Diagram"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.mermaid\OpenWithProgids"; ValueType: string; ValueName: "Coretan.Diagram"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Coretan.Diagram"; ValueType: string; ValueData: "Coretan diagram"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Coretan.Diagram\DefaultIcon"; ValueType: string; ValueData: "{app}\coretan.exe,0"
Root: HKA; Subkey: "Software\Classes\Coretan.Diagram\shell\open\command"; ValueType: string; ValueData: """{app}\coretan.exe"" ""%1"""

[Run]
Filename: "{app}\coretan.exe"; Description: "{cm:LaunchProgram,Coretan}"; Flags: nowait postinstall skipifsilent
; Diminta Coretan sendiri setelah memperbarui dirinya.
Filename: "{app}\coretan.exe"; Flags: nowait; Check: Relaunch

[Code]
function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:relaunch|0}') = '1';
end;
