@echo off
title Pulsar Workspace
cd /d "%~dp0"
echo Abriendo Pulsar Workspace App...
start "" "src-tauri\target\release\pulsar-workspace.exe"
exit
