# QuillNotePad

> [!WARNING]
> Version d’essai. Nous l’utilisons sous Windows avec un vrai téléphone, mais depuis peu. Avant de lui confier vos notes, copiez leur dossier ailleurs et exportez une sauvegarde depuis Quillpad.

QuillNotePad est une application de notes pour ordinateur. Elle reprend les fonctions de Quillpad, une application Android libre, et échange les notes avec elle par de simples fichiers Markdown, qu’Obsidian sait lire aussi.

## D’où vient le nom

Michael Soultanidis a publié [Quillnote](https://github.com/msoultanidis/quillnote) en 2021, sous licence libre, puis en a arrêté le développement. D’autres l’ont repris sous le nom de [Quillpad](https://github.com/quillpad/quillpad). « QuillNotePad » réunit les deux noms, en hommage à leur travail.

QuillNotePad est un projet indépendant, sans lien avec les auteurs de Quillnote ni de Quillpad. Son premier nom était draftLoftPad.

## Fonctions

- notes en Markdown avec aperçu, listes de tâches, carnets, tags, épinglage, archives ;
- recherche sans tenir compte des accents ni des majuscules ;
- synchronisation choisie note par note et dossier par dossier, dans un sens ou dans les deux ;
- rangement dans d’autres dossiers, selon le tag, le carnet ou par glisser-déposer : une note, un seul fichier ;
- import de la sauvegarde zip de Quillpad ;
- corbeille, et anciennes versions des textes remplacés.

Des essais automatiques ouvrent l’application sous Windows, macOS, Debian et Ubuntu. Personne ne l’a encore utilisée au quotidien sur un Mac.

Les rappels, les pièces jointes et le chiffrement viendront ensuite.

## Vie privée

L’application n’envoie pas vos notes. Elle se connecte à GitHub dans un seul cas : quand vous cherchez une mise à jour. GitHub voit alors votre adresse IP. Elle lit et écrit les dossiers que vous choisissez. Un lien d’une note s’ouvre dans votre navigateur quand vous cliquez dessus.

## Documentation

- [Installer l’application](docs/installer.md)
- [Comprendre la synchronisation](docs/synchronisation.md)
- [Journal des versions](CHANGELOG.md)
- [Développer et fabriquer les installeurs](docs/developper.md)

## Licence

[GPL v3](LICENSE) ou ultérieure. Quillnote et Quillpad sont aussi sous GPL v3. Publié par L’Agence Oueb.

Les dessins de `ui/drawings` sont de JmS, sous licence [CC BY-SA 4.0](ui/drawings/LICENCE.md).
