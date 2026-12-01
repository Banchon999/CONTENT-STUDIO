@echo off
call "%~dp0_env.bat"
rem Opens AI Content Studio with the kit's FFmpeg and AI worker. Your projects go to Documents\AI Content Studio.
start "" "%KIT%bin\acs-desktop.exe"
