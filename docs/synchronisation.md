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

Si vous déplacez vous-même un fichier dans Obsidian vers un dossier suivi, l’application le retrouve et suit le déplacement.

## Ce que Quillpad ne transmet pas

Quillpad écrit le titre et le texte. Les tags, carnets, couleurs et rappels restent sur le téléphone. draftLoftPad garde ses propres tags et carnets, et les partage entre vos ordinateurs par un dossier caché, `.draftloftpad`, placé dans celui du téléphone. Quillpad ignore ce dossier.

Trois limites viennent de Quillpad :

- Renommer un fichier sur l’ordinateur crée une nouvelle note sur le téléphone. L’application demande donc votre avis avant de le faire.
- Quillpad écrit ses changements sans vérifier si le fichier a changé. S’il écrase votre texte, retrouvez-le dans « Anciennes versions ».
- Une liste de tâches ne contient que des cases à cocher. Une ligne de texte ajoutée au début disparaît sur le téléphone, et une ligne ajoutée ensuite se colle à la tâche précédente.

Ces comportements ont été lus dans le code de Quillpad 1.5.17.

## Plusieurs ordinateurs

Donnez le même nom au même dossier sur chaque ordinateur : ce nom sert à les relier. Les chemins peuvent différer. Le texte et les anciennes versions d’une note qui n’a aucun fichier restent sur l’ordinateur où vous l’avez créée.
