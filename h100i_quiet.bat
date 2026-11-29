@echo off
net session >nul 2>&1 || (powershell -NoProfile -Command "Start-Process '%~f0' -Verb RunAs" & exit /b)
cd /d "%~dp0"
echo Stopping the Corsair service (while running it writes back its own curve)...
net stop CorsairService >nul 2>&1
timeout /t 2 /nobreak >nul
target\release\gearhub.exe aio-quiet > "%~dp0h100i_result.txt" 2>&1
type "%~dp0h100i_result.txt"
echo.
echo NOTE: the Corsair service is left STOPPED. After a reboot it starts again and
echo writes back Corsair's old curve, unless GearHub stops it from Settings.
echo To go back: h100i_restore_corsair.bat
pause
