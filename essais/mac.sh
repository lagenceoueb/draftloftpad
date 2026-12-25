#!/bin/bash
# Ouvre l'application installée, avec de fausses notes, et la pilote par les
# fonctions d'accessibilité de macOS.
app=$1; sortie=$2; mkdir -p "$sortie"
racine=$(mktemp -d); mkdir -p "$racine/Quillpad" "$racine/donnees"
printf 'Un gardien allume la lampe.' > "$racine/Quillpad/Phare.md"
printf -- '- [ ] encre\n- [x] papier' > "$racine/Quillpad/Courses.md"
cat > "$racine/donnees/settings.json" <<J
{"folders":[{"id":"telephone","name":"Quillpad","path":"$racine/Quillpad"}],"newNotesToPhone":true,"tagBox":{"tag":"ecriture","name":"Étincelles"}}
J
bilan() { if [ "$2" = 0 ]; then echo "OK    $1"; else echo "ECHEC $1"; fi; }
photo() { screencapture -x "$sortie/$1.png"; }
DRAFTLOFTPAD_DATA="$racine/donnees" "$app/Contents/MacOS/draftloftpad" > "$sortie/journal.txt" 2>&1 &
pid=$!
sleep 15; photo 1-ouverture
kill -0 $pid; bilan "L'application reste ouverte" $?
[ "$(ls "$racine/donnees/notes" 2>/dev/null | wc -l)" -eq 2 ]; bilan "Les deux notes du téléphone sont lues" $?
cat > /tmp/clic.js <<'J'
// Cherche un élément par son nom et le presse. Sans nom, liste ce qui existe.
function run(args) {
  const p = Application("System Events").processes.whose({ unixId: Number(args[0]) })[0];
  p.frontmost = true;
  const vus = [];
  const cherche = (e, n) => {
    let nom = "", role = "";
    try { role = e.role(); } catch (x) {}
    for (const lis of ["title", "description", "value"]) { try { const v = e[lis](); if (v && !nom) nom = String(v); } catch (x) {} }
    vus.push(role + " | " + nom);
    if (args[1] && nom.includes(args[1]) && ["AXButton", "AXCheckBox", "AXLink"].includes(role)) { e.actions.byName("AXPress").perform(); return true; }
    if (n > 25) return false;
    let enfants = [];
    try { enfants = e.uiElements(); } catch (x) {}
    return enfants.some((c) => cherche(c, n + 1));
  };
  const ok = cherche(p.windows[0], 0);
  return args[1] ? (ok ? "pressé : " + args[1] : "introuvable : " + args[1]) : vus.join("\n");
}
J
clic() { local r; r=$(osascript -l JavaScript /tmp/clic.js $pid "$1" 2>&1); echo "INFO  $r"; [[ $r == pressé* ]]; bilan "Bouton « $1 »" $?; sleep 3; }
liste() { osascript -l JavaScript /tmp/clic.js $pid 2>&1; }
liste > "$sortie/elements.txt"
clic "Phare"; photo 2-note
clic "Afficher dans Étincelles"; photo 3-case
clic "Synchroniser"
for i in $(seq 1 15); do grep -q '#ecriture' "$racine/Quillpad/Phare.md" && break; sleep 5; clic "Synchroniser" > /dev/null; done
cat "$racine/Quillpad/Phare.md"; echo
grep -q '#ecriture' "$racine/Quillpad/Phare.md"; bilan "Tag écrit dans le fichier" $?
clic "Mise à jour"; clic "Rechercher une mise à jour"; sleep 5; photo 4-mise-a-jour
liste | grep -i "aucune version\|dernière version\|disponible\|répond pas" | sort -u
if [ -n "$NOUVELLE" ]; then
  clic "Installer la version"; sleep 25; photo 5-apres
  v=$(defaults read "$app/Contents/Info" CFBundleShortVersionString); echo "INFO  version en place : $v"
  [ "$v" = "$NOUVELLE" ]; bilan "Nouvelle version en place" $?
  n=$(pgrep -x draftloftpad); echo "INFO  processus $pid puis $n"; [ -n "$n" ] && [ "$n" != "$pid" ]; bilan "Relancée seule" $?
  codesign --verify --deep --strict "$app"; bilan "Signature locale intacte" $?
fi
pkill -x draftloftpad; sleep 2
cat "$sortie/journal.txt"
