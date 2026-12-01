@echo off
call "%~dp0_env.bat"
echo === Machine %M% : automatic measurements (about 5-10 minutes) ===
echo [1/5] Pack / Unpack 2 GB ...
bin\pack-bench.exe --machine %M% > results\pack-%M%.json & type results\pack-%M%.json
echo [2/5] App startup x10 ...
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure.ps1 -Machine %M% -Exe "%KIT%bin\acs-desktop.exe" -OutDir "%KIT%results"
echo [3/5] Export 60 s 9:16 clip ...
bin\render-bench.exe --machine %M% > results\render-%M%.json & type results\render-%M%.json
echo [4/5] Thai subtitle fonts ...
bin\font_check.exe "%KIT%results\fonts-%M%" > results\fonts-%M%.jsonl & type results\fonts-%M%.jsonl
echo [5/5] Encoder list ...
ffmpeg -hide_banner -encoders > results\encoders-%M%.txt
echo.
echo Done. Please LOOK at the pictures in results\fonts-%M% (are Thai tone marks correct?)
start "" "%KIT%results\fonts-%M%"
pause
