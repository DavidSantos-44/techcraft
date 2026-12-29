@echo off
setlocal EnableExtensions DisableDelayedExpansion
if not "%~1"=="" exit /b 1
for /f "tokens=1 delims==" %%V in ('set TECHCRAFT_ 2^>nul') do set "%%V="
set "MINECRAFT_HOME="
set "TECHCRAFT_UPDATE_URL=off"
set "TEXTURAS_MINECRAFT=off"
set "DADOS_MINECRAFT=off"
set "SONS_MINECRAFT=off"
set "JOGO_SEM_PAUSA=1"
set "TECHCRAFT_GERAL_LAUNCH_MODE=MLC"
set "TECHCRAFT_QA_MAP_APP_LIVE_CRAFT=1"
set "TECHCRAFT_MAP_LIVE_CRAFT_CAPTURE=0"
pushd "%~dp0qa-map-app-live-craft" || exit /b 1
set "TECHCRAFT_GERAL_LAUNCH_ROOT=%CD%"
powershell.exe -NoLogo -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $root=(Get-Location).ProviderPath; $exe=Join-Path (Split-Path -Parent $root) 'TechCraft.exe'; $p=Start-Process -PassThru -NoNewWindow -FilePath $exe -WorkingDirectory $root -ArgumentList '--techcraft-map-app-live-craft'; Write-Output ('MLC_LAUNCHER_CHILD_PID='+$p.Id); $p.WaitForExit(); exit $p.ExitCode"
set "MLC_EXIT=%ERRORLEVEL%"
popd
exit /b %MLC_EXIT%
