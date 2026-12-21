@echo off
rem Build the Black Sea simulator on Windows. Needs a Rust toolchain
rem (https://rustup.rs) installed once; after that, fully offline:
rem this project has zero external dependencies.
setlocal
cd /d %~dp0
cargo build --release --offline
if errorlevel 1 (
  echo.
  echo Build failed. Is Rust installed? See https://rustup.rs
  pause
  exit /b 1
)
echo.
echo Built: target\release\black-sea.exe      (command line)
echo        target\release\black-sea-gui.exe  (double-click GUI)
echo Try:   target\release\black-sea-gui.exe
echo        target\release\black-sea.exe validate
echo        target\release\black-sea.exe compare
pause
