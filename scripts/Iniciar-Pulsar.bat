@echo off
title Pulsar
cd /d "%~dp0.."
if not exist "target\release\pulsar.exe" (
  echo Compilando Pulsar por primera vez...
  cargo build --release || pause
)
start "" "target\release\pulsar.exe"
exit
