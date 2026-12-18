@echo off
rem MAKTAB - matikan frontend, backend, dan PostgreSQL dari folder ini.
setlocal
title MAKTAB - mematikan
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\maktab-launcher.ps1" stop
echo.
pause
