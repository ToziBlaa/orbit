@echo off
rem Construit Orbit (fenetre + ligne de commande) et copie les programmes ici.
cd /d "%~dp0"
cargo build --release || goto :echec
copy /y target\release\orbit.exe Orbit.exe >nul || goto :echec
copy /y target\release\orbit-cli.exe orbit-cli.exe >nul || goto :echec
echo Termine : Orbit.exe est pret.
exit /b 0
:echec
echo La construction a echoue. Ferme Orbit s'il est ouvert, puis reessaie.
pause
exit /b 1
