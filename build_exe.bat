@echo off
chcp 65001 >nul
cd /d "%~dp0"
set "PY=%LOCALAPPDATA%\Programs\Python\Python312\python.exe"
if not exist "%PY%" set "PY=python"

"%PY%" -m pip install -q -r requirements.txt pyinstaller
"%PY%" -m PyInstaller --noconfirm --clean RGBsync.spec
if %errorlevel% neq 0 (
    echo [RGBsync] Dong goi that bai!
    pause
    exit /b 1
)
echo [RGBsync] Xong: dist\RGBsync\RGBsync.exe
