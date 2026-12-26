$ErrorActionPreference = 'Continue'; $script:echecs = 0
$ici = (Get-Location).Path; New-Item resultats -ItemType Directory -Force | Out-Null
$vieux = "$env:APPDATA\tech.lagenceoueb.draftloftpad"; $neuf = "$env:APPDATA\tech.lagenceoueb.quillnotepad"
$webV = "$env:LOCALAPPDATA\tech.lagenceoueb.draftloftpad"; $webN = "$env:LOCALAPPDATA\tech.lagenceoueb.quillnotepad"
$appV = "$env:LOCALAPPDATA\draftLoftPad\draftloftpad.exe"; $appN = "$env:LOCALAPPDATA\QuillNotePad\quillnotepad.exe"
$tel = "$ici\Quillpad"; $note = 'notes\711b67994e7e66733df9d62db5456d9a.json'
function Bilan($nom, $ok) { if (-not $ok) { $script:echecs++ }; Write-Output "$(if ($ok) {'OK   '} else {'ECHEC'}) $nom" }
function Photo($nom) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$ici\resultats\$nom.png")
}
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'; [Console]::OutputEncoding = [Text.Encoding]::UTF8
function Page($js) { (node essais/page.mjs $js) -join ' ' }
function Fermer($p) { $p.CloseMainWindow() | Out-Null; if (-not $p.WaitForExit(15000)) { Write-Output 'INFO  fermeture forcée'; $p.Kill($true) }; Start-Sleep 5 }
function Preparer {
  Remove-Item $vieux, $neuf, $webV, $webN, $tel -Recurse -Force -ErrorAction SilentlyContinue
  Copy-Item essais\donnees $vieux -Recurse
  $s = Get-Content "$vieux\settings.json" -Raw | ConvertFrom-Json; $s.folders[0].path = $tel; $s.tagBox = @{ tag = 'ecriture'; name = 'Étincelles' }
  [IO.File]::WriteAllText("$vieux\settings.json", ($s | ConvertTo-Json -Depth 9))
  New-Item $tel -ItemType Directory | Out-Null; Copy-Item essais\phare.md "$tel\Le phare.md"
}
Start-Process (Get-ChildItem ancien\*.exe) '/S' -Wait; Start-Process (Get-ChildItem nouveau\*.exe) '/S' -Wait
Bilan 'Les deux applications sont installées' ((Test-Path $appV) -and (Test-Path $appN))

Write-Output '== Ancienne version fermée'
Preparer; $p = Start-Process $appV -PassThru; Start-Sleep 15; Write-Output "INFO  choix : $(Page "localStorage.setItem('theme','dark');localStorage.setItem('affichage','liste');localStorage.theme+' '+localStorage.affichage")"; Fermer $p; $reglages = Get-Content "$vieux\settings.json" -Raw; Write-Output "INFO  réglages : $reglages"
Bilan 'Ancienne version : fiches écrites' (Test-Path "$tel\.draftloftpad")
$avant = Get-Content "$vieux\$note" -Raw
$p = Start-Process $appN -PassThru; Start-Sleep 15; Photo 'reprise'
Bilan 'Réglages repris à l''identique' ((Get-Content "$neuf\settings.json" -Raw) -eq $reglages)
$t = Page "document.documentElement.dataset.theme+' '+localStorage.affichage+' '+document.getElementById('view').textContent"; Write-Output "INFO  $t"
Bilan 'Thème sombre et affichage en liste repris' ($t -match '^dark liste')
$t = Page "document.body.innerText"; Write-Output "INFO  $t"; Bilan 'Note affichée' ($t -match 'Le phare')
Bilan 'Note reprise' ((Get-Content "$neuf\$note" -Raw) -eq $avant)
Bilan 'Ancien dossier disparu' (-not (Test-Path $vieux) -and -not (Test-Path $webV))
Bilan 'Fiches reprises' ((Test-Path "$tel\.quillnotepad\$note") -and -not (Test-Path "$tel\.draftloftpad"))
Bilan 'Note du téléphone intacte' ((Get-Content "$tel\Le phare.md" -Raw) -eq (Get-Content essais\phare.md -Raw))
Bilan 'Un seul fichier de note' (@(Get-ChildItem $tel -Filter *.md).Count -eq 1)
Fermer $p

Write-Output '== Ancienne version ouverte'
Preparer; $v = Start-Process $appV -PassThru; Start-Sleep 15; $avant = Get-Content "$vieux\$note" -Raw
$p = Start-Process $appN -PassThru; Start-Sleep 15; $t = Page "document.body.innerText"; Write-Output "INFO  $t"; Bilan 'Message affiché' ($t -match 'Fermez draftLoftPad')
Bilan 'Notes laissées en place' ((Get-Content "$vieux\$note" -Raw) -eq $avant -and -not (Test-Path $neuf))
Fermer $v; Fermer $p
$p = Start-Process $appN -PassThru; Start-Sleep 15; Photo 'reprise-ensuite'
Bilan 'Reprise au lancement suivant' ((Test-Path "$neuf\$note") -and -not (Test-Path $vieux))
Fermer $p

Write-Output '== Désinstallation de l''ancienne'
Start-Process "$env:LOCALAPPDATA\draftLoftPad\uninstall.exe" '/S' -Wait; Start-Sleep 10
Bilan 'Nouvelle version et notes gardées' ((Test-Path $appN) -and (Test-Path "$neuf\$note") -and -not (Test-Path $appV))
exit $script:echecs
