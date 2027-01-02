@echo off
rem Builds OV DJ Desktop (#143) and OV DJ Engine (#144) on Windows, runs their tests and makes the installer in dist\.
rem   packaging\windows\build.cmd QT [VERSION]     QT: such as C:\Qt\6.10.3\msvc2022_64
rem Needs Visual Studio's C++ tools, CMake, Ninja, Rust, Python and Inno Setup 6.
setlocal
if "%~1"=="" (echo usage: build.cmd QT [VERSION] & exit /b 2)
set "QT=%~f1"
set "VERSION=%~2"
if "%VERSION%"=="" set "VERSION=0.1.0"
cd /d "%~dp0..\.."
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq tokens=*" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS=%%i"
if not defined VS (echo no Visual Studio with C++ tools & exit /b 1)
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "PATH=%QT%\bin;%PATH%"
rem what others have written in Qt is listed for one version of it (#1043)
for /f %%v in ('qtpaths.exe --qt-version') do set "QTVERSION=%%v"
findstr /b /c:"Qt %QTVERSION%:" packaging\windows\qt-LICENSES-others.txt >nul || (echo qt-LICENSES-others.txt is not for Qt %QTVERSION%: make it again with qt_licences.py & exit /b 1)

cmake -S clients\qt -B build\windows -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_COMPILER=cl -DCMAKE_CXX_COMPILER=cl "-DCMAKE_PREFIX_PATH=%QT%" || exit /b 1
cmake --build build\windows || exit /b 1
rem without a screen Qt looks for fonts in a folder of its own, which is empty
set "QT_QPA_FONTDIR=%SystemRoot%\Fonts"
rem QtTest's own output does not reach ctest here: each test writes a file, and the failures are shown from them
ctest --test-dir build\windows -L unit --output-on-failure -j 4 || (
  findstr /s /n /c:"FAIL!" /c:"Actual" /c:"Expected" /c:"Loc:" /c:"QFATAL" /c:"QWARN" /c:"Totals" build\windows\*.results.txt
  exit /b 1
)

if exist dist\ovdj-desktop rmdir /s /q dist\ovdj-desktop
mkdir dist\ovdj-desktop || exit /b 1
copy /y build\windows\ovdj-desktop.exe dist\ovdj-desktop >nul || exit /b 1
rem without Microsoft's shader compilers (#1043): Windows has the one for Direct3D 11, and the other is for 12, which Qt does not choose by itself
"%QT%\bin\windeployqt.exe" --release --qmldir clients\qt\qml --no-translations --no-compiler-runtime --no-opengl-sw --no-system-d3d-compiler --no-system-dxc-compiler dist\ovdj-desktop\ovdj-desktop.exe || exit /b 1
rem Windows' own ICU, which windeployqt takes from this computer: each Windows that the installer takes has it
if exist dist\ovdj-desktop\icuuc.dll del dist\ovdj-desktop\icuuc.dll || exit /b 1
rem Microsoft's C++ libraries beside the program: its own installer would need an administrator
for /d %%d in ("%VCToolsRedistDir%x64\Microsoft.VC*.CRT") do copy /y "%%d\*.dll" dist\ovdj-desktop >nul || exit /b 1
if not exist dist\ovdj-desktop\vcruntime140.dll (echo no C++ libraries in %VCToolsRedistDir% & exit /b 1)
copy /y LICENSE dist\ovdj-desktop\LICENSE.txt >nul || exit /b 1
copy /y clients\qt\fonts\OFL.txt dist\ovdj-desktop\OFL-Antonio.txt >nul || exit /b 1
copy /y clients\ovcp-web\fonts\OFL.txt dist\ovdj-desktop\OFL-Barlow.txt >nul || exit /b 1
copy /y packaging\windows\hidapi-LICENSE.txt dist\ovdj-desktop >nul || exit /b 1
copy /y packaging\windows\opus-LICENSE.txt dist\ovdj-desktop >nul || exit /b 1
copy /y packaging\windows\qt-LICENSE.txt dist\ovdj-desktop >nul || exit /b 1
"%QT%\bin\qtpaths.exe" --qt-version >>dist\ovdj-desktop\qt-LICENSE.txt || exit /b 1
copy /y packaging\windows\qt-LICENSES-others.txt dist\ovdj-desktop >nul || exit /b 1
copy /y packaging\windows\microsoft-LICENSE.txt dist\ovdj-desktop >nul || exit /b 1
rem the licences of the crates that are built in, with their texts (#994)
python packaging\licences.py ovdj-desktop-sound >dist\ovdj-desktop\LICENSES-crates.txt || exit /b 1

rem the box: the server, its tray program and the web screen
rem the C runtime is built in, so that these two need no library beside them
rem (only from here on: the desk's own Rust library, built above by CMake, uses the runtime Qt does)
set "RUSTFLAGS=-C target-feature=+crt-static"
cargo test --locked --workspace || exit /b 1
cargo test --locked -p ovdj-engine --all-features || exit /b 1
cargo build --release --locked -p ovdj-engine --features server,sound,media,ovr,spotify,mcp || exit /b 1
cargo build --release --locked -p ovdj-tray || exit /b 1
if exist dist\ovdj-engine rmdir /s /q dist\ovdj-engine
mkdir dist\ovdj-engine || exit /b 1
copy /y target\release\ovdj-engine.exe dist\ovdj-engine >nul || exit /b 1
copy /y target\release\ovdj-tray.exe dist\ovdj-engine >nul || exit /b 1
copy /y ovcp\default.example.toml dist\ovdj-engine\default.toml >nul || exit /b 1
copy /y LICENSE dist\ovdj-engine\LICENSE.txt >nul || exit /b 1
copy /y packaging\windows\opus-LICENSE.txt dist\ovdj-engine >nul || exit /b 1
python packaging\licences.py ovdj-engine server,sound,media,ovr,spotify,mcp >dist\ovdj-engine\LICENSES-crates.txt || exit /b 1
python packaging\licences.py ovdj-tray >dist\ovdj-engine\LICENSES-crates-tray.txt || exit /b 1
copy /y packaging\lua-LICENSE.txt dist\ovdj-engine >nul || exit /b 1
copy /y stretch\signalsmith\LICENSE.txt dist\ovdj-engine\signalsmith-stretch-LICENSE.txt >nul || exit /b 1
copy /y stretch\signalsmith\signalsmith-linear\LICENSE.txt dist\ovdj-engine\signalsmith-linear-LICENSE.txt >nul || exit /b 1
xcopy /e /i /q clients\ovcp-web dist\ovdj-engine\web >nul || exit /b 1
rmdir /s /q dist\ovdj-engine\web\dev

set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
"%ISCC%" /Q "/DVersion=%VERSION%" "/DFiles=%CD%\dist\ovdj-desktop" "/DBox=%CD%\dist\ovdj-engine" "/O%CD%\dist" packaging\windows\ovdj.iss || exit /b 1
dir dist\*.exe
