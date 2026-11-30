@echo off
call "%~dp0_env.bat"
echo Keep this window open while you test the AI apps. Close it to test "Studio not running".
bin\acs-studio-dev.exe serve --data "%KIT%mcp-dev"
