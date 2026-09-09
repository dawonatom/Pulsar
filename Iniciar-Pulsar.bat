@echo off
title Pulsar Workspace
cd /d "%~dp0"
echo Abriendo Pulsar Workspace App...
start "" "node_modules\.bin\electron.cmd" .
exit
