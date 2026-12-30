@echo off
setlocal
cd /d "%~dp0"
set "TECHCRAFT_BREJO="
set "TECHCRAFT_GERAL_LAUNCH_MODE="
set "TECHCRAFT_GERAL_LAUNCH_ROOT="
for /f "tokens=1 delims==" %%V in ('set TECHCRAFT_QA_ 2^>nul') do set "%%V="
set "TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="
set "TECHCRAFT_END_NAVIO_EXIGIR="
set "TECHCRAFT_NASCENTES_NOVO_MUNDO="
set "TECHCRAFT_NASCENTES_RUNTIME_SESSION="
set "TECHCRAFT_UPDATE_URL=off"
if not exist "TechCraft-Modelos.exe" exit /b 1
if not exist "manifesto-modelos.json" exit /b 1
if not exist "approved-rigs-visual-root.txt" exit /b 1
if not exist "atualizador.txt" exit /b 1
findstr /x /c:"off" "atualizador.txt" >nul || exit /b 1
TechCraft-Modelos.exe
if errorlevel 1 pause
