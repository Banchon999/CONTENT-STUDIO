@echo off
call "%~dp0_env.bat"
echo [1/2] Edge TTS speed test (needs internet)...
tools\uv.exe run --project ai-worker pytest -m live ai-worker\tests\tts\test_edge_live.py -s > results\tts-live-%M%.txt 2>&1
type results\tts-live-%M%.txt | findstr /i "RESULT passed failed"
echo [2/2] Making voice samples for listening...
tools\uv.exe run --project ai-worker python spikes\tts-bakeoff\run_bakeoff.py > results\tts-bakeoff-%M%.txt 2>&1
type results\tts-bakeoff-%M%.txt
echo Listen to the mp3 files and score them in spikes\tts-bakeoff\rubric.md
start "" "%KIT%spikes\tts-bakeoff\out\edge"
pause
