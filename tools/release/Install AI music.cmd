@echo off
setlocal
title Install AI music for Orpheus
set "TARGET=%LOCALAPPDATA%\Orpheus\yue2"
set "PYTHON=%TARGET%\.venv\Scripts\python.exe"
set "ORPHEUS_YUE2_MODELS=%TARGET%\models"

echo This installs YuE2, which lets Orpheus write tunes from a description,
echo record them, and record bands to practise with. All the rest works without it.
echo.
echo   - It needs an NVIDIA graphics card with 12 GB of memory or more.
echo   - It downloads about 10 GB, into %TARGET%
echo   - YuE2 is made by others and is for NON-COMMERCIAL use only (CC BY-NC 4.0):
echo     https://huggingface.co/m-a-p/YuE2-3B
echo.
choice /c YN /m "Install it"
if errorlevel 2 exit /b 0
echo.

nvidia-smi --query-gpu=name,memory.total --format=csv,noheader 2>nul
if errorlevel 1 (
  echo There is no working NVIDIA graphics card here, so YuE2 can't run on this computer.
  goto :failed
)

if exist "%PYTHON%" goto :packages
set "FOUND="
py -3.12 --version >nul 2>nul && set "FOUND=py -3.12"
if not defined FOUND python --version 2>nul | findstr /c:"Python 3.12." >nul && set "FOUND=python"
if not defined FOUND (
  echo YuE2 needs Python 3.12. Install it from https://www.python.org/downloads/windows/
  echo or by typing:  winget install Python.Python.3.12
  echo Then run this again.
  goto :failed
)
echo Preparing Python...
%FOUND% -m venv "%TARGET%\.venv" || goto :failed

:packages
echo Installing YuE2's packages...
"%PYTHON%" -m pip install --disable-pip-version-check -r "%~dp0yue2\requirements.txt" || goto :failed
echo.
echo Downloading the models. If this is interrupted, run it again and it goes on from there.
"%PYTHON%" "%~dp0yue2\worker.py" download || goto :failed
echo.
echo Done. Reload Orpheus in your browser.
pause
exit /b 0

:failed
echo.
echo YuE2 was not installed.
pause
exit /b 1
