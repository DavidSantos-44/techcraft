@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Cortador-Geral40.ps1"
if errorlevel 1 (
  if not "%TECHCRAFT_G41_SMOKE%"=="1" pause
  exit /b 1
)
exit /b 0
