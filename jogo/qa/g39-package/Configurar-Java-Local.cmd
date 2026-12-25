@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Configurar-Java-Local.ps1"
if errorlevel 1 echo Nao foi possivel configurar a instalacao Java.
pause
