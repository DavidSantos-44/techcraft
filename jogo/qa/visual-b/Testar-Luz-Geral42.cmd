@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Jogar-Luz-AB.ps1"
if errorlevel 1 pause
