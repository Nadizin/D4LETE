@echo off
setlocal
set "DOTNET_ROOT=%USERPROFILE%\.dotnet"
set "PATH=%USERPROFILE%\.cargo\bin;%USERPROFILE%\.dotnet;%PATH%"
cd /d "%~dp0"
echo [D4LETE] 1/3 Compilando motor BcuBridge (.NET 8)...
"%USERPROFILE%\.dotnet\dotnet.exe" build "BcuBridge\BcuBridge.csproj" -c Release -o "BcuBridge\out"
if errorlevel 1 exit /b 1
echo [D4LETE] 2/3 Compilando front-end e executavel Rust (Tauri 2)...
npm.cmd run tauri build
if errorlevel 1 exit /b 1
echo [D4LETE] 3/3 Copiando BcuBridge e WebView2Loader.dll ao lado do executavel release...
xcopy /E /I /Y "BcuBridge\out" "src-tauri\target\release\BcuBridge" >nul
for /r "src-tauri\target\release\build" %%F in (WebView2Loader.dll) do (
  echo %%F | findstr /i "\\x64\\" >nul && copy /Y "%%F" "src-tauri\target\release\WebView2Loader.dll" >nul
)
echo [D4LETE] Concluido! Executavel em: src-tauri\target\release\d4lete.exe
endlocal
