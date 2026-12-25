@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Mundo-Novo-G42.ps1" %*
if errorlevel 1 (
  echo Nao foi possivel abrir Mundo Novo. Jogar-Geral continua disponivel.
  pause
  exit /b 1
)
exit /b 0
