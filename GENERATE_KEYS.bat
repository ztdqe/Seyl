@echo off
setlocal
cd /d "%~dp0"
where py.exe >nul 2>nul
if errorlevel 1 (
  python scripts\sign_release.py generate
) else (
  py -3 scripts\sign_release.py generate
)
set "result=%errorlevel%"
pause
exit /b %result%
