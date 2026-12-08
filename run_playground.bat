@echo off
title NeuroAster-Next Web Playground (v0.1.0-alpha.41)
cd /d "%~dp0"
if not exist "tools\aster_web\target\release\aster_web.exe" (
    echo Building aster_web release binary...
    cargo build --release --manifest-path tools\aster_web\Cargo.toml
)
start "" "http://127.0.0.1:8080"
echo Starting NeuroAster Web Playground at http://127.0.0.1:8080 ...
.\tools\aster_web\target\release\aster_web.exe
pause
