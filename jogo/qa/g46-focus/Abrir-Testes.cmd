@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
:menu
cls
echo TechCraft - previa focada
echo 1 - Jogo normal
echo 2 - Novos testes: morcego, endermite, trela de lhama
echo 3 - Bussola de recuperacao corrigida
echo 0 - Localizar instalacao Java se necessario
echo Q - Sair
choice /C 1230Q /N /M "Escolha: "
if errorlevel 5 exit /b 0
if errorlevel 4 (call Configurar-Java-Local.cmd & goto menu)
if errorlevel 3 (call Testar-Bussola.cmd & goto menu)
if errorlevel 2 (call Testar-Novidades.cmd & goto menu)
if errorlevel 1 (call Jogar-Geral.cmd & goto menu)
exit /b 0
