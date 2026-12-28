@echo off
setlocal
cd /d "%~dp0"
for /f "tokens=1 delims==" %%V in ('set TECHCRAFT_ 2^>nul') do set "%%V="
if not exist "Vaca-QA\Jogar-Vaca-QA.cmd" exit /b 1
call "%~dp0Vaca-QA\Jogar-Vaca-QA.cmd"
