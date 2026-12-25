# Installer draftLoftPad

## Ce que l’on va faire

Installer l’application, l’autoriser, puis lui montrer le dossier des notes du téléphone.

## Pourquoi une autorisation

Windows et macOS vérifient la signature des applications, un certificat payant qui nomme leur éditeur. draftLoftPad n’en a pas encore. Votre système affiche donc un avertissement au premier lancement.

## Prérequis

- Windows 10 (version 1803 ou suivante), Windows 11, ou macOS 13 et suivants ;
- Quillpad réglé pour synchroniser ses notes dans un dossier du téléphone ;
- un outil qui copie ce dossier vers l’ordinateur, par exemple kDrive ou Syncthing. draftLoftPad ne transporte pas les fichiers.

## Windows

1. Ouvrez le fichier `draftLoftPad_0.1.0_x64-setup.exe`.
2. Si Windows affiche « Windows a protégé votre ordinateur », cliquez sur « Informations complémentaires », puis sur « Exécuter quand même ».
3. Suivez l’installation. Elle ne demande pas de droits d’administrateur.

## macOS

1. Ouvrez le fichier `draftLoftPad_0.1.0_universal.dmg` et glissez l’application dans « Applications ».
2. Lancez-la. macOS refuse de l’ouvrir : fermez le message.
3. Ouvrez « Réglages Système », puis « Confidentialité et sécurité ». En bas de la page, cliquez sur « Ouvrir quand même » et confirmez.

## Premier réglage

1. Copiez quelques notes sans valeur dans un dossier d’essai.
2. Dans l’application, ouvrez « Réglages », puis « Choisir le dossier... » dans la partie « Téléphone ».
3. Fermez les réglages. Vos notes apparaissent dans la liste.
4. Si vous avez une sauvegarde zip de Quillpad, importez-la depuis les réglages : elle apporte les carnets et les tags.

## Où sont les données

Les notes de l’application sont dans son dossier de données, affiché en bas des réglages. Pour le déplacer, par exemple sur une clé USB, définissez la variable d’environnement `DRAFTLOFTPAD_DATA` avec le chemin voulu avant de lancer l’application.
