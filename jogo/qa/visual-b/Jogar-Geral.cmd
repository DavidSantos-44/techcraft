@echo off
setlocal DisableDelayedExpansion
if /i "%~1"=="-MundoNovo" goto livre
if /i "%~1"=="-NascentesPiloto" goto nascentes
choice /C TNS /N /M "T - Testes   N - Mundo livre   S - Nascentes (piloto): "
if errorlevel 4 exit /b 1
if errorlevel 3 goto nascentes
if errorlevel 2 goto livre
if errorlevel 1 goto testes
exit /b 1
:nascentes
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Geral.ps1" -NascentesPiloto
goto resultado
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
