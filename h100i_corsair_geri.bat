@echo off
net session >nul 2>&1 || (powershell -NoProfile -Command "Start-Process '%~f0' -Verb RunAs" & exit /b)
chcp 65001 >nul
echo Corsair servisi yeniden baslatiliyor (kendi fan egrisini geri yazar)...
net start CorsairService >nul 2>&1
sc query CorsairService | find "STATE"
pause
