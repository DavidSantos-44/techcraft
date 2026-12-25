@echo off
setlocal
if /i "%~1"=="--check" (
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Compoteira-Geral43.ps1" -CheckOnly
) else (
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Compoteira-Geral43.ps1"
)
if errorlevel 1 (
  echo Compoteira P recusada. Os demais testes continuam disponiveis.
  pause
  exit /b 1
)
