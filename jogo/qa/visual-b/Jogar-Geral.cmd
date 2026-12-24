@echo off
setlocal DisableDelayedExpansion
if /i "%~1"=="-MundoNovo" goto livre
if /i "%~1"=="-NascentesPiloto" goto nascentes
if /i "%~1"=="-MalhaAB" goto malha
if /i "%~1"=="-CortadorQA" goto cortador
if not exist "%~dp0TechCraft-Stonecutter.exe" goto menulegado
set "TC_GERAL_MENU_ROOT=%~dp0"
powershell.exe -NoLogo -NoProfile -Command "try { $m=ConvertFrom-Json (Get-Content -LiteralPath (Join-Path $env:TC_GERAL_MENU_ROOT 'previa-manifesto.json') -Raw); if($m.tipo -ceq 'previa-geral-29' -and $m.sha256_stonecutter -match '^[0-9a-f]{64}$'){exit 0};exit 1 } catch {exit 1}"
if errorlevel 1 goto menulegado
set "TC_GERAL_MENU_ROOT="
choice /C TNSMC /N /M "T - Testes   C - Cortador de pedra (QA)   N - Mundo livre   S - Nascentes (piloto)   M - Malha A/B: "
if errorlevel 6 exit /b 1
if errorlevel 5 goto cortador
if errorlevel 4 goto malha
if errorlevel 3 goto nascentes
if errorlevel 2 goto livre
if errorlevel 1 goto testes
exit /b 1
:menulegado
choice /C TNSM /N /M "T - Testes   N - Mundo livre   S - Nascentes (piloto)   M - Malha A/B: "
if errorlevel 5 exit /b 1
if errorlevel 4 goto malha
if errorlevel 3 goto nascentes
if errorlevel 2 goto livre
if errorlevel 1 goto testes
exit /b 1
:cortador
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Geral.ps1" -CortadorQA
goto resultado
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
