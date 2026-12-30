# Essai reel de l'installateur sur la machine de la CI : installer, lancer, desinstaller.
# (Texte sans accents : Windows PowerShell lit mal les scripts UTF-8 sans BOM.)
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
function Assert-Ok($condition, $message) {
    if (-not $condition) { throw "ECHEC : $message" }
    Write-Host "OK : $message"
}

$dir = Join-Path $env:LOCALAPPDATA 'Orbit'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Orbit.lnk'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Orbit'

$p = Start-Process -FilePath $Setup -ArgumentList '/S' -Wait -PassThru
Assert-Ok ($p.ExitCode -eq 0) "installation silencieuse (code $($p.ExitCode))"
Assert-Ok (Test-Path "$dir\orbit.exe") "programme installe dans $dir"
Assert-Ok (Test-Path "$dir\uninstall.exe") 'desinstallateur present'
Assert-Ok (Test-Path $shortcut) 'raccourci dans le menu Demarrer'
Assert-Ok (Test-Path $entry) 'inscrit dans les applications installees'

$log = Join-Path $env:TEMP 'orbit-essai.log'
$app = Start-Process -FilePath "$dir\orbit.exe" -PassThru -RedirectStandardError $log
Start-Sleep -Seconds 20
Assert-Ok (-not $app.HasExited) 'la version installee demarre et reste ouverte'
# L'interface cree le dossier en lancant sa premiere analyse : la machine de la CI peut etre lente
foreach ($i in 1..60) { if (Test-Path "$dir\data") { Write-Host "donnees apres $(20 + $i) s"; break }; Start-Sleep -Seconds 1 }
Write-Host '--- journal du programme'
Get-Content $log -ErrorAction SilentlyContinue
Write-Host '--- fin du journal'
Assert-Ok (Test-Path "$dir\data") 'donnees ecrites a cote du programme (mise a jour possible)'
Stop-Process -Id $app.Id -Force
$app.WaitForExit()

Start-Process -FilePath "$dir\uninstall.exe" -ArgumentList '/S' -Wait
# Le desinstallateur continue dans une copie temporaire : on attend qu'il ait fini
foreach ($i in 1..60) { if (-not (Test-Path "$dir\orbit.exe") -and -not (Test-Path $entry)) { break }; Start-Sleep -Seconds 1 }
Assert-Ok (-not (Test-Path "$dir\orbit.exe")) 'programme retire'
Assert-Ok (-not (Test-Path $shortcut)) 'raccourci retire'
Assert-Ok (-not (Test-Path $entry)) 'entree retiree des applications'
Assert-Ok (Test-Path "$dir\data") 'bibliotheque conservee apres desinstallation'
