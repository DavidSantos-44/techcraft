@echo off
setlocal DisableDelayedExpansion
if /i "%~1"=="-MundoNovo" goto livre
choice /C TN /N /M "T - Testes da previa   N - Mundo novo livre: "
if errorlevel 3 exit /b 1
if errorlevel 2 goto livre
if errorlevel 1 goto testes
exit /b 1
:livre
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Geral.ps1" -MundoNovo
goto resultado
:testes
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Geral.ps1"
:resultado
if errorlevel 1 (
  pause
  exit /b 1
)
