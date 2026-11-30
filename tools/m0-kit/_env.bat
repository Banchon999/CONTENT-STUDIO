@echo off
chcp 65001 >nul
cd /d "%~dp0"
set "KIT=%~dp0"
set "PATH=%KIT%ffmpeg\bin;%KIT%tools;%PATH%"
set "UV_PROJECT=%KIT%ai-worker"
if not exist results mkdir results
if not exist results\machine.txt (
  set /p M=Which machine is this? Type G (NVIDIA) or C (Intel) then Enter: 
  call echo %%M%%> results\machine.txt
)
set /p M=<results\machine.txt
