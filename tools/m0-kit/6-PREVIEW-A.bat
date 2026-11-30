@echo off
call "%~dp0_env.bat"
if not exist preview-a\media\v1_9x16_h264.mp4 (
  echo Generating test videos (first time, ~3 minutes)...
  powershell -NoProfile -ExecutionPolicy Bypass -File spikes\preview-common\make_test_project.ps1 -Out "%KIT%preview-a\media"
)
start "preview server" tools\uv.exe run --project ai-worker python scripts\serve_preview.py "%KIT%preview-a" 4173
timeout /t 3 >nul
start msedge "http://localhost:4173/?aspect=9x16&codec=h264&hw=prefer-hardware&seconds=60&seeks=100"
echo When the page shows results (about 2 minutes), copy the JSON text into results\preview-a-9x16-%M%.txt
echo Then press a key to run the 16:9 test.
pause
start msedge "http://localhost:4173/?aspect=16x9&codec=h264&hw=prefer-hardware&seconds=60&seeks=100"
echo Copy that JSON into results\preview-a-16x9-%M%.txt then close the "preview server" window.
pause
