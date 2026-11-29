@echo off
net session >nul 2>&1 || (powershell -NoProfile -Command "Start-Process '%~f0' -Verb RunAs" & exit /b)
echo Restarting the Corsair service (it writes back its own fan curve)...
net start CorsairService >nul 2>&1
sc query CorsairService | find "STATE"
pause
