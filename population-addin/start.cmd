@echo off
cd /d "%~dp0"
echo Starting the Population PowerPoint add-in...
call npm.cmd run certs
if errorlevel 1 goto failed
call npm.cmd run build
if errorlevel 1 goto failed
call npm.cmd start
if errorlevel 1 goto failed
echo Keep the local server running while using the add-in.
pause
exit /b 0
:failed
echo Setup failed. Please copy the error above for troubleshooting.
pause
exit /b 1
