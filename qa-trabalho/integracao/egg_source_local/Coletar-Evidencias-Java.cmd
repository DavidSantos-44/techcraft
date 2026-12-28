@echo off
setlocal
if not exist "%~dp0LocalEggEvidence.exe" (
  echo INSUFFICIENT
  exit /b 3
)
"%~dp0LocalEggEvidence.exe" %*
exit /b %errorlevel%
