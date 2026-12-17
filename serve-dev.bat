@echo off
rem Interface dans un navigateur, pour la tester : http://127.0.0.1:7878
rem L'interface est lue depuis le dossier ui (pas besoin de recompiler pour la retoucher).
cd /d "%~dp0"
set ORBIT_UI=%~dp0ui
if "%ORBIT_DATA%"=="" set ORBIT_DATA=%~dp0data-dev
target\release\orbit-cli.exe serve 7878
