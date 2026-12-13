[CustomMessages]
ru.DriverPage=Оригинальный драйвер C-Media
en.DriverPage=Original C-Media driver
ru.DriverDescription=Выберите установщик io Audio Center версии 1.0.8 для Graphite 2 Pro Wireless
en.DriverDescription=Select the Graphite 2 Pro Wireless io Audio Center 1.0.8 installer
ru.DriverInstructions=Программа скачает открытый распаковщик и извлечёт из выбранного файла только драйвер и компоненты обработки звука. При установке звук может ненадолго прерваться.
en.DriverInstructions=Setup downloads an open-source extractor and imports only the audio driver and effects components from the selected file. Audio may briefly disconnect.
ru.DriverBadSetup=Выберите оригинальный файл io_graphite_2_pro_wireless_audio_center_x64_Setup_1.0.8.exe. Контрольная сумма выбранного файла не совпала.
en.DriverBadSetup=Select the original io_graphite_2_pro_wireless_audio_center_x64_Setup_1.0.8.exe. The selected file's checksum did not match.
ru.DriverExtractFail=Не удалось извлечь пакеты из оригинального установщика.
en.DriverExtractFail=Could not extract the packages from the original installer.
ru.DriverBadPackage=Проверка файла драйвера %1 не прошла.
en.DriverBadPackage=Driver file %1 failed verification.
ru.DriverInstallFail=Windows не завершила установку пакета %1. Код ошибки %2. Подробности в системном журнале setupapi.dev.log.
en.DriverInstallFail=Windows could not finish installing %1. Error code %2. See the system setupapi.dev.log.

[Code]
const
  IoHash = '4f4530548fae356fcf6274e096464ed5ac777b642b0183d271cebcc05aba5908';
  ExtractorURL = 'https://github.com/jrathlev/InnoUnpacker-Windows-GUI/releases/download/ui_2_2_14/innounp-2.zip';
  ExtractorHash = '078ddb005aa17e669f0b5545980bff92200f7401418174172dca0d75f9e5d8f0';
  BaseInf = 'Driver\WIN11\YZSTARENGINEPRO.Inf';
  ExtensionInf = 'APO\01_EXTENSION\CM2025_YZGHS_Ext.inf';
  EffectsInf = 'APO\02_APO\CM2025_YZGHS_APO.inf';

var
  DriverPage: TInputFileWizardPage;
  ExtractedRoot: String;
  RequiresRestart: Boolean;
  HasFailed: Boolean;

procedure InitializeWizard;
begin
  DriverPage := CreateInputFilePage(wpSelectDir, CustomMessage('DriverPage'),
    CustomMessage('DriverDescription'), CustomMessage('DriverInstructions'));
  DriverPage.Add('io Audio Center 1.0.8', 'Windows installer (*.exe)|*.exe', '.exe');
  DriverPage.Values[0] := ExpandConstant('{param:IOSETUP|}');
end;

function ExtractorArgument(Path: String): String;
begin
  Result := ' "{app}\' + Path + '"';
end;

procedure CheckDriverFile(RelativePath, Expected: String);
var
  Path: String;
begin
  Path := ExtractedRoot + RelativePath;
  if not FileExists(Path) then
    RaiseException(FmtMessage(CustomMessage('DriverBadPackage'), [RelativePath]));
  if CompareText(GetSHA256OfFile(Path), Expected) <> 0 then
    RaiseException(FmtMessage(CustomMessage('DriverBadPackage'), [RelativePath]));
  Log('Verified driver file: ' + RelativePath);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Original, InputCopy, ToolsDir, OutputDir, Args: String;
  ExitCode: Integer;
begin
  Result := '';
  Original := DriverPage.Values[0];
  InputCopy := ExpandConstant('{tmp}\io-audio-center.exe');
  ToolsDir := ExpandConstant('{tmp}\extractor');
  OutputDir := ExpandConstant('{tmp}\driver');
  ExtractedRoot := OutputDir + '\{app}\';
  try
    if not FileExists(Original) then RaiseException(CustomMessage('DriverBadSetup'));
    if not FileCopy(Original, InputCopy, False) then RaiseException(CustomMessage('DriverBadSetup'));
    if CompareText(GetSHA256OfFile(InputCopy), IoHash) <> 0 then
      RaiseException(CustomMessage('DriverBadSetup'));

    DownloadTemporaryFile(ExtractorURL, 'innounp-2.zip', ExtractorHash, nil);
    ForceDirectories(ToolsDir);
    ForceDirectories(OutputDir);
    ExtractArchive(ExpandConstant('{tmp}\innounp-2.zip'), ToolsDir, '', True, nil);

    Args := '-x -y -d"' + OutputDir + '" "' + InputCopy + '"' +
      ExtractorArgument(BaseInf) +
      ExtractorArgument('Driver\WIN11\yzstarenginepro.cat') +
      ExtractorArgument('Driver\WIN11\x64\YZ2025BTGHS.sys') +
      ExtractorArgument(ExtensionInf) +
      ExtractorArgument('APO\01_EXTENSION\CMExt.cat') +
      ExtractorArgument(EffectsInf) +
      ExtractorArgument('APO\02_APO\CMAPO.cat') +
      ExtractorArgument('APO\02_APO\CmApoIce.dll');
    if not Exec(ToolsDir + '\innounp.exe', Args, ToolsDir, SW_HIDE, ewWaitUntilTerminated, ExitCode) then
      RaiseException(CustomMessage('DriverExtractFail'));
    if ExitCode <> 0 then RaiseException(CustomMessage('DriverExtractFail'));

    CheckDriverFile(BaseInf, '8432a31822c3a114d1e8003aad46419e39aa391eb9e3fbb81f4098c76895d1bc');
    CheckDriverFile('Driver\WIN11\yzstarenginepro.cat', '63382d26a7cd73aa59688be2affa621025ca3557109c9dbf8ae15cad8d7d4c13');
    CheckDriverFile('Driver\WIN11\x64\YZ2025BTGHS.sys', '2cbe33c5ab134c36b7f8e0696b7fbe5ebe451bce9a38d90bddcf26c00737a19f');
    CheckDriverFile(ExtensionInf, 'af3fc514ae8d05b92b3657e900f54c5d3c65863213be2586c3ee4f2974ff6d59');
    CheckDriverFile('APO\01_EXTENSION\CMExt.cat', 'e798e4d99326d3e9674d318d43c4b75cb133ee10a87c7245d088a31a086338fd');
    CheckDriverFile(EffectsInf, 'a71de15df2cd4ca95829380b152493115c8f2789f24a4d0752498a02d2943402');
    CheckDriverFile('APO\02_APO\CMAPO.cat', '652d790659a8296c1d74c3908de2753b1f828bff20b2b6ebf51891c6b6e0b499');
    CheckDriverFile('APO\02_APO\CmApoIce.dll', 'a44ef5bb3efc6fee9e1f89048fc694a35417002221ae1c791e6c08d9e0a2a691');
  except
    Result := GetExceptionMessage;
  end;
end;

#ifndef TestPayload
function InstallPackage(RelativePath: String): Boolean;
var
  ExitCode: Integer;
begin
  ExitCode := -1;
  Result := Exec(ExpandConstant('{sys}\pnputil.exe'),
    '/add-driver "' + ExtractedRoot + RelativePath + '" /install',
    '', SW_HIDE, ewWaitUntilTerminated, ExitCode);
  Log(Format('%s returned %d', [RelativePath, ExitCode]));
  if Result and (ExitCode = 3010) then RequiresRestart := True;
  Result := Result and ((ExitCode = 0) or (ExitCode = 3010));
  if not Result then
  begin
    HasFailed := True;
    SuppressibleMsgBox(FmtMessage(CustomMessage('DriverInstallFail'), [RelativePath, IntToStr(ExitCode)]),
      mbError, MB_OK, IDOK);
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssPostInstall then exit;
  if not InstallPackage(BaseInf) then exit;
  if not InstallPackage(ExtensionInf) then exit;
  InstallPackage(EffectsInf);
end;

function NeedRestart: Boolean;
begin
  Result := RequiresRestart;
end;

function GetCustomSetupExitCode: Integer;
begin
  if HasFailed then Result := 20 else Result := 0;
end;
#endif
