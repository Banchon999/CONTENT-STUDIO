@echo off
call "%~dp0_env.bat"
bin\acs-studio-dev.exe status --data "%KIT%mcp-dev" > results\mcp-status-%M%.txt
type results\mcp-status-%M%.txt
pause
