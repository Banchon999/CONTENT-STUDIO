@echo off
call "%~dp0_env.bat"
echo === M1 self-check (about 1 minute) ===
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\m1-selfcheck.ps1 -Kit "%KIT%." -OutDir "%KIT%results\m1-%M%"
echo.
echo Screenshot: results\m1-%M%\app-e2e.png
start "" "%KIT%results\m1-%M%"
pause
