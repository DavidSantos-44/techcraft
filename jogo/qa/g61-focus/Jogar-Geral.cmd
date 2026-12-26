@echo off
setlocal
cd /d "%~dp0"
if not exist "TechCraft.exe" (
  echo TechCraft.exe ausente.
  pause
  exit /b 1
)
if not exist "atualizador.txt" (
  echo Arquivo atualizador.txt ausente.
  pause
  exit /b 1
)
TechCraft.exe
if errorlevel 1 pause
