# Comprendre la synchronisation

Une note a un seul fichier, dans un seul dossier. Sans règle, ce dossier est celui du téléphone. L’application retient l’empreinte du dernier texte commun à la note et au fichier. Elle compare les deux à cette empreinte, et sait ainsi lequel a changé.

| Ce qui a changé      | Ce que fait l’application                                                             |
| -------------------- | ------------------------------------------------------------------------------------- |
| Le fichier           | La note prend son texte ; l’ancien rejoint les anciennes versions                     |
| La note              | Le fichier est réécrit                                                                |
| Les deux             | Elle garde les deux textes et vous demande de choisir                                 |
| Le fichier a disparu | Elle le cherche ailleurs. Sans résultat après deux minutes, la note va à la corbeille |

La synchronisation a lieu au lancement, au retour sur la fenêtre, une fois par minute quand la fenêtre est visible, et sur demande.

## Quand beaucoup de fichiers disparaissent

Un disque débranché ou un outil de synchronisation en panne ressemble à un effacement général. Si un quart des notes d’un dossier disparaît (trois au moins), ou si elles disparaissent toutes, l’application s’arrête et vous demande quoi faire. Un dossier introuvable est laissé de côté.

## Déplacer une note

« Déplacer vers » écrit la note dans le dossier choisi, relit le fichier, puis supprime l’ancien. Si l’ancien fichier a changé entre-temps, rien n’est supprimé. Une note qui quitte le téléphone va dans la corbeille de Quillpad. Une note déplacée à la main reste où vous l’avez mise, même si une règle correspond à ses tags.

Si vous déplacez vous-même un fichier dans Obsidian vers un dossier suivi, l’application le retrouve et suit le déplacement. Vers un dossier qu’elle ne suit pas, elle croit le fichier effacé : la note va à la corbeille.

Le téléphone peut modifier une note avant d’apprendre son départ, et recréer son fichier. Pendant trente jours, l’application le reconnaît à son nom : elle reprend le texte modifié, puis supprime le fichier en trop. Si les deux textes ont changé, ou si celui du téléphone n’a rien à voir, elle vous demande de choisir. « Garder les deux » crée alors une seconde note.

Le téléphone affiche l’en-tête YAML d’Obsidian dans la note. Au retour d’une note sur le téléphone, l’application retire donc cet en-tête du fichier et le garde dans « Anciennes versions ».

## Réunir des notes dans une base d’Obsidian

Une base d’Obsidian affiche les notes qui portent un tag, sans déplacer leur fichier. Dans les réglages, sous « Case à cocher dans les notes », donnez ce tag et le nom de la base. Une case apparaît alors au-dessus de chaque note.

Cochée, elle écrit le tag à la fin du texte, ou à la fin de la dernière tâche d’une liste. Le fichier reste dans le dossier du téléphone, et Quillpad affiche le tag comme le reste du texte. Décochée, elle retire le tag. S’il se trouve au milieu d’une phrase, elle enlève seulement le `#` et laisse le mot. L’ancien texte est gardé dans « Anciennes versions ».

Un tag saisi dans le champ « Tags » n’est pas écrit dans le fichier du téléphone : Obsidian ne l’y voit pas.

## Ranger les notes selon leurs tags

Dans les réglages, chaque dossier peut recevoir les notes qui portent certains tags. Un tag compte s’il est dans le champ « Tags » ou écrit dans le texte, comme `#étincelle`. Les accents et les majuscules ne comptent pas, et `#étincelle/mer` suit la règle de `étincelle`. « # Titre », avec une espace, reste un titre. Le champ de la règle propose les tags déjà portés par vos notes, et les réglages signalent un tag que personne ne porte.

Un tag posé avec le bouton de Quillpad n’est pas écrit dans le fichier : l’application ne le voit pas, sauf en important une sauvegarde. Pour ranger une note depuis le téléphone, écrivez le tag dans son texte.

Une note qui porte ce tag va dans ce dossier, et nulle part ailleurs. Si elle était sur le téléphone, son fichier le quitte. Retirez le tag, et la note revient sur le téléphone. L’application attend trente secondes sans modification avant de suivre un tag écrit dans le texte.

La première fois qu’une règle fait quitter le téléphone à des notes, l’application vous en donne la liste et attend votre accord. Elle repose la question si vous changez les tags ou les carnets de la règle.

Si plusieurs dossiers acceptent une note, elle va dans le premier de la liste. Retirer une règle des réglages ne déplace aucune note. Un dossier absent, ou réglé pour recevoir seulement, garde ses fichiers : la note reste où elle est.

Les versions précédentes pouvaient tenir une copie liée dans un second dossier. À la première synchronisation, l’application réunit ces copies : dans le dossier de la règle si la note en suit une, sinon sur le téléphone. Si les textes diffèrent, elle vous demande de choisir.

Pour trier ensuite vos notes dans un coffre Obsidian, ajoutez le coffre entier dans « Autres dossiers », puis écrivez `Inbox` dans « Sous-dossier des nouveaux fichiers ». Les fichiers arrivent dans `Inbox`, et l’application les suit quand vous les rangez ailleurs dans le coffre. N’ajoutez pas `Inbox` seul : elle perdrait leur trace.

## Savoir ce qui n’est pas parti

La vue « Non synchronisées » réunit les notes absentes de vos dossiers, ou modifiées depuis la dernière écriture. La liste donne la raison pour chacune : un titre manque, la synchronisation est suspendue, vous la gardez ici, ou l’écriture n’a pas encore eu lieu. Si le système refuse d’écrire un fichier, un message le dit en haut de la fenêtre et la note reste dans cette vue. La vue disparaît du menu quand tout est à jour.

## Garder une note dans l’application seulement

Dans la note, dépliez « Synchronisation », puis cliquez sur « Garder seulement dans draftLoftPad ». La note n’est plus écrite dans aucun dossier, même si une règle correspond à ses tags. Si elle avait des fichiers, l’application vous en donne la liste, puis les supprime avec votre accord. Un fichier modifié entre-temps bloque l’opération, et rien n’est supprimé. Quillpad et vos autres ordinateurs mettent leur copie à la corbeille.

Pour partager la note de nouveau, choisissez un dossier sous « Déplacer vers ». Avec un dossier d’Obsidian, elle va dans Obsidian sans passer par le téléphone, sauf si ce dossier contient celui du téléphone ou s’y trouve.

Pour que les nouvelles notes restent dans l’application, décochez « Envoyer les nouvelles notes vers le téléphone » dans les réglages.

Une note gardée ici n’a pas d’autre copie : sauvegardez le dossier de données.

## Ce que Quillpad ne transmet pas

Quillpad écrit le titre et le texte. Les tags, carnets, couleurs et rappels restent sur le téléphone. draftLoftPad garde ses propres tags, carnets et couleurs, et les partage entre vos ordinateurs par un dossier caché, `.draftloftpad`, placé dans celui du téléphone. Quillpad ignore ce dossier.

Trois limites viennent de Quillpad :

- Renommer un fichier sur l’ordinateur crée une nouvelle note sur le téléphone. L’application demande donc votre avis avant de le faire.
- Quillpad écrit ses changements sans vérifier si le fichier a changé. S’il écrase votre texte, retrouvez-le dans « Anciennes versions ».
- Une liste de tâches ne contient que des cases à cocher. Une ligne de texte ajoutée au début disparaît sur le téléphone, et une ligne ajoutée ensuite se colle à la tâche précédente.

Ces comportements ont été lus dans le code de Quillpad 1.5.17.

## Plusieurs ordinateurs

Donnez le même nom au même dossier sur chaque ordinateur : ce nom sert à les relier. Les chemins peuvent différer. Un ordinateur qui ne suit pas le dossier d’une note garde la note et laisse les autres la déplacer. Le texte et les anciennes versions d’une note qui n’a aucun fichier restent sur l’ordinateur où vous l’avez créée.
