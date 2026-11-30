@echo off
cd /d "%~dp0"
call node_modules\.bin\office-addin-dev-settings.cmd register online\website.xml
if errorlevel 1 exit /b 1
start "" "%~dp0online\AI-Website.pptx"
