@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Desempenho-Geral39.ps1"
if errorlevel 1 (
  echo O modo opcional nao abriu. O jogo normal continua disponivel.
  pause
  exit /b 1
)
exit /b 0
