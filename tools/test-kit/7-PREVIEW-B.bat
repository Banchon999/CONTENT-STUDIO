@echo off
call "%~dp0_env.bat"
echo Running frame-transfer test (about 15 s, a window will open and close by itself)...
set "ACS_SPIKE=preview-b"
set "ACS_STARTUP_LOG=%KIT%results\preview-b-%M%.jsonl"
start /wait "" bin\acs-desktop.exe
type results\preview-b-%M%.jsonl
pause
