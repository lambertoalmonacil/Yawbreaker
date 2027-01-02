; Yawbreaker installer (Inno Setup 6).
; Build: iscc /DAppVersion=0.1.0 installer\Yawbreaker.iss  (after `cargo build --release`)
; Needs the HidHide, vJoy and ViGEmBus installers in target\installer\deps (release.yml downloads them
; and checks their hashes). Output: target\installer\Yawbreaker-<version>-setup.exe

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

#define AppName "Yawbreaker"
#define AppExe "Yawbreaker.exe"
; Latest signed HidHide release (https://github.com/nefarius/HidHide/releases, MIT).
#define HidHideSetup "HidHide_1.5.230_x64.exe"
; Official signed vJoy 2.1.9.1 (https://github.com/jshafer817/vJoy/releases, MIT): the driver
; version Yawbreaker's vJoy code is written and tested for.
#define VJoySetup "vJoySetup.exe"
; Last signed ViGEmBus (https://github.com/nefarius/ViGEmBus/releases, BSD-3-Clause; retired): the
; first one without the updater that asks a domain its makers gave away.
#define ViGEmSetup "ViGEmBus_1.22.0_x64_x86_arm64.exe"

[Setup]
AppId={{C7C8C0B2-6B1E-4F0B-9B53-2E4C1F0A7D58}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Yawbreaker
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
OutputDir=..\target\installer
OutputBaseFilename=Yawbreaker-{#AppVersion}-setup
SetupIconFile=..\assets\icon\Yawbreaker.ico
UninstallDisplayIcon={app}\{#AppExe}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2
SolidCompression=yes
; The components are drivers, whose size says nothing to the user.
ShowComponentSizes=no
WizardStyle=modern
; Installs into Program Files and, when needed, the HidHide and vJoy drivers: asks for
; administrator rights.
PrivilegesRequired=admin

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
; Official only in newer Inno Setup releases: used when the installed compiler has them.
#if FileExists(CompilerPath + "Languages\ChineseSimplified.isl")
  #define HaveZh
Name: "zh"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
#endif
#if FileExists(CompilerPath + "Languages\Korean.isl")
  #define HaveKo
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"
#endif

[Messages]
en.WizardSelectComponents=What do you need?
en.SelectComponentsDesc=Setup installs only the drivers your choice needs and that are missing.
en.SelectComponentsLabel2=Choose one line, or tick the drivers yourself. Each one installs without asking anything else.
ru.WizardSelectComponents=Что вам нужно?
ru.SelectComponentsDesc=Устанавливаются только те драйверы, которые нужны для вашего выбора и которых ещё нет.
ru.SelectComponentsLabel2=Выберите строку или отметьте драйверы сами. Каждый устанавливается без дополнительных вопросов.
de.WizardSelectComponents=Was brauchen Sie?
de.SelectComponentsDesc=Es werden nur die Treiber installiert, die Ihre Auswahl braucht und die noch fehlen.
de.SelectComponentsLabel2=Wählen Sie eine Zeile oder haken Sie die Treiber selbst an. Jeder wird ohne weitere Fragen installiert.
es.WizardSelectComponents=¿Qué necesitas?
es.SelectComponentsDesc=Solo se instalan los controladores que hacen falta para lo que elijas y que aún no tienes.
es.SelectComponentsLabel2=Elige una línea o marca tú los controladores. Cada uno se instala sin preguntar nada más.
fr.WizardSelectComponents=De quoi avez-vous besoin ?
fr.SelectComponentsDesc=Seuls les pilotes nécessaires à votre choix et encore absents sont installés.
fr.SelectComponentsLabel2=Choisissez une ligne ou cochez vous-même les pilotes. Chacun s’installe sans autre question.
#ifdef HaveZh
zh.WizardSelectComponents=您需要什么？
zh.SelectComponentsDesc=只安装您的选择所需且尚未安装的驱动程序。
zh.SelectComponentsLabel2=选择一行，或自行勾选驱动程序。每个驱动程序安装时都不会再询问。
#endif
#ifdef HaveKo
ko.WizardSelectComponents=무엇이 필요합니까?
ko.SelectComponentsDesc=선택에 필요하고 아직 없는 드라이버만 설치합니다.
ko.SelectComponentsLabel2=한 줄을 선택하거나 드라이버를 직접 선택하십시오. 각 드라이버는 추가 질문 없이 설치됩니다.
#endif

[CustomMessages]
en.DesktopIcon=Create a desktop shortcut
ru.DesktopIcon=Создать ярлык на рабочем столе
en.InstallingHidHide=Installing the HidHide driver...
ru.InstallingHidHide=Установка драйвера HidHide...
en.HidHideFailed=The HidHide driver was not installed (code %1). Device hiding will not work until HidHide is installed.
ru.HidHideFailed=Драйвер HidHide не установлен (код %1). Скрытие устройств не будет работать, пока HidHide не установлен.
en.InstallingVJoy=Installing the vJoy driver...
ru.InstallingVJoy=Установка драйвера vJoy...
en.VJoyFailed=The vJoy driver was not installed (code %1). Profiles cannot output to virtual joysticks until vJoy is installed.
en.InstallingViGEm=Installing the ViGEmBus driver...
en.ViGEmFailed=The ViGEmBus driver was not installed (code %1). Virtual Xbox controllers will not work until ViGEmBus is installed.
ru.VJoyFailed=Драйвер vJoy не установлен (код %1). Профили не смогут выводить на виртуальные джойстики, пока vJoy не установлен.
ru.InstallingViGEm=Установка драйвера ViGEmBus...
ru.ViGEmFailed=Драйвер ViGEmBus не установлен (код %1). Виртуальные геймпады Xbox не будут работать, пока ViGEmBus не установлен.

de.DesktopIcon=Verknüpfung auf dem Desktop erstellen
de.InstallingHidHide=HidHide-Treiber wird installiert...
de.HidHideFailed=Der HidHide-Treiber wurde nicht installiert (Code %1). Geräte verbergen funktioniert erst, wenn HidHide installiert ist.
de.InstallingVJoy=vJoy-Treiber wird installiert...
de.VJoyFailed=Der vJoy-Treiber wurde nicht installiert (Code %1). Profile können erst auf virtuelle Joysticks ausgeben, wenn vJoy installiert ist.
de.InstallingViGEm=ViGEmBus-Treiber wird installiert...
de.ViGEmFailed=Der ViGEmBus-Treiber wurde nicht installiert (Code %1). Virtuelle Xbox-Controller funktionieren erst, wenn ViGEmBus installiert ist.
es.DesktopIcon=Crear un acceso directo en el escritorio
es.InstallingHidHide=Instalando el controlador HidHide...
es.HidHideFailed=El controlador HidHide no se instaló (código %1). La ocultación de dispositivos no funcionará hasta que se instale HidHide.
es.InstallingVJoy=Instalando el controlador vJoy...
es.VJoyFailed=El controlador vJoy no se instaló (código %1). Los perfiles no podrán enviar a joysticks virtuales hasta que se instale vJoy.
es.InstallingViGEm=Instalando el controlador ViGEmBus...
es.ViGEmFailed=El controlador ViGEmBus no se instaló (código %1). Los mandos de Xbox virtuales no funcionarán hasta que se instale ViGEmBus.
fr.DesktopIcon=Créer un raccourci sur le Bureau
fr.InstallingHidHide=Installation du pilote HidHide...
fr.HidHideFailed=Le pilote HidHide n’a pas été installé (code %1). Le masquage des périphériques ne fonctionnera pas tant que HidHide n’est pas installé.
fr.InstallingVJoy=Installation du pilote vJoy...
fr.VJoyFailed=Le pilote vJoy n’a pas été installé (code %1). Les profils ne pourront pas envoyer vers des joysticks virtuels tant que vJoy n’est pas installé.
fr.InstallingViGEm=Installation du pilote ViGEmBus...
fr.ViGEmFailed=Le pilote ViGEmBus n’a pas été installé (code %1). Les manettes Xbox virtuelles ne fonctionneront pas tant que ViGEmBus n’est pas installé.
en.TypeJoystick=Virtual joystick, for simulators (recommended)
en.TypeXbox=Virtual Xbox controller, for games that take no joystick
en.TypeBoth=Both: virtual joystick and Xbox controller
en.TypeView=Only see and test my controller (no drivers)
en.TypeCustom=Choose the drivers myself
en.DriverVJoy=vJoy, by Shaul Eizikovich: virtual joysticks
en.DriverHidHide=HidHide, by Nefarius: hides the real controller from games
en.DriverViGEm=ViGEmBus, by Nefarius: virtual Xbox controllers (no longer updated)
en.Ready=Drivers that will be installed:
en.ReadyNone=No drivers will be installed.
en.DriverViGEmOld=ViGEmBus is signed and works, but its makers no longer update it.
en.DriverLicense=Free software, MIT and BSD licenses: see THIRD-PARTY-NOTICES.txt in the program's folder.
en.DriverAfter=The rest of Yawbreaker is installed. Run this setup again to retry.
ru.TypeJoystick=Виртуальный джойстик, для симуляторов (рекомендуется)
ru.TypeXbox=Виртуальный геймпад Xbox, для игр без поддержки джойстиков
ru.TypeBoth=И то и другое: виртуальный джойстик и геймпад Xbox
ru.TypeView=Только смотреть и проверять моё устройство (без драйверов)
ru.TypeCustom=Выбрать драйверы самостоятельно
ru.DriverVJoy=vJoy, автор Shaul Eizikovich: виртуальные джойстики
ru.DriverHidHide=HidHide, автор Nefarius: скрывает настоящее устройство от игр
ru.DriverViGEm=ViGEmBus, автор Nefarius: виртуальные геймпады Xbox (больше не обновляется)
ru.Ready=Будут установлены драйверы:
ru.ReadyNone=Драйверы не устанавливаются.
ru.DriverViGEmOld=ViGEmBus подписан и работает, но авторы его больше не обновляют.
ru.DriverLicense=Свободные программы, лицензии MIT и BSD: см. THIRD-PARTY-NOTICES.txt в папке программы.
ru.DriverAfter=Остальная часть Yawbreaker установлена. Чтобы повторить, запустите установку ещё раз.
de.TypeJoystick=Virtueller Joystick, für Simulatoren (empfohlen)
de.TypeXbox=Virtueller Xbox-Controller, für Spiele ohne Joystick-Unterstützung
de.TypeBoth=Beides: virtueller Joystick und Xbox-Controller
de.TypeView=Nur meinen Controller ansehen und testen (keine Treiber)
de.TypeCustom=Treiber selbst auswählen
de.DriverVJoy=vJoy von Shaul Eizikovich: virtuelle Joysticks
de.DriverHidHide=HidHide von Nefarius: verbirgt den echten Controller vor Spielen
de.DriverViGEm=ViGEmBus von Nefarius: virtuelle Xbox-Controller (wird nicht mehr aktualisiert)
de.Ready=Diese Treiber werden installiert:
de.ReadyNone=Es werden keine Treiber installiert.
de.DriverViGEmOld=ViGEmBus ist signiert und funktioniert, wird aber nicht mehr aktualisiert.
de.DriverLicense=Freie Software, MIT- und BSD-Lizenz: siehe THIRD-PARTY-NOTICES.txt im Programmordner.
de.DriverAfter=Der Rest von Yawbreaker ist installiert. Starten Sie dieses Setup erneut, um es noch einmal zu versuchen.
es.TypeJoystick=Joystick virtual, para simuladores (recomendado)
es.TypeXbox=Mando de Xbox virtual, para juegos que no aceptan joysticks
es.TypeBoth=Los dos: joystick virtual y mando de Xbox
es.TypeView=Solo ver y probar mi mando (sin controladores)
es.TypeCustom=Elegir yo los controladores
es.DriverVJoy=vJoy, de Shaul Eizikovich: joysticks virtuales
es.DriverHidHide=HidHide, de Nefarius: oculta el mando real a los juegos
es.DriverViGEm=ViGEmBus, de Nefarius: mandos de Xbox virtuales (ya no se actualiza)
es.Ready=Controladores que se van a instalar:
es.ReadyNone=No se instalará ningún controlador.
es.DriverViGEmOld=ViGEmBus está firmado y funciona, pero sus autores ya no lo actualizan.
es.DriverLicense=Software libre, licencias MIT y BSD: están en THIRD-PARTY-NOTICES.txt, en la carpeta del programa.
es.DriverAfter=El resto de Yawbreaker queda instalado. Ejecuta otra vez este instalador para reintentarlo.
fr.TypeJoystick=Joystick virtuel, pour les simulateurs (recommandé)
fr.TypeXbox=Manette Xbox virtuelle, pour les jeux sans prise en charge des joysticks
fr.TypeBoth=Les deux : joystick virtuel et manette Xbox
fr.TypeView=Seulement voir et tester mon contrôleur (aucun pilote)
fr.TypeCustom=Choisir moi-même les pilotes
fr.DriverVJoy=vJoy, de Shaul Eizikovich : joysticks virtuels
fr.DriverHidHide=HidHide, de Nefarius : masque le vrai contrôleur aux jeux
fr.DriverViGEm=ViGEmBus, de Nefarius : manettes Xbox virtuelles (n’est plus mis à jour)
fr.Ready=Pilotes qui seront installés :
fr.ReadyNone=Aucun pilote ne sera installé.
fr.DriverViGEmOld=ViGEmBus est signé et fonctionne, mais ses auteurs ne le mettent plus à jour.
fr.DriverLicense=Logiciels libres, licences MIT et BSD : voir THIRD-PARTY-NOTICES.txt dans le dossier du programme.
fr.DriverAfter=Le reste de Yawbreaker est installé. Relancez cette installation pour réessayer.
#ifdef HaveZh
zh.DesktopIcon=创建桌面快捷方式
zh.InstallingHidHide=正在安装 HidHide 驱动...
zh.HidHideFailed=HidHide 驱动未安装（代码 %1）。安装 HidHide 之前，设备隐藏将无法使用。
zh.InstallingVJoy=正在安装 vJoy 驱动...
zh.VJoyFailed=vJoy 驱动未安装（代码 %1）。安装 vJoy 之前，配置文件无法输出到虚拟摇杆。
zh.InstallingViGEm=正在安装 ViGEmBus 驱动...
zh.TypeJoystick=虚拟摇杆，用于模拟器（推荐）
zh.TypeXbox=虚拟 Xbox 手柄，用于不支持摇杆的游戏
zh.TypeBoth=两者都要：虚拟摇杆和 Xbox 手柄
zh.TypeView=仅查看和测试我的控制器（不安装驱动）
zh.TypeCustom=自行选择驱动程序
zh.DriverVJoy=vJoy，作者 Shaul Eizikovich：虚拟摇杆
zh.DriverHidHide=HidHide，作者 Nefarius：对游戏隐藏真实控制器
zh.DriverViGEm=ViGEmBus，作者 Nefarius：虚拟 Xbox 手柄（已不再更新）
zh.Ready=将安装以下驱动程序：
zh.ReadyNone=不会安装任何驱动程序。
zh.DriverViGEmOld=ViGEmBus 已签名且可用，但作者不再更新。
zh.DriverLicense=自由软件，MIT 和 BSD 许可证：见程序文件夹中的 THIRD-PARTY-NOTICES.txt。
zh.DriverAfter=Yawbreaker 的其余部分已安装。要重试，请再次运行本安装程序。
zh.ViGEmFailed=ViGEmBus 驱动未安装（代码 %1）。安装 ViGEmBus 之前，虚拟 Xbox 手柄无法使用。
#endif
#ifdef HaveKo
ko.DesktopIcon=바탕 화면 바로 가기 만들기
ko.InstallingHidHide=HidHide 드라이버를 설치하는 중...
ko.HidHideFailed=HidHide 드라이버가 설치되지 않았습니다(코드 %1). HidHide를 설치할 때까지 장치 숨기기가 작동하지 않습니다.
ko.InstallingVJoy=vJoy 드라이버를 설치하는 중...
ko.VJoyFailed=vJoy 드라이버가 설치되지 않았습니다(코드 %1). vJoy를 설치할 때까지 프로필이 가상 조이스틱으로 출력할 수 없습니다.
ko.InstallingViGEm=ViGEmBus 드라이버를 설치하는 중...
ko.TypeJoystick=가상 조이스틱, 시뮬레이터용 (권장)
ko.TypeXbox=가상 Xbox 컨트롤러, 조이스틱을 지원하지 않는 게임용
ko.TypeBoth=둘 다: 가상 조이스틱과 Xbox 컨트롤러
ko.TypeView=내 컨트롤러 보기와 테스트만 (드라이버 없음)
ko.TypeCustom=드라이버 직접 선택
ko.DriverVJoy=vJoy, 제작 Shaul Eizikovich: 가상 조이스틱
ko.DriverHidHide=HidHide, 제작 Nefarius: 게임에서 실제 컨트롤러를 숨김
ko.DriverViGEm=ViGEmBus, 제작 Nefarius: 가상 Xbox 컨트롤러 (더 이상 업데이트되지 않음)
ko.Ready=설치할 드라이버:
ko.ReadyNone=드라이버를 설치하지 않습니다.
ko.DriverViGEmOld=ViGEmBus는 서명되어 있고 작동하지만 제작자가 더 이상 업데이트하지 않습니다.
ko.DriverLicense=자유 소프트웨어, MIT 및 BSD 라이선스: 프로그램 폴더의 THIRD-PARTY-NOTICES.txt를 참조하십시오.
ko.DriverAfter=Yawbreaker의 나머지는 설치되었습니다. 다시 시도하려면 이 설치 프로그램을 다시 실행하십시오.
ko.ViGEmFailed=ViGEmBus 드라이버가 설치되지 않았습니다(코드 %1). ViGEmBus를 설치할 때까지 가상 Xbox 컨트롤러가 작동하지 않습니다.
#endif
[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked

; "What do you need?": each answer with the drivers it needs, one place for both the choice and
; the drivers (a test in crates/joystick-gobloon/src/welcome reads these two tables). The first
; is the default.
[Types]
Name: "joystick"; Description: "{cm:TypeJoystick}"
Name: "xbox"; Description: "{cm:TypeXbox}"
Name: "both"; Description: "{cm:TypeBoth}"
Name: "view"; Description: "{cm:TypeView}"
Name: "custom"; Description: "{cm:TypeCustom}"; Flags: iscustom

; Only drivers that are missing are offered, and none during an update from the app.
[Components]
Name: "vjoy"; Description: "{cm:DriverVJoy}"; Types: joystick both; Check: NeedVJoy
Name: "vigem"; Description: "{cm:DriverViGEm}"; Types: xbox both; Check: NeedViGEm
Name: "hidhide"; Description: "{cm:DriverHidHide}"; Types: joystick xbox both; Check: NeedHidHide

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\lang\*.ftl"; DestDir: "{app}\lang"; Flags: ignoreversion
; Game export plugins (release.yml copies plugins\export there, without the dev folders).
Source: "..\target\export\*"; DestDir: "{app}\export"; Flags: ignoreversion recursesubdirs createallsubdirs
; Controller pictures.
Source: "..\plugins\devices\*"; Excludes: "index.gob"; DestDir: "{app}\devices"; Flags: ignoreversion recursesubdirs; Check: not LocalDataDir
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
; Extracted to {tmp} only when needed (InstallHidHide / InstallVJoy / InstallViGEm); not installed or
; uninstalled themselves.
Source: "..\target\installer\deps\{#HidHideSetup}"; Flags: dontcopy
Source: "..\target\installer\deps\{#VJoySetup}"; Flags: dontcopy
Source: "..\target\installer\deps\{#ViGEmSetup}"; Flags: dontcopy

; Device pictures are downloaded when a controller needs one (into the user's folder): the ones
; earlier versions installed next to the program go. Not when the program keeps its settings in
; its own folder: {app}\devices is then the user's own folder of pictures.
[InstallDelete]
Type: filesandordirs; Name: "{app}\devices"; Check: not LocalDataDir
; The speech libraries earlier versions installed: recognition is built into the program now.
Type: files; Name: "{app}\libvosk.dll"
Type: files; Name: "{app}\libstdc++-6.dll"
Type: files; Name: "{app}\libgcc_s_seh-1.dll"
Type: files; Name: "{app}\libwinpthread-1.dll"
Type: files; Name: "{app}\sherpa-onnx-c-api.dll"
Type: files; Name: "{app}\onnxruntime.dll"
Type: files; Name: "{app}\onnxruntime_providers_shared.dll"

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; Yawbreaker writes this value itself ("Start with Windows"); only remove it on uninstall.
; The last entry of the installation: the drivers follow it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Yawbreaker"; Flags: uninsdeletevalue; AfterInstall: InstallDrivers

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
; An update started by the app (/UPDATE=1, silent): start it again, as the user, not elevated.
Filename: "{app}\{#AppExe}"; Flags: nowait runasoriginaluser; Check: IsUpdate

[Code]
var
  RestartNeeded: Boolean;

{ The HidHide filter driver is installed (Yawbreaker talks to it directly). }
function HidHideInstalled(): Boolean;
begin
  Result := RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\HidHide')
    or FileExists(ExpandConstant('{sys}\drivers\HidHide.sys'));
end;

{ The program keeps its settings, log and device pictures in its own folder (settings.gob there). }
function LocalDataDir(): Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\settings.gob'));
end;

{ Started by Yawbreaker's updater (Yawbreaker.exe runs the new setup with /UPDATE=1). }
function IsUpdate(): Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|0}') = '1';
end;

function NeedHidHide(): Boolean;
begin
  Result := not IsUpdate() and not HidHideInstalled();
end;

{ The vJoy driver is installed (Yawbreaker talks to it directly, like gob-vjoy checks). }
function VJoyInstalled(): Boolean;
begin
  Result := RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\vjoy')
    or FileExists(ExpandConstant('{sys}\drivers\vjoy.sys'));
end;

function NeedVJoy(): Boolean;
begin
  Result := not IsUpdate() and not VJoyInstalled();
end;

function NeedViGEm(): Boolean;
begin
  Result := not IsUpdate() and not RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\ViGEmBus');
end;

{ Runs a signed driver installer without its own questions (the page before said which ones and by
  whom) and tells its exit code; -1: it did not run. An error here leaves the program installed. }
function RunDriver(Name, Setup, Params: String): Integer;
var
  Code: Integer;
begin
  Result := -1;
  WizardForm.StatusLabel.Caption := CustomMessage('Installing' + Name);
  try
    ExtractTemporaryFile(Setup);
    if Exec(ExpandConstant('{tmp}\') + Setup, Params, '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
      Result := Code;
  except
    Log(Name + ': ' + GetExceptionMessage);
  end;
  Log(Format('%s installer exit code: %d', [Name, Result]));
  { 3010, 1641: it worked and wants a restart. }
  if (Result = 3010) or (Result = 1641) then begin
    RestartNeeded := True;
    Result := 0;
  end;
end;

procedure DriverFailed(Name: String; Code: Integer);
begin
  SuppressibleMsgBox(FmtMessage(CustomMessage(Name + 'Failed'), [IntToStr(Code)]) + #13#10#13#10
    + CustomMessage('DriverAfter'), mbError, MB_OK, IDOK);
end;

{ HidHide and ViGEmBus are made the same way. }
procedure InstallNefarius(Name, Setup: String);
var
  Code: Integer;
begin
  Code := RunDriver(Name, Setup, '/exenoui /qn /norestart');
  if Code <> 0 then
    DriverFailed(Name, Code);
end;

{ vJoy's setup never tells that Windows wants a restart (it is an Inno Setup without one): the
  driver is then installed but not running. }
function VJoyRuns(): Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{cmd}'), '/C sc query vjoy | find "RUNNING"', '', SW_HIDE, ewWaitUntilTerminated, Code)
    and (Code = 0);
end;

procedure InstallVJoy();
var
  Code: Integer;
begin
  Code := RunDriver('VJoy', '{#VJoySetup}', '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RESTARTEXITCODE=3010');
  if not VJoyInstalled() then
    DriverFailed('VJoy', Code)
  else if not VJoyRuns() then
    RestartNeeded := True;
end;

{ Before ssPostInstall: Setup asks NeedRestart once, just before that step. }
procedure InstallDrivers();
begin
  if WizardIsComponentSelected('hidhide') then
    InstallNefarius('HidHide', '{#HidHideSetup}');
  if WizardIsComponentSelected('vjoy') then
    InstallVJoy();
  if WizardIsComponentSelected('vigem') then
    InstallNefarius('ViGEm', '{#ViGEmSetup}');
end;

{ Nothing to ask when every driver is there. }
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectComponents) and not (NeedVJoy() or NeedViGEm() or NeedHidHide());
end;

{ The last page before installing: which drivers, and by whom. }
function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo,
  MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
var
  Drivers: String;
begin
  Drivers := '';
  if WizardIsComponentSelected('vjoy') then
    Drivers := Drivers + Space + CustomMessage('DriverVJoy') + NewLine;
  if WizardIsComponentSelected('hidhide') then
    Drivers := Drivers + Space + CustomMessage('DriverHidHide') + NewLine;
  if WizardIsComponentSelected('vigem') then
    Drivers := Drivers + Space + CustomMessage('DriverViGEm') + NewLine;
  if Drivers = '' then
    Result := CustomMessage('ReadyNone')
  else begin
    Result := CustomMessage('Ready') + NewLine + Drivers + NewLine + CustomMessage('DriverLicense');
    if WizardIsComponentSelected('vigem') then
      Result := Result + NewLine + CustomMessage('DriverViGEmOld');
  end;
  Result := Result + NewLine + NewLine + MemoDirInfo;
  if MemoTasksInfo <> '' then
    Result := Result + NewLine + NewLine + MemoTasksInfo;
end;

function NeedRestart(): Boolean;
begin
  Result := RestartNeeded;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  // Yawbreaker adds itself to HidHide's application list; it takes itself off again.
  // The HidHide driver stays: other programs may use it.
  if CurUninstallStep <> usUninstall then
    Exit;
  Exec(ExpandConstant('{app}\{#AppExe}'), '--hidhide-unregister', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;
