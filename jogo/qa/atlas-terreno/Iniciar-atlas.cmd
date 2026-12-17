@echo off
setlocal DisableDelayedExpansion
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Iniciar-atlas.ps1" -Mode "%~1" -Side "%~2"
if errorlevel 1 (
  pause
  exit /b 1
)
