@echo off
call "%~dp0_env.bat"
powershell -NoProfile -Command "Compress-Archive -Force -Path '%KIT%results\*' -DestinationPath '%KIT%results-%M%.zip'"
echo Created results-%M%.zip - send this file (or paste the .json/.txt contents) back in the chat.
explorer /select,"%KIT%results-%M%.zip"
pause
