@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
if not exist "%~dp0TechCraft-G37-R1.exe" (
  echo Extraia o ZIP inteiro antes de jogar.
  pause
  exit /b 1
)
if not exist "%~dp0atualizador.txt" (
  echo Pacote incompleto: atualizador.txt ausente.
  pause
  exit /b 1
)
for /f "tokens=1 delims==" %%V in ('set TECHCRAFT_QA_ 2^>nul') do set "%%V="
set "TECHCRAFT_GERAL_LAUNCH_MODE="
set "TECHCRAFT_GERAL_LAUNCH_ROOT="
set "TECHCRAFT_NASCENTES_RUNTIME_SESSION="
set "TECHCRAFT_END_NAVIO_NOVOS_MUNDOS="
set "TECHCRAFT_END_NAVIO_EXIGIR="
set "TECHCRAFT_NASCENTES_NOVO_MUNDO="
set "TECHCRAFT_MALHA_PARCIAL="
set "TECHCRAFT_ENTITY_FACE_ARRAY="
set "TECHCRAFT_PERF_HUD_EXATO="
set "TECHCRAFT_PERF_VISIBLE_QUEUE="
set "TECHCRAFT_PERF_FRUSTUM_MASK="
set "TECHCRAFT_UPDATE_URL=off"
set "JOGO_SEM_PAUSA=1"
rem O ZIP local de David tem prioridade explicita. Sem ZIP, o jogo procura a instalacao local e permite fallback.
if exist "%~dp0textures.zip" set "TEXTURAS_MINECRAFT=%~dp0textures.zip"
if "%~1"=="--check" (
  "%~dp0TechCraft-G37-R1.exe" --techcraft-launch-root-check
  if errorlevel 1 exit /b 1
  exit /b 0
)
"%~dp0TechCraft-G37-R1.exe"
if errorlevel 1 (
  echo O jogo nao abriu: o arquivo jogo.log foi preservado nesta pasta.
  if not "%TECHCRAFT_G37_SMOKE%"=="1" pause
  exit /b 1
)
exit /b 0
