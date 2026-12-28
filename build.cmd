@echo off
rem Tao dist\Fisch-Macro.zip. shortcut: ten nguoi dung Windows co dau cach thi doi RUSTFLAGS
cd /d "%~dp0"
set RUSTFLAGS=-Ctarget-feature=+crt-static --remap-path-prefix=%USERPROFILE%=~
cargo build --release --locked || exit /b 1
if exist dist rmdir /s /q dist
mkdir "dist\Fisch Macro"
copy /y target\release\Fisch.exe "dist\Fisch Macro" >nul || exit /b 1
copy /y README.md "dist\Fisch Macro" >nul
xcopy /e /i /q Skins "dist\Fisch Macro\Skins" >nul || exit /b 1
powershell -NoProfile -Command "Compress-Archive -Path 'dist\Fisch Macro' -DestinationPath dist\Fisch-Macro.zip -Force" || exit /b 1
