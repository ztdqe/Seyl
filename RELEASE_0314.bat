@echo off
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0RELEASE_0314.ps1"
set "RESULT=%ERRORLEVEL%"
pause
exit /b %RESULT%
