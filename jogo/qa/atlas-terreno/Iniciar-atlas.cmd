@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
if "%~1:%~2"=="procedural:A" goto :modo
if "%~1:%~2"=="original:B" goto :modo
exit /b 2
:modo
set "TECHCRAFT_QA_TERRENO=%~1"
set "TECHCRAFT_UPDATE_URL=off"
set "REFERENCIA="
if defined TECHCRAFT_JAVA_REF if exist "%TECHCRAFT_JAVA_REF%" set "REFERENCIA=%TECHCRAFT_JAVA_REF%"
if not defined REFERENCIA if exist "%APPDATA%\.minecraft\versions\1.21.1\1.21.1.jar" set "REFERENCIA=%APPDATA%\.minecraft\versions\1.21.1\1.21.1.jar"
if not defined REFERENCIA (
  echo Minecraft Java 1.21.1 nao encontrado. Abra a instalacao 1.21.1 no launcher do Minecraft.
  echo Nenhuma textura foi trocada e nenhuma medicao foi feita.
  pause
  exit /b 3
)
set "TEXTURAS_MINECRAFT=%REFERENCIA%"
set "DADOS_MINECRAFT=%REFERENCIA%"
set "RUN=Resultados\%~2-%RANDOM%-%RANDOM%"
if exist "%RUN%" exit /b 5
mkdir "%RUN%" || exit /b 5
copy /y "techcraft-atlas.exe" "%RUN%\techcraft-atlas.exe" >nul || exit /b 5
copy /y "atualizador.txt" "%RUN%\atualizador.txt" >nul || exit /b 5
xcopy /e /i /q "mundos-qa" "%RUN%\mundos" >nul || exit /b 5
cd /d "%~dp0%RUN%" || exit /b 5
echo Aguarde sem mover a camera; o titulo do jogo indica quando terminar.
echo Resultado em "%CD%\resultado-atlas.txt"
".\techcraft-atlas.exe"
if errorlevel 1 (
  echo A medicao nao foi concluida. Verifique o arquivo jogo.log desta pasta.
  pause
  exit /b 6
)
endlocal
