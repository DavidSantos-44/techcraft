@echo off
setlocal DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
:menu
cls
echo TechCraft - testes da previa geral
echo 1 - Jogo normal: toca-discos, molduras, aldeia, condutor
echo 2 - Salas de golem, rebolo, comercio e trela de lhama
echo 3 - Cortador de pedra
echo 4 - Bussola de recuperacao
echo 5 - Estante entalhada: quatro faces, fabricar, colocar, quebrar
echo 6 - Comparador de desempenho opcional
echo 7 - Mundo novo: cidade/navio do End com seu Java local
echo 8 - Comparador de relight H-A/H-B opcional
echo 9 - Compoteira: duas salas, funis automaticos e mineracao
echo 0 - Localizar instalacao Java se o CurseForge estiver em outra pasta
echo Q - Sair
choice /C 1234567890Q /N /M "Escolha: "
if errorlevel 11 exit /b 0
if errorlevel 10 (call Configurar-Java-Local.cmd & goto menu)
if errorlevel 9 (call Testar-Compoteira-Dual.cmd & goto menu)
if errorlevel 8 (call Testar-Luz-Geral42.cmd & goto menu)
if errorlevel 7 (call Testar-Mundo-Novo.cmd & goto menu)
if errorlevel 6 (call Medir-Desempenho.cmd & goto menu)
if errorlevel 5 (call Testar-Estante.cmd & goto menu)
if errorlevel 4 (call Testar-Bussola.cmd & goto menu)
if errorlevel 3 (call Testar-Cortador.cmd & goto menu)
if errorlevel 2 (call Testar-Novidades.cmd & goto menu)
if errorlevel 1 (call Jogar-Geral.cmd & goto menu)
exit /b 0
