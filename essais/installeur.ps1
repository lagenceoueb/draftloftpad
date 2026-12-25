# Lance l'installeur avec des droits ordinaires pendant que le programme est tenu.
$app = "$env:LOCALAPPDATA\draftLoftPad"; $exe = "$app\draftloftpad.exe"
$ici = (Get-Location).Path; $echecs = 0
function Ordinaire($ligne) { runas /trustlevel:0x20000 $ligne | Out-Null }
function Attendre($nom, $s = 90) { Start-Sleep 2; for ($i = 0; $i -lt $s; $i++) { if (-not (Get-Process $nom -ErrorAction SilentlyContinue)) { return $true }; Start-Sleep 1 }; Get-Process $nom | Stop-Process -Force; return $false }
function Tenir($partage) {
  $code = "`$f=[IO.File]::Open('$exe','Open','Read','$partage'); Set-Content '$ici\tenu.txt' 1; Start-Sleep 600"
  $b = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))
  Remove-Item tenu.txt -ErrorAction SilentlyContinue
  Register-ScheduledTask tenir -Force -User SYSTEM -RunLevel Highest -Action (New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -EncodedCommand $b") | Out-Null
  Start-ScheduledTask tenir; for ($i = 0; $i -lt 60 -and -not (Test-Path tenu.txt); $i++) { Start-Sleep 1 }
}
function Lacher { Stop-ScheduledTask tenir -ErrorAction SilentlyContinue; Start-Sleep 2 }
function Essai($nom, $setup, $arguments, $attendu) {
  Remove-Item rm.txt -ErrorAction SilentlyContinue
  Ordinaire "powershell -NoProfile -ExecutionPolicy Bypass -File `"$ici\essais\rm.ps1`" `"$exe`" `"$ici\rm.txt`""
  for ($i = 0; $i -lt 40 -and -not (Test-Path rm.txt); $i++) { Start-Sleep 1 }; Start-Sleep 1
  Write-Output "INFO  $nom : $(Get-Content rm.txt -ErrorAction SilentlyContinue)"
  $avant = (Get-Item $exe).Length
  $t = Get-Date; Ordinaire "`"$ici\$setup`" $arguments"
  $fini = Attendre ([IO.Path]::GetFileNameWithoutExtension($setup))
  $d = [int]((Get-Date) - $t).TotalSeconds
  $f = Get-Item $exe -ErrorAction SilentlyContinue
  $pose = $f -and $f.Length -eq $script:taille -and $avant -ne $script:taille
  $etat = if (-not $f) { 'absent' } elseif ($pose) { 'installé' } else { 'ancien gardé' }
  $ok = $etat -eq $attendu -and $fini; if (-not $ok) { $script:echecs++ }
  Write-Output "$(if ($ok) {'OK   '} else {'ECHEC'}) $nom | $etat (attendu : $attendu), $d s, fini : $fini, dossier : $((Get-ChildItem $app).Name -join ', ')"
}
function Vieillir { Lacher; Get-Process draftloftpad -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1; [IO.File]::AppendAllText($exe, 'vieux') }
Start-Process "$ici\avec.exe" '/S' -Wait; $taille = (Get-Item $exe).Length
foreach ($s in 'sans', 'avec') {
  Vieillir; Essai "$s, libre" "$s.exe" '/S' 'installé'
  $tenu = if ($s -eq 'avec') { 'installé' } else { 'ancien gardé' }
  Vieillir; Tenir 'ReadWrite, Delete'; Essai "$s, tenu par SYSTEM" "$s.exe" '/S' $tenu
  Vieillir; Tenir 'ReadWrite, Delete'; Essai "$s, tenu, mise à jour" "$s.exe" '/S /UPDATE' $tenu
  Vieillir; Tenir 'Read'; Essai "$s, tenu sans partage" "$s.exe" '/S' 'ancien gardé'
  Vieillir; Start-Process $exe; Start-Sleep 8; Essai "$s, application en administrateur" "$s.exe" '/S' 'ancien gardé'
  Vieillir; Ordinaire "`"$exe`""; Start-Sleep 8; Essai "$s, application ouverte" "$s.exe" '/S' 'installé'
}
Vieillir; Tenir 'ReadWrite, Delete'
Ordinaire "`"$app\uninstall.exe`" /S"; Start-Sleep 15
Write-Output "INFO  Désinstallation, tenu : $(Test-Path $exe) ; reste : $((Get-ChildItem $app -ErrorAction SilentlyContinue).Name -join ', ')"
Lacher
exit $echecs
