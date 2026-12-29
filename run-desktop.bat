@echo off
setlocal
cd /d "%~dp0"

set "SKIP_CLEAN=0"
set "CLEAN_ONLY=0"
set "CLEAN_ALL=0"

:parse_args
if "%~1"=="" goto args_done
if /I "%~1"=="--no-clean" set "SKIP_CLEAN=1"
if /I "%~1"=="--clean-only" set "CLEAN_ONLY=1"
if /I "%~1"=="--clean-all" set "CLEAN_ALL=1"
shift
goto parse_args

:args_done
if "%CLEAN_ONLY%"=="1" goto clean_only
goto run_app

:clean_only
echo [OreLauncher] Cleaning expired historical build cache...
if "%CLEAN_ALL%"=="1" (
    powershell -NoProfile -ExecutionPolicy Bypass -File "tools\clean-build-cache.ps1" -WorkspaceExact
) else (
    powershell -NoProfile -ExecutionPolicy Bypass -File "tools\clean-build-cache.ps1"
)
exit /b %ERRORLEVEL%

:run_app

tasklist /FI "IMAGENAME eq orelauncher-desktop.exe" 2>nul | find /I "orelauncher-desktop.exe" >nul
if not errorlevel 1 (
    echo [OreLauncher] Closing previous running orelauncher-desktop.exe instance...
    taskkill /F /IM orelauncher-desktop.exe >nul 2>&1
    timeout /t 1 /nobreak >nul
)

echo [OreLauncher] Compiling Windows GPU desktop runner...
cargo build --manifest-path platforms\desktop-runner\Cargo.toml
if errorlevel 1 (
    echo.
    echo [OreLauncher] Build failed with exit code %ERRORLEVEL%.
    pause
    exit /b %ERRORLEVEL%
)

if "%SKIP_CLEAN%"=="0" (
    if "%CLEAN_ALL%"=="1" (
        powershell -NoProfile -ExecutionPolicy Bypass -File "tools\clean-build-cache.ps1" -WorkspaceExact
    ) else (
        powershell -NoProfile -ExecutionPolicy Bypass -File "tools\clean-build-cache.ps1" -OnlyIfChanged
    )
)

echo [OreLauncher] Launching Windows GPU native window...
"platforms\desktop-runner\target\debug\orelauncher-desktop.exe"
if errorlevel 1 (
    echo.
    echo [OreLauncher] Launch failed with exit code %ERRORLEVEL%.
    pause
)
