//! Bibliothèque de notes : tout ce que l'interface peut demander.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::fsio;
use crate::model::{
    Conflict, Direction, Folder, Link, Millis, Note, NoteColor, NoteId, PHONE_FOLDER, Settings,
    TagBox,
};
use crate::names;
use crate::storage::Storage;
use crate::sync;
use crate::text;

/// Notes et réglages de cet ordinateur.
#[derive(Debug)]
pub struct Library {
    pub(crate) storage: Storage,
    pub(crate) settings: Settings,
    pub(crate) notes: BTreeMap<NoteId, Note>,
    damaged: Vec<PathBuf>,
}

/// Réglages d'un dossier, tels que saisis dans l'interface.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FolderInput {
    /// Nom affiché.
    pub name: String,
    /// Chemin choisi.
    pub path: PathBuf,
    /// Sens de circulation.
    pub direction: Direction,
    /// Tags qui rattachent une note d'office.
    pub rule_tags: Vec<String>,
    /// Carnets qui rattachent une note d'office.
    pub rule_notebooks: Vec<String>,
    /// Écrire les tags en tête de fichier.
    pub write_tags: bool,
    /// Sous-dossier où créer les nouveaux fichiers.
    pub inbox: String,
}

/// Tag d'une règle : absent de la note, dans ses tags ou dans son texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleState {
    /// La note ne porte pas le tag.
    Off,
    /// Le tag est dans le champ « Tags ».
    Field,
    /// Le tag est écrit dans le texte : il faut l'y effacer pour le retirer.
    Text,
}

/// Règle d'un dossier, vue depuis une note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRule {
    /// Identifiant du dossier.
    pub folder: String,
    /// Nom du dossier.
    pub name: String,
    /// Tag posé par la case.
    pub tag: String,
    /// État pour cette note.
    pub state: RuleState,
}

/// Texte à garder quand deux versions s'opposent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictChoice {
    /// Le texte présent dans l'application.
    Current,
    /// L'autre texte.
    Other,
    /// Les deux : l'autre texte devient une nouvelle note.
    Both,
}

/// Ancienne version d'une note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    /// Date à laquelle ce texte a été remplacé.
    pub replaced_at: Millis,
    /// Le texte.
    pub text: String,
}

impl Library {
    /// Ouvre le dossier de données, créé au besoin.
    pub fn open(data_dir: impl Into<PathBuf>) -> Result<Self> {
        let storage = Storage::new(data_dir.into());
        let settings = storage.load_settings()?;
        let loaded = storage.load_notes()?;
        Ok(Self {
            storage,
            settings,
            notes: loaded.notes,
            damaged: loaded.damaged,
        })
    }

    /// Réglages de cet ordinateur.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Fiches illisibles mises de côté à l'ouverture.
    #[must_use]
    pub fn damaged(&self) -> &[PathBuf] {
        &self.damaged
    }

    /// Lit une note.
    pub fn note(&self, id: &str) -> Result<&Note> {
        self.notes
            .get(id)
            .filter(|note| !note.purged)
            .ok_or(Error::NoteNotFound)
    }

    fn note_mut(&mut self, id: &str) -> Result<&mut Note> {
        self.notes
            .get_mut(id)
            .filter(|note| !note.purged)
            .ok_or(Error::NoteNotFound)
    }

    pub(crate) fn save(&self, id: &str) -> Result<()> {
        self.storage.save_note(self.note(id)?)
    }

    // ---- Réglages et dossiers -------------------------------------------

    /// Choisit si les nouvelles notes partent d'office vers le téléphone.
    pub fn set_new_notes_to_phone(&mut self, value: bool) -> Result<()> {
        self.settings.new_notes_to_phone = value;
        self.storage.save_settings(&self.settings)
    }

    /// Choisit le tag de la case montrée dans les notes. Vide, il la retire.
    pub fn set_tag_box(&mut self, tag: &str, name: &str) -> Result<()> {
        self.settings.tag_box = if tag.trim().is_empty() {
            None
        } else {
            Some(TagBox {
                tag: text::valid_tag(tag).ok_or(Error::InvalidTag)?,
                name: name.trim().to_owned(),
            })
        };
        self.storage.save_settings(&self.settings)
    }

    /// Règle le dossier échangé avec le téléphone.
    pub fn set_phone_folder(&mut self, path: PathBuf, direction: Direction) -> Result<()> {
        self.store_folder(Folder {
            id: PHONE_FOLDER.to_owned(),
            name: "Quillpad".to_owned(),
            path,
            direction,
            rule_tags: Vec::new(),
            rule_notebooks: Vec::new(),
            write_tags: false,
            inbox: String::new(),
            rules_approved: false,
        })
    }

    /// Ajoute un dossier, ou modifie celui qui porte le même nom.
    /// Renvoie son identifiant.
    pub fn set_folder(&mut self, input: FolderInput) -> Result<String> {
        let name = input.name.trim().to_owned();
        if name.is_empty() {
            return Err(Error::EmptyFolderName);
        }
        let id = names::folder_id(&name);
        if id == PHONE_FOLDER {
            return Err(Error::FolderOverlap);
        }
        self.store_folder(Folder {
            id: id.clone(),
            name,
            path: input.path,
            direction: input.direction,
            rule_tags: clean_labels(input.rule_tags),
            rule_notebooks: clean_labels(input.rule_notebooks),
            write_tags: input.write_tags,
            inbox: clean_inbox(&input.inbox)?,
            rules_approved: false,
        })?;
        Ok(id)
    }

    fn store_folder(&mut self, mut folder: Folder) -> Result<()> {
        let absolute = self.resolve(&folder.path);
        if !absolute.is_dir() {
            return Err(Error::FolderUnavailable);
        }
        for other in self.settings.folders.iter().filter(|f| f.id != folder.id) {
            let other_path = self.resolve(&other.path);
            let same = same_dir(&absolute, &other_path);
            // Quillpad lit aussi les sous-dossiers : une copie placée dans le
            // dossier du téléphone y deviendrait une seconde note.
            let inside_phone = (other.is_phone() && is_inside(&absolute, &other_path))
                || (folder.is_phone() && is_inside(&other_path, &absolute));
            // Un fichier créé là serait lu dans l'autre dossier, et cherché
            // en vain dans celui-ci.
            let inbox_taken = inbox_inside(&folder.inbox, &absolute, &other_path)
                || inbox_inside(&other.inbox, &other_path, &absolute);
            if same || inside_phone || inbox_taken {
                return Err(Error::FolderOverlap);
            }
        }
        folder.path = self.to_portable(&absolute);

        let previous = self.settings.folders.iter().position(|f| f.id == folder.id);
        if let Some(index) = previous {
            let moved = !same_dir(&self.resolve(&self.settings.folders[index].path), &absolute);
            let id = folder.id.clone();
            let old = &self.settings.folders[index];
            folder.rules_approved = old.rules_approved
                && !moved
                && old.rule_tags == folder.rule_tags
                && old.rule_notebooks == folder.rule_notebooks;
            self.settings.folders[index] = folder;
            if moved {
                if id == PHONE_FOLDER {
                    for other in &mut self.settings.folders {
                        other.rules_approved = false;
                    }
                }
                self.unlink_folder(&id)?;
            }
        } else {
            self.settings.folders.push(folder);
        }
        self.storage.save_settings(&self.settings)
    }

    /// Retire un dossier des réglages. Ses fichiers restent en place.
    pub fn remove_folder(&mut self, id: &str) -> Result<()> {
        let before = self.settings.folders.len();
        self.settings.folders.retain(|folder| folder.id != id);
        if self.settings.folders.len() == before {
            return Err(Error::FolderNotFound);
        }
        self.storage.save_settings(&self.settings)?;
        self.unlink_folder(id)
    }

    /// Oublie les liens vers un dossier, mais retient les emplacements :
    /// les fichiers seront reconnus si le dossier revient.
    fn unlink_folder(&mut self, id: &str) -> Result<()> {
        for note in self.notes.values_mut() {
            let (gone, kept): (Vec<Link>, Vec<Link>) = std::mem::take(&mut note.links)
                .into_iter()
                .partition(|link| link.at.folder == id);
            note.links = kept;
            if gone.is_empty() {
                continue;
            }
            note.remote_placements
                .extend(gone.into_iter().filter(|l| !l.released).map(|l| l.at));
            self.storage.save_note(note)?;
        }
        Ok(())
    }

    pub(crate) fn folder(&self, id: &str) -> Result<&Folder> {
        self.settings
            .folders
            .iter()
            .find(|folder| folder.id == id)
            .ok_or(Error::FolderNotFound)
    }

    /// Chemin réel d'un dossier. Un chemin relatif part du dossier de données,
    /// ce qui permet de tout garder sur une clé USB.
    pub(crate) fn resolve(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.storage.root().join(path)
        }
    }

    fn to_portable(&self, absolute: &Path) -> PathBuf {
        absolute
            .strip_prefix(self.storage.root())
            .map_or_else(|_| absolute.to_path_buf(), Path::to_path_buf)
    }

    // ---- Notes -----------------------------------------------------------

    /// Crée une note vide.
    pub fn create_note(&mut self, title: &str, body: &str, now: Millis) -> Result<NoteId> {
        let id = self.free_id(&format!("{now}/{title}"));
        let mut note = Note::new(id.clone(), clean_title(title), text::normalize(body), now);
        note.phone_pending = self.settings.new_notes_to_phone;
        self.storage.save_note(&note)?;
        self.notes.insert(id.clone(), note);
        Ok(id)
    }

    /// Identifiant libre tiré de `seed`.
    pub(crate) fn free_id(&self, seed: &str) -> NoteId {
        let mut id = names::derive_id(seed);
        let mut attempt = 2_u32;
        while self.notes.contains_key(&id) {
            id = names::derive_id(&format!("{seed}#{attempt}"));
            attempt += 1;
        }
        id
    }

    /// Enregistre le texte saisi. Renvoie le nouveau numéro de version.
    ///
    /// Si la note a changé depuis `expected_revision`, les deux textes sont
    /// gardés et un conflit est signalé.
    pub fn save_text(
        &mut self,
        id: &str,
        body: &str,
        expected_revision: u64,
        now: Millis,
    ) -> Result<u64> {
        let body = text::normalize(body);
        let known = self.note(id)?;
        if known.received && known.text != body {
            // Le texte écrit ailleurs reste récupérable une fois repris ici.
            self.storage.push_history(id, &known.text, now)?;
        }
        if known.text != body && known.revision != expected_revision {
            self.keep_other_text(id, now)?;
        }
        let note = self.note_mut(id)?;
        if note.text != body {
            if note.revision == expected_revision {
                note.set_text(body, now);
            } else {
                note.conflict = Some(Conflict {
                    source: None,
                    other_text: body,
                });
            }
        }
        let revision = note.revision;
        self.save(id)?;
        Ok(revision)
    }

    /// Change le titre et renomme le fichier.
    ///
    /// Le fichier du téléphone n'est renommé que si `rename_phone_file` est
    /// vrai : Quillpad y verrait une nouvelle note, sans ses tags ni rappels.
    pub fn rename_note(
        &mut self,
        id: &str,
        title: &str,
        rename_phone_file: bool,
        now: Millis,
    ) -> Result<()> {
        let title = clean_title(title);
        let note = self.note(id)?;
        if note.title == title {
            return Ok(());
        }
        let targets: Vec<String> = note
            .links
            .iter()
            .filter(|link| !link.released && link.base.is_some() && note.sync_enabled)
            .filter(|link| link.at.folder != PHONE_FOLDER || rename_phone_file)
            .map(|link| link.at.folder.clone())
            .collect();
        for folder in targets {
            if self.direction(id, &folder)?.writes() {
                match self.rename_file(id, &folder, &title) {
                    // Dossier absent ou fichier déplacé : le lien garde
                    // l'ancien nom, seul le titre change.
                    Ok(()) | Err(Error::FolderUnavailable | Error::FileChanged) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        let note = self.note_mut(id)?;
        note.title = title;
        note.modified_at = now;
        note.touch(now);
        self.save(id)
    }

    fn rename_file(&mut self, id: &str, folder: &str, title: &str) -> Result<()> {
        let files = self.scan_folder(folder)?;
        let link = self.note(id)?.link(folder).ok_or(Error::FolderNotFound)?;
        let current = link.at.path.clone();
        let Some(source) = files.get(&current) else {
            return Err(Error::FileChanged);
        };
        let extension = current
            .rsplit_once('.')
            .map_or("md", |(_, ext)| ext)
            .to_owned();
        let (parent, _) = current.rsplit_once('/').unwrap_or(("", &current));
        let taken = self.taken_paths(folder, &files, Some(&current));
        let full = |name: &str| {
            let name = name.strip_suffix("md").unwrap_or(name);
            if parent.is_empty() {
                format!("{name}{extension}")
            } else {
                format!("{parent}/{name}{extension}")
            }
        };
        let name =
            names::unique_file_name(title, |name| taken.contains(&names::path_key(&full(name))));
        let path = full(&name);
        if path == current {
            return Ok(());
        }
        let root = self.resolve(&self.folder(folder)?.path);
        std::fs::rename(source, root.join(&path)).map_err(|e| Error::io(source, &e))?;
        if let Some(link) = self.note_mut(id)?.link_mut(folder) {
            link.at.path = path;
        }
        // Le lien suit le fichier tout de suite, même si la suite échoue.
        self.save(id)
    }

    /// Remplace les tags d'une note.
    pub fn set_tags(&mut self, id: &str, tags: Vec<String>, now: Millis) -> Result<()> {
        self.update_meta(id, now, |note| note.tags = clean_labels(tags))
    }

    /// Range la note dans un carnet, ou l'en sort.
    pub fn set_notebook(&mut self, id: &str, notebook: Option<&str>, now: Millis) -> Result<()> {
        let notebook = notebook
            .map(|name| names::nfc(name.trim()))
            .filter(|name| !name.is_empty());
        self.update_meta(id, now, |note| note.notebook = notebook)
    }

    /// Change la couleur de fond. Quillpad ne la lit pas dans ses fichiers :
    /// aucun n'est réécrit.
    pub fn set_color(&mut self, id: &str, color: NoteColor, now: Millis) -> Result<()> {
        self.update_meta(id, now, |note| note.color = color)
    }

    /// Épingle ou libère la note.
    pub fn set_pinned(&mut self, id: &str, pinned: bool, now: Millis) -> Result<()> {
        self.update_meta(id, now, |note| note.pinned = pinned)
    }

    /// Archive ou désarchive la note.
    pub fn set_archived(&mut self, id: &str, archived: bool, now: Millis) -> Result<()> {
        self.update_meta(id, now, |note| note.archived = archived)
    }

    /// Suspend ou reprend la synchronisation. Aucun fichier n'est supprimé.
    pub fn set_sync_enabled(&mut self, id: &str, enabled: bool, now: Millis) -> Result<()> {
        self.update_meta(id, now, |note| note.sync_enabled = enabled)
    }

    /// Donne à la note un sens propre dans un dossier, ou rend la main au
    /// réglage du dossier avec `None`.
    pub fn set_link_direction(
        &mut self,
        id: &str,
        folder: &str,
        direction: Option<Direction>,
    ) -> Result<()> {
        let link = self
            .note_mut(id)?
            .link_mut(folder)
            .ok_or(Error::FolderNotFound)?;
        link.direction = direction;
        self.save(id)
    }

    pub(crate) fn update_meta(
        &mut self,
        id: &str,
        now: Millis,
        change: impl FnOnce(&mut Note),
    ) -> Result<()> {
        let note = self.note_mut(id)?;
        change(note);
        note.touch(now);
        self.save(id)
    }

    /// Sens appliqué à une note dans un dossier.
    pub(crate) fn direction(&self, id: &str, folder: &str) -> Result<Direction> {
        let own = self.note(id)?.link(folder).and_then(|link| link.direction);
        Ok(own.unwrap_or(self.folder(folder)?.direction))
    }

    // ---- Rattachement ----------------------------------------------------

    /// Déplace la note dans un dossier : son fichier y est écrit et relu, puis
    /// l'ancien est supprimé. En cas d'échec, rien n'est supprimé.
    ///
    /// Avec [`PHONE_FOLDER`], la note va sur le téléphone. Ailleurs, elle le
    /// quitte. Les règles ne la reprendront pas.
    pub fn attach(&mut self, id: &str, folder: &str, now: Millis) -> Result<()> {
        let note = self.note(id)?;
        let refused: Vec<String> = self
            .settings
            .folders
            .iter()
            .filter(|other| other.id != folder && sync::matching_rule(note, other).is_some())
            .map(|other| other.id.clone())
            .collect();
        self.move_file(id, folder, None, now)?;
        self.update_meta(id, now, |note| {
            note.sync_enabled = true;
            note.detached_from = refused;
        })
    }

    /// Réserve un nom de fichier. L'écriture se fait à la synchronisation.
    pub(crate) fn add_link(&mut self, id: &str, folder: &str) -> Result<()> {
        let files = self.scan_folder(folder)?;
        let taken = self.taken_paths(folder, &files, None);
        let inbox = &self.folder(folder)?.inbox;
        let full = |name: &str| match inbox.as_str() {
            "" => name.to_owned(),
            inbox => format!("{inbox}/{name}"),
        };
        let path = full(&names::unique_file_name(&self.note(id)?.title, |name| {
            taken.contains(&names::path_key(&full(name)))
        }));
        let note = self.note_mut(id)?;
        note.remote_placements.retain(|at| at.folder != folder);
        note.links.push(Link::new(folder, path));
        Ok(())
    }

    /// Règles par tag des dossiers, et leur état pour cette note.
    pub fn folder_rules(&self, id: &str) -> Result<Vec<FolderRule>> {
        let note = self.note(id)?;
        let in_text = text::hashtags(&note.text);
        Ok(self
            .settings
            .folders
            .iter()
            .filter(|folder| !folder.is_phone() && folder.direction.writes())
            .filter_map(|folder| {
                let carried = |tags: &[String]| {
                    tags.iter()
                        .any(|tag| folder.rule_tags.iter().any(|rule| text::follows(rule, tag)))
                };
                Some(FolderRule {
                    folder: folder.id.clone(),
                    name: folder.name.clone(),
                    tag: folder.rule_tags.first()?.clone(),
                    state: if carried(&in_text) {
                        RuleState::Text
                    } else if carried(&note.tags) {
                        RuleState::Field
                    } else {
                        RuleState::Off
                    },
                })
            })
            .collect())
    }

    /// Pose ou retire le tag qui range la note dans ce dossier. Un tag écrit
    /// dans le texte y reste. Le fichier suit à la synchronisation.
    pub fn set_folder_rule(
        &mut self,
        id: &str,
        folder: &str,
        value: bool,
        now: Millis,
    ) -> Result<()> {
        let rules = self.folder(folder)?.rule_tags.clone();
        let first = rules.first().cloned().ok_or(Error::FolderNotFound)?;
        self.update_meta(id, now, |note| {
            let follows = |tag: &String| rules.iter().any(|rule| text::follows(rule, tag));
            if value {
                if !note.all_tags().iter().any(follows) {
                    note.tags.push(first);
                }
                note.detached_from.retain(|other| other != folder);
                note.local_only = false;
            } else {
                note.tags.retain(|tag| !follows(tag));
            }
        })
    }

    /// Le texte de la note porte-t-il le tag de la case ? `None` sans case.
    pub fn tag_box_checked(&self, id: &str) -> Result<Option<bool>> {
        let note = self.note(id)?;
        let tag_box = self.settings.tag_box.as_ref();
        Ok(tag_box.map(|TagBox { tag, .. }| text::has_tag(&note.text, tag)))
    }

    /// Écrit le tag de la case dans le texte, ou l'en retire. L'ancien texte
    /// reste dans l'historique.
    pub fn check_tag_box(&mut self, id: &str, value: bool, now: Millis) -> Result<()> {
        let TagBox { tag, .. } = self.settings.tag_box.clone().ok_or(Error::InvalidTag)?;
        let note = self.note(id)?;
        let body = if value {
            text::with_tag(&note.text, &tag)
        } else {
            text::without_tag(&note.text, &tag)
        };
        if body == note.text {
            return Ok(());
        }
        let revision = note.revision;
        self.storage.push_history(id, &note.text, now)?;
        self.save_text(id, &body, revision, now)?;
        Ok(())
    }

    /// Garde la note dans l'application seulement : ses fichiers sont
    /// supprimés et plus rien ne lui en crée, jusqu'au prochain rattachement.
    ///
    /// Tous les fichiers sont relus d'abord. Si l'un d'eux contient un texte
    /// que la note n'a pas repris, aucun n'est supprimé.
    pub fn keep_local(&mut self, id: &str, now: Millis) -> Result<()> {
        let note = self.note(id)?;
        if !note.is_live() {
            return Err(Error::NoteNotFound);
        }
        if note.conflict.is_some() {
            return Err(Error::ConflictPending);
        }
        let ours = text::fingerprint(&note.text);
        let mut bodies = Vec::new();
        for link in note.links.iter().filter(|link| !link.released) {
            if !self.direction(id, &link.at.folder)?.writes() {
                return Err(Error::FolderReceiveOnly);
            }
            let Some(body) = self.read_body(note, link)? else {
                continue;
            };
            let theirs = text::fingerprint(&body.text);
            if theirs != ours && link.base.as_ref() != Some(&theirs) {
                return Err(Error::FileChanged);
            }
            bodies.push(body);
        }
        for body in &bodies {
            // L'en-tête d'Obsidian n'est pas dans la note : on le met de côté.
            if let Some(header) = &body.header {
                let whole = format!("{header}{}", body.text);
                self.storage.push_history(id, &whole, now)?;
            }
        }
        for body in &bodies {
            fsio::remove(&body.path)?;
        }
        self.update_meta(id, now, |note| {
            note.local_only = true;
            note.phone_pending = false;
            note.sync_enabled = true;
            note.links.retain(|link| link.released);
            note.remote_placements.clear();
        })
    }

    // ---- Corbeille -------------------------------------------------------

    /// Met la note à la corbeille. Ses fichiers sont supprimés à la
    /// synchronisation suivante, sauf s'ils ont changé entre-temps.
    pub fn trash(&mut self, id: &str, now: Millis) -> Result<()> {
        let mut receive_only = Vec::new();
        for link in &self.note(id)?.links {
            if !link.released && !self.direction(id, &link.at.folder)?.writes() {
                receive_only.push(link.at.folder.clone());
            }
        }
        self.keep_other_text(id, now)?;
        let note = self.note_mut(id)?;
        if !note.is_live() {
            return Ok(());
        }
        note.trashed_at = Some(now);
        note.conflict = None;
        note.restore_to = note
            .links
            .iter()
            .filter(|link| !link.released)
            .map(|link| link.at.folder.clone())
            .collect();
        let paused = !note.sync_enabled;
        for link in &mut note.links {
            link.released |= paused || receive_only.contains(&link.at.folder);
        }
        note.touch(now);
        self.save(id)
    }

    /// Sort la note de la corbeille et la renvoie dans ses dossiers.
    pub fn restore(&mut self, id: &str, now: Millis) -> Result<()> {
        let note = self.note_mut(id)?;
        if note.is_live() {
            return Ok(());
        }
        note.trashed_at = None;
        note.touch(now);
        let targets = std::mem::take(&mut note.restore_to);
        for link in &mut note.links {
            // Fichier resté en place, ou pas encore supprimé : on le reprend.
            link.released = false;
        }
        for folder in targets {
            let known = self.folder(&folder).is_ok_and(|f| f.direction.writes());
            if known && self.note(id)?.link(&folder).is_none() {
                match self.add_link(id, &folder) {
                    Ok(()) | Err(Error::FolderUnavailable) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        self.save(id)
    }

    /// Efface pour de bon une note de la corbeille.
    pub fn purge(&mut self, id: &str) -> Result<()> {
        let note = self.note_mut(id)?;
        if note.is_live() {
            return Err(Error::NoteNotFound);
        }
        if note.links.is_empty() {
            self.notes.remove(id);
            return self.storage.delete_note(id);
        }
        // Un fichier existe encore. On garde sa trace, sans le texte, pour
        // qu'il ne revienne pas comme une nouvelle note.
        note.text.clear();
        note.tags.clear();
        note.notebook = None;
        note.purged = true;
        let stub = note.clone();
        self.storage.delete_note(id)?;
        self.storage.save_note(&stub)
    }

    // ---- Conflits et anciennes versions ----------------------------------

    /// Tranche un conflit. Le texte écarté reste dans les anciennes versions.
    pub fn resolve_conflict(
        &mut self,
        id: &str,
        choice: ConflictChoice,
        now: Millis,
    ) -> Result<Option<NoteId>> {
        let Some(conflict) = self.note(id)?.conflict.clone() else {
            return Ok(None);
        };
        let current = self.note(id)?.text.clone();
        let other = conflict.other_text;
        let created = match choice {
            ConflictChoice::Current => {
                self.storage.push_history(id, &other, now)?;
                None
            }
            ConflictChoice::Other => {
                self.storage.push_history(id, &current, now)?;
                let note = self.note_mut(id)?;
                note.set_text(other.clone(), now);
                note.received = true;
                None
            }
            ConflictChoice::Both => {
                let source = self.note(id)?;
                let title = format!("{} (autre version)", source.title);
                let (tags, notebook) = (source.tags.clone(), source.notebook.clone());
                let color = source.color;
                let copy = self.create_note(&title, &other, now)?;
                let local_only = self.note(id)?.local_only;
                let created = self.note_mut(&copy)?;
                created.received = true;
                created.color = color;
                created.local_only = local_only;
                created.phone_pending &= !local_only;
                self.set_tags(&copy, tags, now)?;
                self.set_notebook(&copy, notebook.as_deref(), now)?;
                Some(copy)
            }
        };
        let note = self.note_mut(id)?;
        note.conflict = None;
        if let Some(source) = conflict.source
            && let Some(link) = note.link_mut(&source.folder)
        {
            // Le fichier est désormais connu : seul le texte choisi diffère.
            link.base = Some(text::fingerprint(&other));
        }
        self.save(id)?;
        Ok(created)
    }

    /// Range l'autre texte d'un conflit avec les anciennes versions, avant
    /// que le conflit ne soit remplacé ou abandonné.
    fn keep_other_text(&self, id: &str, now: Millis) -> Result<()> {
        match &self.note(id)?.conflict {
            Some(conflict) => self.storage.push_history(id, &conflict.other_text, now),
            None => Ok(()),
        }
    }

    /// Anciennes versions, de la plus récente à la plus vieille.
    pub fn history(&self, id: &str) -> Result<Vec<HistoryEntry>> {
        self.note(id)?;
        let mut entries = Vec::new();
        for replaced_at in self.storage.history(id)? {
            if let Some(text) = self.storage.read_history(id, replaced_at)? {
                entries.push(HistoryEntry { replaced_at, text });
            }
        }
        Ok(entries)
    }

    /// Reprend une ancienne version. Le texte actuel rejoint les anciennes.
    pub fn restore_version(&mut self, id: &str, replaced_at: Millis, now: Millis) -> Result<()> {
        let old = self
            .storage
            .read_history(id, replaced_at)?
            .ok_or(Error::NoteNotFound)?;
        let current = self.note(id)?.text.clone();
        self.storage.push_history(id, &current, now)?;
        self.note_mut(id)?.set_text(old, now);
        self.save(id)
    }
}

fn clean_title(title: &str) -> String {
    names::nfc(title.trim()).replace(['\n', '\r'], " ")
}

/// Retire espaces, vides et doublons d'une liste de tags ou de carnets.
fn clean_labels(labels: Vec<String>) -> Vec<String> {
    let mut clean: Vec<String> = Vec::new();
    for label in labels {
        let label = names::nfc(label.trim().trim_start_matches('#'));
        if !label.is_empty() && !clean.contains(&label) {
            clean.push(label);
        }
    }
    clean
}

/// Sous-dossier d'arrivée avec des `/`, sans rien au début ni à la fin.
fn clean_inbox(value: &str) -> Result<String> {
    let inbox = names::nfc(value.trim()).replace('\\', "/");
    let inbox = inbox.trim_matches('/');
    // Un dossier caché n'est pas lu : ses fichiers passeraient pour effacés.
    let refused = |part: &str| part.starts_with('.') || names::file_stem(part) != part;
    if !inbox.is_empty() && inbox.split('/').any(refused) {
        return Err(Error::InvalidInbox);
    }
    Ok(inbox.to_owned())
}

/// Le sous-dossier d'arrivée de `root` tombe-t-il dans `other` ?
fn inbox_inside(inbox: &str, root: &Path, other: &Path) -> bool {
    let other = canonical(other);
    let Some(inner) = other
        .strip_prefix(canonical(root))
        .ok()
        .and_then(fsio::relative_key)
    else {
        return false;
    };
    !inner.is_empty()
        && format!("{}/", names::path_key(inbox))
            .starts_with(&format!("{}/", names::path_key(&inner)))
}

fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn same_dir(a: &Path, b: &Path) -> bool {
    canonical(a) == canonical(b)
}

fn is_inside(child: &Path, parent: &Path) -> bool {
    canonical(child).starts_with(canonical(parent))
}
