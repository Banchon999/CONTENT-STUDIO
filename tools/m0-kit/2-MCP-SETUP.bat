@echo off
call "%~dp0_env.bat"
bin\acs-studio-dev.exe setup --data "%KIT%mcp-dev"
echo Open each file in the folder that just opened and follow it for that AI app.
start "" "%KIT%mcp-dev\mcp-configs"
pause
