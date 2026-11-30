@echo off
rem Builds the Pack Creator into one exe: target\release\pack-creator.exe
rem Needs Rust (MSVC toolchain) and Node. Close any running pack-creator.exe first, or the build cannot replace it.
setlocal
cd /d "%~dp0"

if not exist ui\node_modules (
    echo Installing the page packages...
    pushd ui
    call npm install
    if errorlevel 1 popd & goto :failed
    popd
)

rem The Strut Toolkit the Pack Creator installs in Blockbench is the plugin repository's build, copied in here (build the plugin first with its own build.bat).
if exist "..\Strut BB Plugin\strut_toolkit\strut_toolkit.js" (
    copy /y "..\Strut BB Plugin\strut_toolkit\strut_toolkit.js" "src-tauri\resources\strut_toolkit.js" >nul
    echo Copied the Strut Toolkit from the plugin repository.
)

echo Building...
call ui\node_modules\.bin\tauri build --no-bundle -- --features tauri/custom-protocol
if errorlevel 1 goto :failed

echo.
echo Done: %~dp0target\release\pack-creator.exe
exit /b 0

:failed
echo.
echo Build failed.
exit /b 1
