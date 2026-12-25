@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
:menu
cls
echo TechCraft - testes da previa geral
echo 1 - Jogo normal: toca-discos, molduras, aldeia, condutor
echo 2 - Salas de golem, rebolo e outras novidades
echo 3 - Cortador de pedra
echo 4 - Bussola de recuperacao
echo 5 - Estante entalhada
echo 6 - Comparador de desempenho opcional
echo Q - Sair
choice /C 123456Q /N /M "Escolha: "
if errorlevel 7 exit /b 0
if errorlevel 6 (call Medir-Desempenho.cmd & goto menu)
if errorlevel 5 (call Testar-Estante.cmd & goto menu)
if errorlevel 4 (call Testar-Bussola.cmd & goto menu)
if errorlevel 3 (call Testar-Cortador.cmd & goto menu)
if errorlevel 2 (call Testar-Novidades.cmd & goto menu)
if errorlevel 1 (call Jogar-Geral.cmd & goto menu)
exit /b 0
