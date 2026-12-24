@echo off
setlocal DisableDelayedExpansion
set "TECHCRAFT_QA_SHULKER_ROOT=%~dp0."
call "%~dp0Jogar.cmd"
exit /b %errorlevel%
