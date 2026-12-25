# draftLoftPad

> [!WARNING]
> Version d’essai : ne l’utilisez pas sur de vraies notes. Le moteur de synchronisation est couvert par des tests automatiques, mais l’application n’a pas encore servi avec un vrai téléphone. Essayez-la sur un dossier de notes sans valeur.

Quillpad est une application de notes pour Android. draftLoftPad reprend ses fonctions sur ordinateur et échange les notes avec elle par de simples fichiers Markdown, qu’Obsidian sait lire aussi. L’application est compatible avec Quillpad, sans lien avec ses auteurs.

## Fonctions

- notes en Markdown avec aperçu, listes de tâches, carnets, tags, épinglage, archives ;
- recherche sans tenir compte des accents ni des majuscules ;
- synchronisation choisie note par note et dossier par dossier, dans un sens ou dans les deux ;
- rangement dans d’autres dossiers, selon le tag, le carnet ou par glisser-déposer : une note, un seul fichier ;
- import de la sauvegarde zip de Quillpad ;
- corbeille, et anciennes versions des textes remplacés.

Les rappels, les pièces jointes, le chiffrement et la version Linux viendront ensuite.

## Vie privée

L’application n’envoie rien et ne se connecte à aucun serveur. Elle lit et écrit les dossiers que vous choisissez. Un lien d’une note s’ouvre dans votre navigateur quand vous cliquez dessus.

## Documentation

- [Installer l’application](docs/installer.md)
- [Comprendre la synchronisation](docs/synchronisation.md)
- [Développer et fabriquer les installeurs](docs/developper.md)

## Licence

[GPL v3](LICENSE) ou ultérieure, comme Quillpad. Publié par L’Agence Oueb.

Les dessins de `ui/drawings` sont de JmS, sous licence [CC BY-SA 4.0](ui/drawings/LICENCE.md).
