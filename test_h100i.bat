@echo off
net session >nul 2>&1 || (powershell -NoProfile -Command "Start-Process '%~f0' -Verb RunAs" & exit /b)
chcp 65001 >nul
cd /d "%~dp0"
echo Corsair servisi gecici olarak durduruluyor (sogutucu ayarlarini korur, pompa/fanlar calismaya devam eder)...
net stop CorsairService >nul 2>&1
timeout /t 2 /nobreak >nul
echo.
target\release\gearhub.exe aio > "%~dp0h100i_sonuc.txt" 2>&1
type "%~dp0h100i_sonuc.txt"
echo.
echo Corsair servisi yeniden baslatiliyor...
net start CorsairService >nul 2>&1
sc query CorsairService | find "STATE"
echo.
echo Bitti. Sonuc h100i_sonuc.txt dosyasina da kaydedildi.
pause
