@echo off
rem MAKTAB - nyalakan semua layanan lalu buka aplikasi di Chrome.
rem   start-maktab.bat        mode produksi (cepat; build otomatis bila kode berubah)
rem   start-maktab.bat dev    mode pengembangan (hot reload, lebih lambat)
setlocal
title MAKTAB - menyalakan
cd /d "%~dp0"
set "MODE=%~1"
if "%MODE%"=="" set "MODE=prod"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\maktab-launcher.ps1" start %MODE%
if errorlevel 1 (
  echo.
  echo MAKTAB gagal dinyalakan. Baca pesan di atas.
  pause
  exit /b 1
)
echo.
echo Jendela ini boleh ditutup; MAKTAB tetap berjalan di latar belakang.
pause
