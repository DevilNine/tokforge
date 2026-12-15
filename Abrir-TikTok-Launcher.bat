@echo off
setlocal
set "ROOT=%~dp0"
set "EXE=%ROOT%tokforge.exe"
if not exist "%EXE%" set "EXE=%ROOT%target\release\tokforge.exe"
if not exist "%EXE%" set "EXE=%ROOT%tiktok-rust-launcher.exe"
if not exist "%EXE%" set "EXE=%ROOT%target\release\tiktok-rust-launcher.exe"
if not exist "%EXE%" (
    echo [ERROR] TokForge release binary not found.
    echo Checked:
    echo   "%ROOT%tokforge.exe"
    echo   "%ROOT%target\release\tokforge.exe"
    echo.
    echo Build from source with:
    echo   cargo build --release
    echo.
    pause
    exit /b 1
)
start "" "%EXE%" %*
exit /b 0
