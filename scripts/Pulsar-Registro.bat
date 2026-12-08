@echo off
rem Abre Pulsar y muestra su registro en vivo (errores, avisos, cierres).
title Pulsar - registro
cd /d "%~dp0.."
if not exist "target\release\pulsar.exe" (
  echo Compilando Pulsar por primera vez...
  cargo build --release || pause
)
start "" "target\release\pulsar.exe"
echo Registro de Pulsar: %APPDATA%\Pulsar\pulsar.log
echo Los fallos con detalle completo quedan en %APPDATA%\Pulsar\crash.log
echo Cierra esta ventana cuando quieras; Pulsar sigue abierto.
echo.
powershell -NoProfile -Command "while (-not (Test-Path \"$env:APPDATA\Pulsar\pulsar.log\")) { Start-Sleep -Milliseconds 300 }; Get-Content -Path \"$env:APPDATA\Pulsar\pulsar.log\" -Tail 40 -Wait -Encoding UTF8"
