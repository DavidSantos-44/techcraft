@echo off
setlocal
set "ERRORLEVEL="
cd /d "%~dp0" || (echo SURV_PHYSICAL_LAUNCHER_REFUSED cwd & exit /b 1)
set "TECHCRAFT_BREJO="
set "TECHCRAFT_GERAL_LAUNCH_MODE="
set "TECHCRAFT_GERAL_LAUNCH_ROOT="
for /f "tokens=1 delims==" %%V in ('set TECHCRAFT_QA_ 2^>nul') do set "%%V="
set "TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="
set "TECHCRAFT_END_NAVIO_EXIGIR="
set "TECHCRAFT_NASCENTES_NOVO_MUNDO="
set "TECHCRAFT_NASCENTES_RUNTIME_SESSION="
set "TECHCRAFT_ECOSSISTEMA="
set "TECHCRAFT_MALHA_PARCIAL="
set "TECHCRAFT_UPDATE_URL=off"
if not exist "TechCraft-Sobrevivencia-Teste.exe" (echo SURV_PHYSICAL_LAUNCHER_REFUSED executable_missing & exit /b 1)
if not exist "manifesto-sobrevivencia-teste.json" (echo SURV_PHYSICAL_LAUNCHER_REFUSED manifest_missing & exit /b 1)
if not exist "qa-survival-infestation-root.txt" (echo SURV_PHYSICAL_LAUNCHER_REFUSED root_missing & exit /b 1)
if not exist "atualizador.txt" (echo SURV_PHYSICAL_LAUNCHER_REFUSED updater_missing & exit /b 1)
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "foreach($f in @('TechCraft-Sobrevivencia-Teste.exe','manifesto-sobrevivencia-teste.json')){$p=Get-Item -LiteralPath $f -ErrorAction Stop;if($p.PSIsContainer -or (($p.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0)){exit 1}};exit 0"
if errorlevel 1 (echo SURV_PHYSICAL_LAUNCHER_REFUSED nonregular_player_or_manifest & exit /b 1)
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$p=Get-Item -LiteralPath 'qa-survival-infestation-root.txt' -ErrorAction Stop;if($p.PSIsContainer -or (($p.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) -or ([Convert]::ToBase64String([IO.File]::ReadAllBytes($p.FullName)) -cne 'VEVDSENSQUZUIFNVUlZJVkFMIElORkVTVEFUSU9OIEFVVEhPUiAxCg==')){exit 1};exit 0"
if errorlevel 1 (echo SURV_PHYSICAL_LAUNCHER_REFUSED root_exact & exit /b 1)
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$p=Get-Item -LiteralPath 'atualizador.txt' -ErrorAction Stop;if($p.PSIsContainer -or (($p.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) -or ([Convert]::ToBase64String([IO.File]::ReadAllBytes($p.FullName)) -cne 'b2ZmCg==')){exit 1};exit 0"
if errorlevel 1 (echo SURV_PHYSICAL_LAUNCHER_REFUSED updater_exact_off & exit /b 1)
echo SURV_PHYSICAL_LAUNCHER_OK exact_root=1 updater_off=1
".\TechCraft-Sobrevivencia-Teste.exe"
set "TECHCRAFT_SURV_RC=%errorlevel%"
if not "%TECHCRAFT_SURV_RC%"=="0" (
    echo SURV_PHYSICAL_LAUNCHER_EXE_FAILURE exit=%TECHCRAFT_SURV_RC%
    if not "%JOGO_SEM_PAUSA%"=="1" pause
)
exit /b %TECHCRAFT_SURV_RC%
