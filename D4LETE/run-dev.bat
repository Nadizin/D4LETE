@echo off
setlocal
set "DOTNET_ROOT=%USERPROFILE%\.dotnet"
set "PATH=%USERPROFILE%\.cargo\bin;%USERPROFILE%\.dotnet;%PATH%"
cd /d "%~dp0"
echo [D4LETE] Iniciando em modo desenvolvimento...
npm.cmd run tauri dev
endlocal
