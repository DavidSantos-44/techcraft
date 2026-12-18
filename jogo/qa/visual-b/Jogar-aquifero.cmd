@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
for %%W in (qa-aquifero-1-antes qa-aquifero-2-depois) do (
  if not exist "mundos\%%W\mundo.dvxl" (
    echo Extraia o pacote inteiro: as duas bancadas precisam estar presentes.
    pause
    exit /b 1
  )
)
set "TECHCRAFT_UPDATE_URL=off"
set "TECHCRAFT_QA_TERRENO="
set "TECHCRAFT_QA_CIDADE_STREAMING_ROOT="
set "TECHCRAFT_QA_PHANTOM_ROOT="
"TechCraft-Aquifero-QA.exe"
if errorlevel 1 pause
