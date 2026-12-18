@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
if not exist "mundos\qa-equipamento-do-cavalo\mundo.dvxl" (
  echo Extraia o pacote inteiro: mundo da bancada ausente.
  pause
  exit /b 1
)
set "TECHCRAFT_UPDATE_URL=off"
set "TECHCRAFT_QA_TERRENO="
set "TECHCRAFT_QA_CIDADE_STREAMING_ROOT="
set "TECHCRAFT_QA_PHANTOM_ROOT="
"TechCraft-Cavalo.exe"
if errorlevel 1 pause
