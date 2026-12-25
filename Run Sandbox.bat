@echo off
rem Launches the GLengine sandbox (release build). Press Tab in-game for the TEST GROUND panel.
cd /d "%~dp0"
cargo run -p sandbox --release %*
if errorlevel 1 pause
