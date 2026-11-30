@echo off
cd /d "%~dp0"
node register-online.cjs
if errorlevel 1 goto failed
start "" "%~dp0online\AI-Interactive-Lab.pptx"
exit /b 0
:failed
echo Add-in registration failed. Please copy the error above.
pause
exit /b 1
