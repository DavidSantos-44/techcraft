@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
if "%~1"=="--check" (
  powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0Jogar-Bussola-Geral41.ps1" -CheckOnly
  if errorlevel 1 exit /b 1
  exit /b 0
)
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Bussola-Geral41.ps1"
if errorlevel 1 (
  echo Modo R nao abriu. Os outros modos continuam disponiveis.
  if not "%TECHCRAFT_G41_SMOKE%"=="1" pause
  exit /b 1
)
exit /b 0
