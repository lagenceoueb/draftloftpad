# Installer QuillNotePad

## Ce que l’on va faire

Installer l’application, l’autoriser, puis lui montrer le dossier des notes du téléphone.

## Pourquoi une autorisation

Windows et macOS vérifient la signature des applications, un certificat payant qui nomme leur éditeur. QuillNotePad n’en a pas encore. Ces deux systèmes affichent donc un avertissement au premier lancement. Linux n’en affiche pas.

## Prérequis

- Windows 10 (version 1803 ou suivante), Windows 11, macOS 13 et suivants, ou Linux : Debian 12, Ubuntu 22.04, Linux Mint 21 et leurs versions suivantes, sur un processeur Intel ou AMD 64 bits ;
- Quillpad réglé pour synchroniser ses notes dans un dossier du téléphone ;
- un outil qui copie ce dossier vers l’ordinateur, par exemple kDrive ou Syncthing. QuillNotePad ne transporte pas les fichiers.

## Windows

1. Ouvrez le fichier `QuillNotePad_0.2.0_x64-setup.exe`.
2. Si Windows affiche « Windows a protégé votre ordinateur », cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ».
3. Suivez l’installation. Elle ne demande pas de droits d’administrateur.

## macOS

Nous avons ouvert l’application sur des Mac de test, sans l’avertissement du premier lancement. Les étapes 2 et 3 viennent de la documentation d’Apple.

1. Ouvrez le fichier `QuillNotePad_0.2.0_universal.dmg` et glissez l’application dans « Applications ».
2. Lancez-la. macOS refuse de l’ouvrir : fermez le message.
3. Ouvrez « Réglages Système », puis « Confidentialité et sécurité ». En bas de la page, cliquez sur « Ouvrir quand même » et confirmez.

## Debian, Ubuntu et Linux Mint

Le fichier `QuillNotePad_0.2.0_amd64.deb` s’installe comme les autres paquets, avec les droits d’administrateur.

Ouvrez un terminal dans le dossier du fichier. Cette commande installe l’application et les bibliothèques dont elle a besoin :

```sh
sudo apt install ./QuillNotePad_0.2.0_amd64.deb
```

Gardez `./` : sans lui, `apt` cherche le paquet dans les dépôts du système. L’application apparaît ensuite dans le menu, sous « QuillNotePad ».

Pour la désinstaller, dans n’importe quel terminal :

```sh
sudo apt remove quill-note-pad
```

Vos notes et vos réglages restent en place.

## Mettre à jour

En bas de la fenêtre, cliquez sur « Mise à jour », puis sur « Rechercher une mise à jour ». L’application ne cherche jamais seule. Elle interroge GitHub, affiche ce que la nouvelle version change et attend votre accord.

Sous Windows et macOS, elle enregistre vos notes, installe la version et se relance. Sous Linux, elle ouvre la page de téléchargement : installez le paquet comme la première fois, par-dessus l’ancien.

## Remplacer draftLoftPad

draftLoftPad est l’ancien nom de l’application. Le système voit QuillNotePad comme un autre programme et les garde tous les deux.

1. Fermez draftLoftPad.
2. Installez QuillNotePad et ouvrez-le. Il reprend vos notes, vos réglages et vos dossiers.
3. Vérifiez vos notes, puis désinstallez draftLoftPad. Ne cochez pas la suppression des données.

## Premier réglage

1. Copiez quelques notes sans valeur dans un dossier d’essai.
2. Dans l’application, ouvrez « Réglages », puis « Choisir le dossier du téléphone... ».
3. Fermez les réglages. Vos notes apparaissent dans la liste.
4. Si vous avez une sauvegarde zip de Quillpad, importez-la depuis les réglages : elle apporte les carnets et les tags.

## Où sont les données

Les notes de l’application sont dans son dossier de données, affiché en bas des réglages. Pour le déplacer, par exemple sur une clé USB, définissez la variable d’environnement `QUILLNOTEPAD_DATA` avec le chemin voulu avant de lancer l’application.
