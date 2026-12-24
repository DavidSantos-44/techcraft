@echo off
setlocal DisableDelayedExpansion
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar.ps1" -CidadeStreaming -NavioPrimeiro
if errorlevel 1 (
  pause
  exit /b 1
)
