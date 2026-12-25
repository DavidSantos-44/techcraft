@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
:menu
cls
echo TechCraft - previa Geral 48 focada
echo 1 - Jogo normal
echo 2 - End procedural: distribuicao corrigida das ilhas
echo 0 - Localizar instalacao Java se necessario
echo Q - Sair
choice /C 120Q /N /M "Escolha: "
if errorlevel 4 exit /b 0
if errorlevel 3 (call Configurar-Java-Local.cmd & goto menu)
if errorlevel 2 (call Jogar-End-Procedural.cmd & goto menu)
if errorlevel 1 (call Jogar-Geral.cmd & goto menu)
exit /b 0
