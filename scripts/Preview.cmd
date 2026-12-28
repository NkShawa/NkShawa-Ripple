@echo off
setlocal
set "LOCALAPPDATA=%~dp0PreviewData"
if not exist "%LOCALAPPDATA%" mkdir "%LOCALAPPDATA%"
if not exist "%LOCALAPPDATA%\." exit /b 1
set "NKSHAWA_PROFILE_ID=main"
set "NS_AURORA="
if not exist "%LOCALAPPDATA%\NkShawa\Native8\Studio\themes-bank.json" set "NS_AURORA=1"
start "" /D "%~dp0" "%~dp0NkShawa-Ripple.exe"
