@echo off
net session >nul 2>&1 || (powershell -NoProfile -Command "Start-Process '%~f0' -Verb RunAs" & exit /b)
cd /d "%~dp0"
echo Stopping the Corsair service temporarily (cooler settings are kept, pump and fans keep running)...
net stop CorsairService >nul 2>&1
timeout /t 2 /nobreak >nul
echo.
target\release\gearhub.exe aio > "%~dp0h100i_result.txt" 2>&1
type "%~dp0h100i_result.txt"
echo.
echo Restarting the Corsair service...
net start CorsairService >nul 2>&1
sc query CorsairService | find "STATE"
echo.
echo Done. The result was also saved to h100i_result.txt.
pause
