@echo off
rem MAKTAB - tampilkan layanan mana yang sedang berjalan.
setlocal
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\maktab-launcher.ps1" status
echo.
pause
