@echo off
setlocal
set "ERRORLEVEL="
cd /d "%~dp0" || (echo COMPOSITE_LAUNCHER_REFUSED cwd & exit /b 1)
set "TECHCRAFT_BREJO="
set "TECHCRAFT_GERAL_LAUNCH_MODE="
set "TECHCRAFT_GERAL_LAUNCH_ROOT="
for /f "tokens=1 delims==" %%V in ('set TECHCRAFT_QA_ 2^>nul') do set "%%V="
set "TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="
set "TECHCRAFT_END_NAVIO_EXIGIR="
set "TECHCRAFT_NASCENTES_NOVO_MUNDO="
set "TECHCRAFT_NASCENTES_RUNTIME_SESSION="
set "TECHCRAFT_UPDATE_URL=off"
if not exist "TechCraft-Modelos.exe" (echo COMPOSITE_LAUNCHER_REFUSED executable & exit /b 1)
if not exist "manifesto-modelos.json" (echo COMPOSITE_LAUNCHER_REFUSED manifest & exit /b 1)
if not exist "approved-rigs-visual-root.txt" (echo COMPOSITE_LAUNCHER_REFUSED root_marker & exit /b 1)
if not exist "atualizador.txt" (echo COMPOSITE_LAUNCHER_REFUSED updater_missing & exit /b 1)
rem Exact bytes off followed by LF, not a line-oriented FINDSTR match.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$p=Get-Item -LiteralPath 'atualizador.txt' -ErrorAction Stop; if($p.PSIsContainer -or (($p.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) -or ([Convert]::ToBase64String([IO.File]::ReadAllBytes($p.FullName)) -cne 'b2ZmCg==')) { exit 1 }; exit 0"
if errorlevel 1 (echo COMPOSITE_LAUNCHER_REFUSED updater_exact_bytes & exit /b 1)
echo COMPOSITE_LAUNCHER_PREFLIGHT_OK updater_exact_off=1
TechCraft-Modelos.exe
set "TECHCRAFT_MODELOS_RC=%errorlevel%"
if not "%TECHCRAFT_MODELOS_RC%"=="0" (
    echo COMPOSITE_LAUNCHER_EXE_FAILURE exit=%TECHCRAFT_MODELOS_RC%
    if not "%JOGO_SEM_PAUSA%"=="1" pause
)
exit /b %TECHCRAFT_MODELOS_RC%
