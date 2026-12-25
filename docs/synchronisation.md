# Comprendre la synchronisation

L’application est au centre d’une étoile, avec un fichier par dossier autour de chaque note. Pour chaque fichier, elle retient l’empreinte du dernier texte commun. Elle compare la note et le fichier à cette empreinte, et sait ainsi lequel a changé.

| Ce qui a changé      | Ce que fait l’application                                                             |
| -------------------- | ------------------------------------------------------------------------------------- |
| Le fichier           | La note prend son texte ; l’ancien rejoint les anciennes versions                     |
| La note              | Le fichier est réécrit                                                                |
| Les deux             | Elle garde les deux textes et vous demande de choisir                                 |
| Le fichier a disparu | Elle le cherche ailleurs. Sans résultat après deux minutes, la note va à la corbeille |

La synchronisation a lieu au lancement, au retour sur la fenêtre, une fois par minute quand la fenêtre est visible, et sur demande.

## Quand beaucoup de fichiers disparaissent

Un disque débranché ou un outil de synchronisation en panne ressemble à un effacement général. Si un quart des notes d’un dossier disparaît (trois au moins), ou si elles disparaissent toutes, l’application s’arrête et vous demande quoi faire. Un dossier introuvable est laissé de côté.

## Rattacher et déplacer

« Rattacher » crée une copie liée dans un autre dossier : un changement dans la copie arrive aussi sur le téléphone. « Déplacer » écrit la note dans le dossier choisi, vérifie la copie, puis supprime le fichier du téléphone. Quillpad met alors sa note à la corbeille.

Si vous déplacez vous-même un fichier dans Obsidian vers un dossier suivi, l’application le retrouve et suit le déplacement. Vers un dossier qu’elle ne suit pas, elle croit le fichier effacé : la note va à la corbeille et sa copie du téléphone est supprimée.

## Ranger les notes selon leurs tags

Dans les réglages, chaque dossier peut recevoir les notes qui portent certains tags. Un tag compte s’il est dans le champ « Tags » ou écrit dans le texte, comme `#étincelle`. Les accents et les majuscules ne comptent pas, et `#étincelle/mer` suit la règle de `étincelle`. « # Titre », avec une espace, reste un titre. Le champ de la règle propose les tags déjà portés par vos notes, et les réglages signalent un tag que personne ne porte.

Un tag posé avec le bouton de Quillpad n’est pas écrit dans le fichier : l’application ne le voit pas, sauf en important une sauvegarde. Pour ranger une note depuis le téléphone, écrivez le tag dans son texte.

Une note créée dans l’application avec ce tag va dans ce dossier seulement. Sans tag prévu, elle va dans le dossier du téléphone. Une note venue du téléphone y garde son original, et le dossier en reçoit une copie liée.

Pour trier ensuite vos notes dans un coffre Obsidian, ajoutez le coffre entier dans « Autres dossiers », puis écrivez `Inbox` dans « Sous-dossier des nouveaux fichiers ». Les fichiers arrivent dans `Inbox`, et l’application les suit quand vous les rangez ailleurs dans le coffre. N’ajoutez pas `Inbox` seul : elle perdrait leur trace.

## Savoir ce qui n’est pas parti

La vue « Non synchronisées » réunit les notes absentes de vos dossiers, ou modifiées depuis la dernière écriture. La liste donne la raison pour chacune : un titre manque, la synchronisation est suspendue, vous la gardez ici, ou l’écriture n’a pas encore eu lieu. Si le système refuse d’écrire un fichier, un message le dit en haut de la fenêtre et la note reste dans cette vue. La vue disparaît du menu quand tout est à jour.

## Garder une note dans l’application seulement

Dans la note, dépliez « Synchronisation », puis cliquez sur « Garder seulement dans draftLoftPad ». La note n’est plus écrite dans aucun dossier, même si une règle correspond à ses tags. Si elle avait des fichiers, l’application vous en donne la liste, puis les supprime avec votre accord. Un fichier modifié entre-temps bloque l’opération, et rien n’est supprimé. Quillpad et vos autres ordinateurs mettent leur copie à la corbeille.

Pour partager la note de nouveau, choisissez un dossier sous « Rattacher à ». Avec un dossier d’Obsidian, elle va dans Obsidian sans passer par le téléphone, sauf si ce dossier contient celui du téléphone ou s’y trouve.

Pour que les nouvelles notes restent dans l’application, décochez « Envoyer les nouvelles notes vers le téléphone » dans les réglages.

Une note gardée ici n’a pas d’autre copie : sauvegardez le dossier de données.

## Ce que Quillpad ne transmet pas

Quillpad écrit le titre et le texte. Les tags, carnets, couleurs et rappels restent sur le téléphone. draftLoftPad garde ses propres tags et carnets, et les partage entre vos ordinateurs par un dossier caché, `.draftloftpad`, placé dans celui du téléphone. Quillpad ignore ce dossier.

Trois limites viennent de Quillpad :

- Renommer un fichier sur l’ordinateur crée une nouvelle note sur le téléphone. L’application demande donc votre avis avant de le faire.
- Quillpad écrit ses changements sans vérifier si le fichier a changé. S’il écrase votre texte, retrouvez-le dans « Anciennes versions ».
- Une liste de tâches ne contient que des cases à cocher. Une ligne de texte ajoutée au début disparaît sur le téléphone, et une ligne ajoutée ensuite se colle à la tâche précédente.

Ces comportements ont été lus dans le code de Quillpad 1.5.17.

## Plusieurs ordinateurs

Donnez le même nom au même dossier sur chaque ordinateur : ce nom sert à les relier. Les chemins peuvent différer. Le texte et les anciennes versions d’une note qui n’a aucun fichier restent sur l’ordinateur où vous l’avez créée.
