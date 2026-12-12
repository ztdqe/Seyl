@echo off
setlocal
cd /d "%~dp0"
set "folder=%~1"
if not defined folder set "folder=%~dp0release-out"
where py.exe >nul 2>nul
if errorlevel 1 (
  python scripts\sign_release.py verify "%folder%"
) else (
  py -3 scripts\sign_release.py verify "%folder%"
)
set "result=%errorlevel%"
pause
exit /b %result%
