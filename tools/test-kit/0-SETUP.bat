@echo off
call "%~dp0_env.bat"
echo [1/2] Installing Python + AI worker (first time downloads ~50 MB)...
tools\uv.exe sync --project ai-worker || (echo SETUP FAILED & pause & exit /b 1)
echo [2/2] Checking FFmpeg...
ffmpeg -hide_banner -version | findstr /b "ffmpeg version"
echo.
echo Setup OK for machine %M%. Next: double-click 1-AUTO-TESTS.bat
pause
