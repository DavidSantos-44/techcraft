@echo off
setlocal DisableDelayedExpansion
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-End-Nativo.ps1"
if errorlevel 1 (
  pause
  exit /b 1
)
