@echo off
net session >nul 2>&1 || (powershell -NoProfile -Command "Start-Process '%~f0' -Verb RunAs" & exit /b)
chcp 65001 >nul
cd /d "%~dp0"
echo Corsair servisi durduruluyor (acik kalirsa kendi egrisini geri yazar)...
net stop CorsairService >nul 2>&1
timeout /t 2 /nobreak >nul
target\release\gearhub.exe aio-quiet > "%~dp0h100i_sonuc.txt" 2>&1
type "%~dp0h100i_sonuc.txt"
echo.
echo NOT: Corsair servisi DURDURULMUS halde birakildi. Bilgisayari yeniden baslatirsan
echo servis tekrar acilir ve Corsair'in eski egrisi geri gelir (GearHub otomatik baslatma
echo eklenene kadar). Eski haline donmek icin: h100i_corsair_geri.bat
pause
