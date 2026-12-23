@echo off
rem Builds Puckspin, the desk, on Windows, runs its unit tests and makes its installer in dist\ (#143).
rem   packaging\windows\build.cmd QT [VERSION]     QT: such as C:\Qt\6.10.3\msvc2022_64
rem Needs Visual Studio's C++ tools, CMake, Ninja and Inno Setup 6.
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

cmake -S clients\qt -B build\windows -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_COMPILER=cl -DCMAKE_CXX_COMPILER=cl "-DCMAKE_PREFIX_PATH=%QT%" || exit /b 1
cmake --build build\windows || exit /b 1
rem without a screen Qt looks for fonts in a folder of its own, which is empty
set "QT_QPA_FONTDIR=%SystemRoot%\Fonts"
rem QtTest's own output does not reach ctest here: each test writes a file, and the failures are shown from them
ctest --test-dir build\windows -L unit --output-on-failure -j 4 || (
  findstr /s /n /c:"FAIL!" /c:"Actual" /c:"Expected" /c:"Loc:" /c:"QFATAL" /c:"QWARN" /c:"Totals" build\windows\*.results.txt
  exit /b 1
)

if exist dist\puckspin rmdir /s /q dist\puckspin
mkdir dist\puckspin || exit /b 1
copy /y build\windows\puckspin.exe dist\puckspin >nul || exit /b 1
"%QT%\bin\windeployqt.exe" --release --qmldir clients\qt\qml --no-translations --no-compiler-runtime --no-opengl-sw dist\puckspin\puckspin.exe || exit /b 1
rem Microsoft's C++ libraries beside the program: its own installer would need an administrator
for /d %%d in ("%VCToolsRedistDir%x64\Microsoft.VC*.CRT") do copy /y "%%d\*.dll" dist\puckspin >nul || exit /b 1
if not exist dist\puckspin\vcruntime140.dll (echo no C++ libraries in %VCToolsRedistDir% & exit /b 1)
copy /y LICENSE dist\puckspin\LICENSE.txt >nul || exit /b 1
copy /y clients\qt\fonts\OFL.txt dist\puckspin\OFL-Antonio.txt >nul || exit /b 1
copy /y clients\rcp-web\fonts\OFL.txt dist\puckspin\OFL-Barlow.txt >nul || exit /b 1
copy /y packaging\windows\hidapi-LICENSE.txt dist\puckspin >nul || exit /b 1

set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
"%ISCC%" /Q "/DVersion=%VERSION%" "/DFiles=%CD%\dist\puckspin" "/O%CD%\dist" packaging\windows\puckspin.iss || exit /b 1
dir dist\*.exe
