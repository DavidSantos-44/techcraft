@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
title TechCraft Geral 50 - Vista direta do End
echo TechCraft Geral 50 - abrindo diretamente a cidade e o navio do End.
echo Se a instalacao Java nao for localizada, execute Configurar-Java-Local.cmd.
call Jogar-End-Procedural.cmd
exit /b %errorlevel%
