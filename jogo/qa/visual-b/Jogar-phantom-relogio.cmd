@echo off
setlocal DisableDelayedExpansion
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar.ps1" -PhantomClock
if errorlevel 1 (
  pause
  exit /b 1
)
