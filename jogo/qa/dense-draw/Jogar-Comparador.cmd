@echo off
setlocal
cd /d "%~dp0"
for /f "tokens=1 delims==" %%V in ('set TECHCRAFT_ 2^>nul') do set "%%V="
set "TECHCRAFT_UPDATE_URL=off"
echo A - apresentacao normal; B - Immediate se suportada.
echo Use somente as duas salas novas. Enter e clique no mundo; aguarde o fechamento.
pushd "A\qa-dense-draw-profile" || exit /b 1
TechCraft-Perf-QA.exe --techcraft-qa-dense-draw-a
if errorlevel 1 exit /b 1
popd
pushd "B\qa-dense-draw-profile" || exit /b 1
TechCraft-Perf-QA.exe --techcraft-qa-dense-draw-b
if errorlevel 1 exit /b 1
popd
echo Resultados em A e B. Nenhum mundo foi salvo.
