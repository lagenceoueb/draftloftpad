# draftLoftPad

> [!WARNING]
> Version d’essai : ne l’utilisez pas sur de vraies notes. Le moteur de synchronisation est couvert par des tests automatiques, mais l’application n’a pas encore servi avec un vrai téléphone. Essayez-la sur un dossier de notes sans valeur.

draftLoftPad est inspiré de [Quillpad](https://github.com/quillpad/quillpad), une application de notes libre pour Android. Il reprend ses fonctions sur ordinateur et échange les notes avec elle par de simples fichiers Markdown, qu’Obsidian sait lire aussi. C’est un projet indépendant, sans lien avec les auteurs de Quillpad.

## Fonctions

- notes en Markdown avec aperçu, listes de tâches, carnets, tags, épinglage, archives ;
- recherche sans tenir compte des accents ni des majuscules ;
- synchronisation choisie note par note et dossier par dossier, dans un sens ou dans les deux ;
- rangement dans d’autres dossiers, selon le tag, le carnet ou par glisser-déposer : une note, un seul fichier ;
- import de la sauvegarde zip de Quillpad ;
- corbeille, et anciennes versions des textes remplacés.

Des essais automatiques ouvrent l’application sous Windows, Debian et Ubuntu. La version pour macOS n’a pas encore été essayée.

Les rappels, les pièces jointes et le chiffrement viendront ensuite.

## Vie privée

L’application n’envoie pas vos notes. Elle se connecte à GitHub dans un seul cas : quand vous cherchez une mise à jour. GitHub voit alors votre adresse IP. Elle lit et écrit les dossiers que vous choisissez. Un lien d’une note s’ouvre dans votre navigateur quand vous cliquez dessus.

## Documentation

- [Installer l’application](docs/installer.md)
- [Comprendre la synchronisation](docs/synchronisation.md)
- [Journal des versions](CHANGELOG.md)
- [Développer et fabriquer les installeurs](docs/developper.md)

## Licence

[GPL v3](LICENSE) ou ultérieure, comme Quillpad. Publié par L’Agence Oueb.

Les dessins de `ui/drawings` sont de JmS, sous licence [CC BY-SA 4.0](ui/drawings/LICENCE.md).
