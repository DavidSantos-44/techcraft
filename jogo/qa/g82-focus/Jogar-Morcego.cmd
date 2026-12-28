@echo off
setlocal
cd /d "%~dp0"
if "%~1"=="" (
  powershell.exe -NoProfile -File "%~dp0Morcego-T\Jogar-Morcego.ps1"
) else (
  powershell.exe -NoProfile -File "%~dp0Morcego-T\Jogar-Morcego.ps1" -ArteLocal "%~1"
)
if errorlevel 1 pause
