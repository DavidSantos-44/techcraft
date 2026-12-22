@echo off
setlocal DisableDelayedExpansion
if /i "%~1"=="-MundoNovo" goto livre
if /i "%~1"=="-NascentesPiloto" goto nascentes
if /i "%~1"=="-MalhaAB" goto malha
choice /C TNSM /N /M "T - Testes   N - Mundo livre   S - Nascentes (piloto)   M - Malha A/B: "
if errorlevel 5 exit /b 1
if errorlevel 4 goto malha
if errorlevel 3 goto nascentes
if errorlevel 2 goto livre
if errorlevel 1 goto testes
exit /b 1
:malha
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Geral.ps1" -MalhaAB
goto resultado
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
