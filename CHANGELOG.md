# Journal des versions

Ce qui change pour vous à chaque version. Les numéros suivent la [gestion sémantique de version](https://semver.org/lang/fr/).

## 0.2.0

- Le bouton « Mise à jour », en bas de la fenêtre, cherche une nouvelle version sur GitHub. Il affiche ce qu’elle change et vous demande votre accord. Sous Windows et macOS, l’application installe la version et se relance. Sous Linux, elle ouvre la page de téléchargement.
- Une note n’a plus qu’un seul fichier. Quand un tag la range dans un autre dossier, son fichier y est déplacé.
- Les notes s’affichent en grille et s’écrivent directement dans la note.
- Vous pouvez donner une couleur de fond à une note, depuis la liste ou dans la note. Le téléphone ne la voit pas.
- Une case dans la note écrit un tag dans son texte, par exemple `#ecriture`. Une base d’Obsidian peut réunir ces notes sans déplacer leur fichier. Réglez le tag et le nom de la case dans « Réglages ».
- Une autre case envoie la note vers le dossier qui attend son tag.
- Un paquet `.deb` installe l’application sous Debian, Ubuntu et Linux Mint.
- L’application s’appelle QuillNotePad, en hommage à Quillnote et à Quillpad. Elle s’appelait draftLoftPad. Au premier lancement, elle reprend vos notes et vos réglages.
- L’application se ferme même si sa fenêtre ne répond plus.
- L’installeur Windows ne s’arrête plus quand un antivirus ou un service lit le programme.

La version pour macOS a été essayée sur des machines de test, pas encore au quotidien. La version 0.1.0 ne sait pas se mettre à jour : installez celle-ci, ouvrez-la, puis désinstallez draftLoftPad.

## 0.1.0

Version d’essai, non publiée : notes, listes, carnets, tags, recherche, import de Quillpad et synchronisation.
