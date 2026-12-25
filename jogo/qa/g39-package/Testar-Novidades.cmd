@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
if "%~1"=="--check" (
  powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0Jogar-Testes-Geral39.ps1" -CheckOnly
  if errorlevel 1 exit /b 1
  exit /b 0
)
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Testes-Geral39.ps1"
if errorlevel 1 (
  echo O modo opcional nao abriu. O jogo normal continua disponivel.
  if not "%TECHCRAFT_G40_SMOKE%"=="1" pause
  exit /b 1
)
exit /b 0
