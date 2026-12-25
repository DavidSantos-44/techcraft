@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
if "%~1"=="--check" (
  powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0Jogar-End-Procedural.ps1" -CheckOnly
  if errorlevel 1 exit /b 1
  exit /b 0
)
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-End-Procedural.ps1"
if errorlevel 1 (
  echo O End procedural nao abriu. O jogo normal continua disponivel.
  if not "%TECHCRAFT_G39_SMOKE%"=="1" pause
  exit /b 1
)
exit /b 0
