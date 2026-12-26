//! Moteur de synchronisation.
//!
//! Une note a un seul fichier, dans un seul dossier : celui du téléphone, ou
//! celui qu'une règle ou l'utilisateur lui donne. L'application garde
//! l'empreinte du dernier texte commun (`base`). Comparer la note et le
//! fichier à cette base dit qui a changé :
//!
//! - le fichier seul : la note prend son texte ;
//! - la note seule : le fichier est réécrit ;
//! - les deux : conflit, personne n'est écrasé ;
//! - fichier absent : déplacement si on le retrouve, sinon effacement,
//!   après un délai et sous réserve qu'il ne soit pas massif.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::fsio::{self, Scan};
use crate::library::Library;
use crate::model::{
    AppliedRule, Conflict, Departure, Folder, Link, Millis, Note, NoteId, PHONE_FOLDER, Placement,
};
use crate::names;
use crate::shared::{SharedNote, SharedStore};
use crate::text;

/// Durée d'absence avant qu'un fichier compte comme effacé. Elle laisse aux
/// outils de synchronisation le temps de terminer un renommage.
const DELETION_GRACE: Millis = 2 * 60 * 1000;
/// Pause d'écriture avant l'envoi d'une nouvelle note : le nom du fichier
/// vient du titre, qui doit être terminé.
const NEW_NOTE_PAUSE: Millis = 30 * 1000;
/// Part de lignes communes qui fait reconnaître un fichier renommé et modifié.
const RENAME_SIMILARITY: usize = 60;
/// Durée pendant laquelle un fichier revenu là où la note se trouvait est
/// reconnu comme le sien. Au-delà, le même nom désigne une autre note.
const RETURN_WINDOW: Millis = 30 * 24 * 60 * 60 * 1000;

/// Événement à signaler à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Notice {
    /// Dossier absent du disque, laissé de côté.
    FolderUnavailable {
        /// Nom du dossier.
        folder: String,
    },
    /// Fichier illisible, laissé intact.
    Unreadable {
        /// Titre de la note ou chemin du fichier.
        name: String,
    },
    /// Fichier effacé ailleurs alors que la note avait changé ici : gardée.
    KeptAfterDeletion {
        /// Titre de la note.
        title: String,
        /// Nom du dossier.
        folder: String,
    },
    /// Écriture refusée par le système.
    WriteFailed {
        /// Titre de la note.
        title: String,
        /// Message du système.
        message: String,
    },
}

/// Effacements en attente de confirmation dans un dossier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspendedDeletion {
    /// Identifiant du dossier.
    pub folder: String,
    /// Nom du dossier.
    pub folder_name: String,
    /// Titres des notes concernées.
    pub titles: Vec<String>,
}

/// Notes qu'une règle va sortir du téléphone, en attente d'accord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relocation {
    /// Identifiant du dossier d'arrivée.
    pub folder: String,
    /// Nom du dossier d'arrivée.
    pub folder_name: String,
    /// Titres des notes concernées.
    pub titles: Vec<String>,
}

/// Bilan d'une synchronisation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    /// Notes créées depuis un fichier.
    pub created: usize,
    /// Notes mises à jour depuis un fichier.
    pub received: usize,
    /// Fichiers écrits.
    pub sent: usize,
    /// Notes mises à la corbeille car effacées ailleurs.
    pub trashed: usize,
    /// Notes en conflit.
    pub conflicts: usize,
    /// Effacements suspendus.
    pub suspended: Vec<SuspendedDeletion>,
    /// Départs du téléphone à confirmer.
    pub relocations: Vec<Relocation>,
    /// Événements à signaler.
    pub notices: Vec<Notice>,
}

/// Contenu d'un fichier, en-tête YAML mis à part.
pub(crate) struct Body {
    pub path: PathBuf,
    pub text: String,
    pub header: Option<String>,
}

type Scans = BTreeMap<String, Scan>;

impl Library {
    /// Synchronise les notes avec tous les dossiers disponibles.
    pub fn sync(&mut self, now: Millis) -> Result<SyncReport> {
        let mut report = SyncReport::default();
        let scans = self.scan_all(&mut report);
        let store = scans
            .contains_key(PHONE_FOLDER)
            .then(|| self.folder(PHONE_FOLDER).ok())
            .flatten()
            .map(|folder| SharedStore::open(&self.resolve(&folder.path)))
            .transpose()?;
        let shared = store
            .as_ref()
            .map_or(Ok(BTreeMap::new()), SharedStore::load)?;

        self.adopt_shared(&shared)?;
        self.apply_trash(&scans, now, &mut report)?;
        self.follow_moves(&scans, now)?;
        self.discover_shared(&shared, &scans, &mut report)?;
        self.rejoin_returned_files(&scans, now)?;
        self.discover_phone_files(&scans, now, &mut report)?;
        self.receive(now, &scans, &mut report)?;
        self.apply_deletions(&scans, now, &mut report)?;
        self.place(&scans, now, &mut report)?;
        self.send(&scans, &mut report);
        if let Some(store) = store {
            self.publish_shared(&store, &shared)?;
        }
        report.conflicts = self
            .notes
            .values()
            .filter(|note| note.is_live() && note.conflict.is_some())
            .count();
        Ok(report)
    }

    /// Confirme les effacements suspendus d'un dossier : les notes dont le
    /// fichier manque toujours rejoignent la corbeille.
    pub fn confirm_deletions(&mut self, folder: &str, now: Millis) -> Result<usize> {
        let files = self.scan_folder(folder)?;
        let ids = self.missing_since(folder, &files, now - DELETION_GRACE);
        for id in &ids {
            self.trash_deleted(id, folder, now)?;
        }
        Ok(ids.len())
    }

    /// Refuse les effacements suspendus : les fichiers seront réécrits.
    pub fn reject_deletions(&mut self, folder: &str) -> Result<usize> {
        let files = self.scan_folder(folder)?;
        let ids = self.missing_since(folder, &files, Millis::MAX);
        for id in &ids {
            if let Some(link) = self.notes.get_mut(id).and_then(|n| n.link_mut(folder)) {
                link.base = None;
                link.missing_since = None;
            }
            self.save(id)?;
        }
        Ok(ids.len())
    }

    // ---- Lecture des dossiers --------------------------------------------

    fn scan_all(&self, report: &mut SyncReport) -> Scans {
        let mut scans = Scans::new();
        for folder in &self.settings.folders {
            match self.scan_folder(&folder.id) {
                Ok(files) => {
                    scans.insert(folder.id.clone(), files);
                }
                Err(_) => report.notices.push(Notice::FolderUnavailable {
                    folder: folder.name.clone(),
                }),
            }
        }
        scans
    }

    pub(crate) fn scan_folder(&self, id: &str) -> Result<Scan> {
        let folder = self.folder(id)?;
        let root = self.resolve(&folder.path);
        if !root.is_dir() {
            return Err(Error::FolderUnavailable);
        }
        let others: Vec<PathBuf> = self
            .settings
            .folders
            .iter()
            .filter(|other| other.id != id)
            .map(|other| self.resolve(&other.path))
            .collect();
        let depth = if folder.is_phone() { 2 } else { usize::MAX };
        fsio::scan(&root, depth, &others)
    }

    /// Lit le fichier d'un lien, ou `None` s'il n'existe pas.
    pub(crate) fn read_body(&self, note: &Note, link: &Link) -> Result<Option<Body>> {
        let is_phone = link.at.folder == PHONE_FOLDER;
        let root = self.resolve(&self.folder(&link.at.folder)?.path);
        let direct = root.join(&link.at.path);
        if direct.is_file() {
            return read_file(&direct, is_phone, &note.text);
        }
        // Certains systèmes écrivent les accents autrement.
        let files = self.scan_folder(&link.at.folder)?;
        match files.get(&link.at.path) {
            Some(path) => read_file(path, is_phone, &note.text),
            None => Ok(None),
        }
    }

    /// Chemins déjà pris dans un dossier, par un fichier ou par une note.
    pub(crate) fn taken_paths(
        &self,
        folder: &str,
        files: &Scan,
        except: Option<&str>,
    ) -> HashSet<String> {
        files
            .keys()
            .map(String::as_str)
            .chain(
                self.notes
                    .values()
                    .flat_map(|note| &note.links)
                    .filter(|link| link.at.folder == folder)
                    .map(|link| link.at.path.as_str()),
            )
            .filter(|path| Some(*path) != except)
            .map(names::path_key)
            .collect()
    }

    /// Fichiers déjà liés à une note, corbeille comprise.
    fn claimed(&self) -> HashSet<Placement> {
        self.notes
            .values()
            .flat_map(|note| note.links.iter().map(|link| link.at.clone()))
            .collect()
    }

    // ---- Attributs partagés ----------------------------------------------

    fn adopt_shared(&mut self, shared: &BTreeMap<NoteId, SharedNote>) -> Result<()> {
        for (id, theirs) in shared {
            let Some(note) = self
                .notes
                .get_mut(id)
                .filter(|note| note.is_live() && !note.local_only)
            else {
                continue;
            };
            let newer = SharedNote::from_note(note)
                .map_or(theirs.meta_modified_at > note.meta_modified_at, |ours| {
                    theirs.supersedes(&ours)
                });
            if newer {
                theirs.apply_to(note);
                self.save(id)?;
            }
        }
        Ok(())
    }

    fn publish_shared(
        &self,
        store: &SharedStore,
        shared: &BTreeMap<NoteId, SharedNote>,
    ) -> Result<()> {
        for note in self.notes.values() {
            let theirs = shared.get(&note.id);
            if let Some(trashed_at) = note.trashed_at {
                let obsolete = theirs.is_some_and(|t| t.meta_modified_at <= trashed_at);
                if obsolete && note.links.iter().all(|link| link.released) {
                    store.remove(&note.id)?;
                }
                continue;
            }
            let Some(ours) = SharedNote::from_note(note) else {
                if theirs.is_some() {
                    store.remove(&note.id)?;
                }
                continue;
            };
            if theirs.is_none_or(|theirs| ours.supersedes(theirs)) {
                store.save(&ours)?;
            }
        }
        Ok(())
    }

    // ---- Corbeille -------------------------------------------------------

    /// Supprime les fichiers des notes mises à la corbeille dans
    /// l'application. Un fichier modifié depuis ramène la note.
    fn apply_trash(&mut self, scans: &Scans, now: Millis, report: &mut SyncReport) -> Result<()> {
        let ids: Vec<NoteId> = self
            .notes
            .values()
            .filter(|note| !note.is_live() && !note.links.is_empty())
            .map(|note| note.id.clone())
            .collect();
        for id in ids {
            let Some(mut note) = self.notes.get(&id).cloned() else {
                continue;
            };
            // Le fichier d'un dossier absent attendra le retour du dossier.
            note.links.retain(|link| {
                scans
                    .get(&link.at.folder)
                    .is_none_or(|files| files.contains_key(&link.at.path))
            });
            if let Some(body) = changed_since_trash(&note, scans) {
                note.trashed_at = None;
                note.purged = false;
                note.restore_to.clear();
                self.storage.push_history(&id, &note.text, now)?;
                note.set_text(body, now);
                note.received = true;
                report.received += 1;
            } else {
                note.links.retain(|link| {
                    let path = scans
                        .get(&link.at.folder)
                        .and_then(|files| files.get(&link.at.path));
                    match path {
                        Some(path) if !link.released && is_unchanged(path, link, &note.text) => {
                            match fsio::remove(path) {
                                Ok(()) => false,
                                Err(e) => {
                                    report.notices.push(write_failed(&note.title, &e));
                                    true
                                }
                            }
                        }
                        _ => true,
                    }
                });
            }
            if note.purged && note.links.is_empty() {
                self.notes.remove(&id);
                self.storage.delete_note(&id)?;
            } else {
                self.storage.save_note(&note)?;
                self.notes.insert(id, note);
            }
        }
        Ok(())
    }

    // ---- Déplacements et effacements -------------------------------------

    /// Repère les fichiers manquants et cherche où ils sont passés.
    fn follow_moves(&mut self, scans: &Scans, now: Millis) -> Result<()> {
        let mut orphans: Option<HashMap<String, Vec<(Placement, String)>>> = None;
        let ids: Vec<NoteId> = self.notes.keys().cloned().collect();
        for id in ids {
            let Some(mut note) = self.notes.get(&id).filter(|n| n.is_live()).cloned() else {
                continue;
            };
            let before = note.clone();
            note.links.retain(|link| {
                let gone = scans
                    .get(&link.at.folder)
                    .is_some_and(|files| !files.contains_key(&link.at.path));
                // Un fichier revenu puis reparti d'un dossier que la note a
                // quitté n'est pas un effacement.
                let left = before.departure(&link.at).is_some();
                !((link.released || left) && gone)
            });
            if note.sync_enabled {
                for index in (0..note.links.len()).rev() {
                    let link = &note.links[index];
                    let Some(files) = scans.get(&link.at.folder) else {
                        continue;
                    };
                    if files.contains_key(&link.at.path) {
                        note.links[index].missing_since = None;
                        continue;
                    }
                    if link.base.is_none() {
                        continue;
                    }
                    let orphans = match &mut orphans {
                        Some(orphans) => orphans,
                        empty => empty.insert(self.orphans(scans)),
                    };
                    if let Some(found) = take_moved(orphans, link, &note.text) {
                        let folder = found.folder.clone();
                        let crossed = folder != link.at.folder;
                        relocate(&mut note, index, found);
                        if crossed {
                            // Rangée à la main : les règles ne la reprennent pas.
                            note.ruled_by = None;
                            note.departures.retain(|known| known.at.folder != folder);
                            note.detached_from = self
                                .settings
                                .folders
                                .iter()
                                .filter(|f| f.id != folder && matching_rule(&note, f).is_some())
                                .map(|f| f.id.clone())
                                .collect();
                        }
                    } else {
                        note.links[index].missing_since.get_or_insert(now);
                    }
                }
            }
            if note != before {
                self.storage.save_note(&note)?;
                self.notes.insert(id, note);
            }
        }
        Ok(())
    }

    /// Fichiers liés à aucune note, classés par empreinte de leur texte.
    fn orphans(&self, scans: &Scans) -> HashMap<String, Vec<(Placement, String)>> {
        let claimed = self.claimed();
        let mut orphans: HashMap<String, Vec<(Placement, String)>> = HashMap::new();
        for (folder, files) in scans {
            for (key, path) in files {
                let at = Placement {
                    folder: folder.clone(),
                    path: key.clone(),
                };
                if claimed.contains(&at) {
                    continue;
                }
                if let Ok(Some(body)) = read_file(path, folder == PHONE_FOLDER, "") {
                    orphans
                        .entry(text::fingerprint(&body.text))
                        .or_default()
                        .push((at, body.text));
                }
            }
        }
        orphans
    }

    /// Notes synchronisées dont le fichier manque depuis `limit` ou avant.
    fn missing_since(&self, folder: &str, files: &Scan, limit: Millis) -> Vec<NoteId> {
        self.notes
            .values()
            .filter(|note| note.is_live() && note.sync_enabled)
            .filter(|note| {
                note.link(folder).is_some_and(|link| {
                    !files.contains_key(&link.at.path)
                        && link.missing_since.is_some_and(|since| since <= limit)
                })
            })
            .map(|note| note.id.clone())
            .collect()
    }

    fn apply_deletions(
        &mut self,
        scans: &Scans,
        now: Millis,
        report: &mut SyncReport,
    ) -> Result<()> {
        for folder in self.settings.folders.clone() {
            let Some(files) = scans.get(&folder.id) else {
                continue;
            };
            // Le seuil compte toutes les absences, même récentes.
            let absent = self.missing_since(&folder.id, files, Millis::MAX);
            let linked = self
                .notes
                .values()
                .filter(|note| note.is_live() && note.sync_enabled)
                .filter(|note| note.link(&folder.id).is_some_and(|l| l.base.is_some()))
                .count();
            if is_massive(absent.len(), linked) {
                report.suspended.push(SuspendedDeletion {
                    folder: folder.id.clone(),
                    folder_name: folder.name.clone(),
                    titles: absent
                        .iter()
                        .filter_map(|id| self.notes.get(id))
                        .map(|note| note.title.clone())
                        .collect(),
                });
                continue;
            }
            for id in self.missing_since(&folder.id, files, now - DELETION_GRACE) {
                self.apply_deletion(&id, &folder, now, report)?;
            }
        }
        Ok(())
    }

    fn apply_deletion(
        &mut self,
        id: &str,
        folder: &Folder,
        now: Millis,
        report: &mut SyncReport,
    ) -> Result<()> {
        let reads = self.direction(id, &folder.id)?.reads();
        let note = self.note(id)?;
        let edited = note
            .link(&folder.id)
            .is_some_and(|link| link.base != Some(text::fingerprint(&note.text)));
        if reads && !edited && note.conflict.is_none() {
            report.trashed += 1;
            return self.trash_deleted(id, &folder.id, now);
        }
        if reads {
            report.notices.push(Notice::KeptAfterDeletion {
                title: note.title.clone(),
                folder: folder.name.clone(),
            });
        }
        // Le texte a changé ici, ou ce dossier ne fait que recevoir :
        // la note reste, sans ce fichier.
        if let Some(note) = self.notes.get_mut(id) {
            note.links.retain(|link| link.at.folder != folder.id);
            note.detached_from.push(folder.id.clone());
            note.touch(now);
        }
        self.save(id)
    }

    /// Met à la corbeille une note effacée dans `folder`.
    fn trash_deleted(&mut self, id: &str, folder: &str, now: Millis) -> Result<()> {
        self.trash(id, now)?;
        if let Some(note) = self.notes.get_mut(id) {
            note.links.retain(|link| link.at.folder != folder);
        }
        self.save(id)
    }

    // ---- Découverte ------------------------------------------------------

    /// Relie les fichiers décrits par un autre ordinateur.
    fn discover_shared(
        &mut self,
        shared: &BTreeMap<NoteId, SharedNote>,
        scans: &Scans,
        report: &mut SyncReport,
    ) -> Result<()> {
        let mut claimed = self.claimed();
        let mut is_available = |at: &Placement| {
            let exists = scans
                .get(&at.folder)
                .is_some_and(|files| files.contains_key(&at.path));
            exists && claimed.insert(at.clone())
        };

        // Notes connues ici : leurs fichiers arrivent après la fiche.
        for note in self.notes.values_mut().filter(|note| note.is_live()) {
            let mut linked = false;
            let placements = std::mem::take(&mut note.remote_placements);
            for at in placements {
                let free = !note.links.iter().any(|l| l.at.folder == at.folder);
                // `rejoin_returned_files` compare d'abord ces fichiers-là.
                if free && note.departure(&at).is_none() && is_available(&at) {
                    note.links.push(Link::new(&at.folder, at.path));
                    linked = true;
                } else {
                    note.remote_placements.push(at);
                }
            }
            if linked {
                self.storage.save_note(note)?;
            }
        }

        self.adopt_ids(shared)?;

        // Notes inconnues ici, ou sorties de la corbeille ailleurs.
        for (id, theirs) in shared {
            if self.notes.get(id).is_some_and(Note::is_live) {
                continue;
            }
            let mut links: Vec<Link> = Vec::new();
            for at in &theirs.placements {
                if !links.iter().any(|link| link.at.folder == at.folder) && is_available(at) {
                    links.push(Link::new(&at.folder, at.path.clone()));
                }
            }
            let first = links.iter().find_map(|link| {
                let path = scans.get(&link.at.folder)?.get(&link.at.path)?;
                let body = read_file(path, link.at.folder == PHONE_FOLDER, "").ok()??;
                Some((body.text, fsio::modified_at(path)))
            });
            let Some((body, modified)) = first else {
                continue;
            };
            let mut note = Note::new(id.clone(), theirs.title.clone(), body, theirs.created_at);
            note.revision = self.notes.get(id).map_or(0, |old| old.revision + 1);
            note.modified_at = modified.unwrap_or(theirs.created_at);
            note.links = links;
            note.received = true;
            theirs.apply_to(&mut note);
            self.storage.save_note(&note)?;
            self.notes.insert(id.clone(), note);
            report.created += 1;
        }
        Ok(())
    }

    /// Une fiche arrivée après son fichier porte parfois un autre identifiant,
    /// si le fichier a été renommé. La note locale, encore vierge de tout
    /// réglage, prend alors celui de la fiche.
    fn adopt_ids(&mut self, shared: &BTreeMap<NoteId, SharedNote>) -> Result<()> {
        for (id, theirs) in shared {
            if theirs.meta_modified_at == 0 || self.notes.contains_key(id) {
                continue;
            }
            let twin = self
                .notes
                .values()
                .find(|note| {
                    note.is_live()
                        && note.meta_modified_at == 0
                        && note
                            .links
                            .iter()
                            .any(|link| theirs.placements.contains(&link.at))
                })
                .map(|note| note.id.clone());
            let Some(mut note) = twin.and_then(|old| self.notes.remove(&old)) else {
                continue;
            };
            let old = std::mem::replace(&mut note.id, id.clone());
            theirs.apply_to(&mut note);
            self.storage.save_note(&note)?;
            self.notes.insert(id.clone(), note);
            self.storage.delete_note(&old)?;
        }
        Ok(())
    }

    /// Reconnaît un fichier recréé là où la note se trouvait avant : le
    /// téléphone a pu la modifier avant d'apprendre son départ. Son texte est
    /// alors repris comme un changement, et [`Self::place`] réunit les deux.
    fn rejoin_returned_files(&mut self, scans: &Scans, now: Millis) -> Result<()> {
        let claimed = self.claimed();
        let ids: Vec<NoteId> = self.notes.keys().cloned().collect();
        for id in ids {
            let Some(mut note) = self
                .notes
                .get(&id)
                .filter(|n| n.is_live() && n.sync_enabled && !n.departures.is_empty())
                .cloned()
            else {
                continue;
            };
            let before = note.clone();
            for left in &before.departures {
                let Some(path) = scans
                    .get(&left.at.folder)
                    .and_then(|files| files.get(&left.at.path))
                else {
                    continue;
                };
                if let Some(link) = note.links.iter_mut().find(|link| link.at == left.at) {
                    link.released = false;
                    continue;
                }
                let is_phone = left.at.folder == PHONE_FOLDER;
                if claimed.contains(&left.at) || now - left.since > RETURN_WINDOW {
                    continue;
                }
                let Ok(Some(body)) = read_file(path, is_phone, &note.text) else {
                    continue;
                };
                let extended = !note.text.trim().is_empty() && body.text.contains(note.text.trim());
                let same = body.text == note.text
                    || extended
                    || left.base.as_ref() == Some(&text::fingerprint(&body.text))
                    || text::similarity(&note.text, &body.text) >= RENAME_SIMILARITY;
                // Sur le téléphone, un texte sans rapport passe par un conflit :
                // l'utilisateur dit s'il s'agit d'une autre note.
                if same || is_phone {
                    let mut link = Link::new(&left.at.folder, left.at.path.clone());
                    link.base = if extended {
                        // Le texte actuel y est en entier : rien à trancher.
                        Some(text::fingerprint(&note.text))
                    } else {
                        left.base.clone().filter(|_| same)
                    };
                    note.links.push(link);
                    note.remote_placements.retain(|at| at != &left.at);
                }
            }
            if note != before {
                self.storage.save_note(&note)?;
                self.notes.insert(id, note);
            }
        }
        Ok(())
    }

    /// Crée une note pour chaque fichier nouveau dans le dossier du téléphone.
    fn discover_phone_files(
        &mut self,
        scans: &Scans,
        now: Millis,
        report: &mut SyncReport,
    ) -> Result<()> {
        let Some(files) = scans.get(PHONE_FOLDER) else {
            return Ok(());
        };
        if !self.folder(PHONE_FOLDER)?.direction.reads() {
            return Ok(());
        }
        let claimed = self.claimed();
        for (key, path) in files {
            let at = Placement {
                folder: PHONE_FOLDER.to_owned(),
                path: key.clone(),
            };
            if claimed.contains(&at) {
                continue;
            }
            let body = match read_file(path, true, "") {
                Ok(Some(body)) => body,
                // Supprimé depuis le début de la synchronisation.
                Ok(None) => continue,
                Err(_) => {
                    report
                        .notices
                        .push(Notice::Unreadable { name: key.clone() });
                    continue;
                }
            };
            let title = names::title_from_path(key);
            // Une note importée d'une sauvegarde retrouve ainsi son fichier.
            let twin = self.notes.values_mut().find(|note| {
                note.is_live()
                    && !note.local_only
                    && !note.links.iter().any(|l| l.at.folder == PHONE_FOLDER)
                    && note.text == body.text
                    && names::file_stem(&note.title) == names::file_stem(&title)
            });
            let mut link = Link::new(PHONE_FOLDER, key.clone());
            link.base = Some(text::fingerprint(&body.text));
            if let Some(note) = twin {
                note.phone_pending = false;
                note.links.push(link);
                self.storage.save_note(note)?;
                continue;
            }
            let created_at = fsio::modified_at(path).unwrap_or(now);
            let id = self.free_id(&format!("{PHONE_FOLDER}/{key}"));
            let mut note = Note::new(id.clone(), title, body.text, created_at);
            note.received = true;
            note.links.push(link);
            self.storage.save_note(&note)?;
            self.notes.insert(id, note);
            report.created += 1;
        }
        Ok(())
    }

    // ---- Échanges --------------------------------------------------------

    /// Fait entrer dans l'application les changements des fichiers.
    fn receive(&mut self, now: Millis, scans: &Scans, report: &mut SyncReport) -> Result<()> {
        let ids: Vec<NoteId> = self.notes.keys().cloned().collect();
        for id in ids {
            let Some(mut note) = self
                .notes
                .get(&id)
                .filter(|note| note.is_live() && note.sync_enabled)
                .cloned()
            else {
                continue;
            };
            let before = note.clone();
            // D'abord les fichiers déjà connus : une copie qui vient d'arriver
            // se compare ensuite au texte à jour.
            let mut order: Vec<usize> = (0..note.links.len()).collect();
            order.sort_by_key(|&index| note.links[index].base.is_none());
            for index in order {
                let link = note.links[index].clone();
                let path = scans
                    .get(&link.at.folder)
                    .and_then(|files| files.get(&link.at.path));
                let (Some(path), false) = (path, link.released) else {
                    continue;
                };
                let body = match read_file(path, link.at.folder == PHONE_FOLDER, &note.text) {
                    Ok(Some(body)) => body,
                    Ok(None) => continue,
                    Err(_) => {
                        report.notices.push(Notice::Unreadable {
                            name: note.title.clone(),
                        });
                        continue;
                    }
                };
                let reads = self.direction(&id, &link.at.folder)?.reads();
                if receive_file(&mut note, index, body, reads, now) {
                    self.storage.push_history(&id, &before.text, now)?;
                    report.received += 1;
                }
            }
            if let Some(old) = &before.conflict
                && note.conflict.as_ref() != Some(old)
            {
                self.storage.push_history(&id, &old.other_text, now)?;
            }
            if note != before {
                self.storage.save_note(&note)?;
                self.notes.insert(id, note);
            }
        }
        Ok(())
    }

    /// Met chaque note à sa place : un seul fichier, dans un seul dossier.
    fn place(&mut self, scans: &Scans, now: Millis, report: &mut SyncReport) -> Result<()> {
        let ids: Vec<NoteId> = self.notes.keys().cloned().collect();
        for id in ids {
            let Some(note) = self.notes.get(&id) else {
                continue;
            };
            let Some((folder, rule)) = self.destination(note, now) else {
                continue;
            };
            let settled = note
                .links
                .iter()
                .all(|link| link.released || link.at.folder == folder);
            if settled && note.link(&folder).is_some() {
                if note.ruled_by != rule {
                    self.update_meta(&id, now, |note| note.ruled_by = rule)?;
                }
                continue;
            }
            // Dossier absent, ou fichier introuvable pour l'instant : on attend.
            let reachable = scans.contains_key(&folder)
                && note.links.iter().filter(|link| !link.released).all(|link| {
                    scans.contains_key(&link.at.folder) && link.missing_since.is_none()
                });
            if !reachable || self.needs_approval(note, &folder) {
                continue;
            }
            match self.move_file(&id, &folder, rule, now) {
                Ok(()) => report.sent += 1,
                // Changé pendant la synchronisation : la prochaine tranchera.
                // Un dossier que l'application ne fait que lire garde le sien.
                Err(Error::FileChanged | Error::FolderUnavailable | Error::FolderReceiveOnly) => {}
                Err(e) => {
                    let title = self.notes.get(&id).map_or("", |note| note.title.as_str());
                    report.notices.push(write_failed(title, &e));
                }
            }
        }
        report.relocations = self.pending_relocations(now);
        Ok(())
    }

    /// Dossier où la note doit se trouver, et la règle qui l'y envoie.
    /// `None` si rien ne demande de la déplacer.
    fn destination(&self, note: &Note, now: Millis) -> Option<(String, Option<AppliedRule>)> {
        // Un fichier que seul un autre ordinateur voit : à lui de le déplacer.
        let elsewhere = note
            .remote_placements
            .iter()
            .any(|at| note.departure(at).is_none());
        if !note.is_live()
            || !note.sync_enabled
            || note.local_only
            || note.conflict.is_some()
            || elsewhere
        {
            return None;
        }
        let links: Vec<&Link> = note.links.iter().filter(|link| !link.released).collect();
        // Un tag peut être en cours de saisie, et le titre d'une nouvelle note
        // donne le nom du fichier : on attend une pause.
        let paused = now - note.modified_at >= NEW_NOTE_PAUSE;
        if links.is_empty() && (note.title.is_empty() || !paused) {
            return None;
        }

        let current = note.ruled_by.as_ref();
        if let Some(rule) = current
            && note.link(&rule.folder).is_some()
            && still_applies(note, rule)
        {
            return Some((rule.folder.clone(), Some(rule.clone())));
        }
        let rule = self
            .settings
            .folders
            .iter()
            .filter(|folder| !note.detached_from.contains(&folder.id))
            .find_map(|folder| matching_rule(note, folder));
        if let Some(rule) = rule {
            let wait = rule.typed && !paused && note.link(&rule.folder).is_none();
            return (!wait).then(|| (rule.folder.clone(), Some(rule)));
        }
        if let Some(old) = current.filter(|rule| !still_applies(note, rule)) {
            // Tag retiré : la note revient sur le téléphone.
            return (paused || !old.typed).then(|| (PHONE_FOLDER.to_owned(), None));
        }
        if links.is_empty() {
            let phone = note.phone_pending && !note.detached_from.iter().any(|f| f == PHONE_FOLDER);
            return phone.then(|| (PHONE_FOLDER.to_owned(), None));
        }
        if links.len() == 1 {
            return None;
        }
        // Deux copies à réunir. Celle d'un dossier quitté ne compte pas.
        let homes = || {
            links
                .iter()
                .filter(|link| note.departure(&link.at).is_none())
        };
        homes()
            .find(|link| link.at.folder == PHONE_FOLDER)
            .or_else(|| homes().next())
            .map(|link| (link.at.folder.clone(), None))
    }

    /// La règle sortirait-elle la note du téléphone sans accord préalable ?
    fn needs_approval(&self, note: &Note, folder: &str) -> bool {
        folder != PHONE_FOLDER
            && note
                .link(PHONE_FOLDER)
                .is_some_and(|link| note.departure(&link.at).is_none())
            && self.folder(folder).is_ok_and(|f| !f.rules_approved)
    }

    fn awaiting_approval(&self, folder: &str, now: Millis) -> Vec<NoteId> {
        self.notes
            .values()
            .filter(|note| self.needs_approval(note, folder))
            .filter(|note| {
                self.destination(note, now)
                    .is_some_and(|(target, rule)| target == folder && rule.is_some())
            })
            .map(|note| note.id.clone())
            .collect()
    }

    /// Notes qu'une règle sortirait du téléphone, en attente d'accord.
    fn pending_relocations(&self, now: Millis) -> Vec<Relocation> {
        self.settings
            .folders
            .iter()
            .filter(|folder| !folder.is_phone() && !folder.rules_approved)
            .filter_map(|folder| {
                let ids = self.awaiting_approval(&folder.id, now);
                (!ids.is_empty()).then(|| Relocation {
                    folder: folder.id.clone(),
                    folder_name: folder.name.clone(),
                    titles: ids
                        .iter()
                        .filter_map(|id| self.notes.get(id))
                        .map(|note| note.title.clone())
                        .collect(),
                })
            })
            .collect()
    }

    /// Répond à [`SyncReport::relocations`]. Avec `accept`, les notes
    /// partiront à la synchronisation suivante. Sinon, elles restent sur le
    /// téléphone malgré leur tag. La question ne revient plus pour ce dossier.
    pub fn answer_relocations(&mut self, folder: &str, accept: bool, now: Millis) -> Result<()> {
        if !accept {
            for id in self.awaiting_approval(folder, now) {
                self.update_meta(&id, now, |note| note.detached_from.push(folder.to_owned()))?;
            }
        }
        for known in &mut self.settings.folders {
            known.rules_approved |= known.id == folder;
        }
        self.storage.save_settings(&self.settings)
    }

    /// Écrit la note dans `folder`, relit le fichier, puis supprime les autres.
    ///
    /// Un fichier que la note n'a pas repris arrête tout : rien n'est supprimé.
    pub(crate) fn move_file(
        &mut self,
        id: &str,
        folder: &str,
        rule: Option<AppliedRule>,
        now: Millis,
    ) -> Result<()> {
        if !self.folder(folder)?.direction.writes() {
            return Err(Error::FolderReceiveOnly);
        }
        let before = self.note(id)?.clone();
        if !before.is_live() {
            return Err(Error::NoteNotFound);
        }
        if before.conflict.is_some() {
            return Err(Error::ConflictPending);
        }
        let ours = text::fingerprint(&before.text);
        let old: Vec<Link> = before
            .links
            .iter()
            .filter(|link| !link.released && link.at.folder != folder)
            .cloned()
            .collect();
        let mut header = None;
        for link in &old {
            if !self.direction(id, &link.at.folder)?.writes() {
                return Err(Error::FolderReceiveOnly);
            }
            if let Some(body) = self.read_known(&before, link)? {
                header = header.or(body.header.map(|text| (text, link.written_tags.clone())));
            }
        }

        if before.link(folder).is_none() {
            self.add_link(id, folder)?;
            // L'en-tête d'Obsidian suit la note, sauf vers le téléphone, qui
            // l'afficherait dans le texte.
            if folder != PHONE_FOLDER
                && let Some((text, tags)) = &header
                && let Some(link) = self.notes.get_mut(id).and_then(|n| n.link_mut(folder))
            {
                link.frontmatter = Some(text.clone());
                link.written_tags.clone_from(tags);
            }
        }
        let note = self.note(id)?.clone();
        let target = note.link(folder).ok_or(Error::FolderNotFound)?;
        let written = match self.push_file(&note, target, None) {
            Ok(updated) => updated.unwrap_or_else(|| target.clone()),
            Err(e) => {
                self.notes.insert(id.to_owned(), before);
                return Err(e);
            }
        };
        if let Some(link) = self.notes.get_mut(id).and_then(|n| n.link_mut(folder)) {
            *link = written.clone();
        }
        // Les deux liens sont gardés jusqu'au bout : après une coupure, la
        // synchronisation suivante termine le déplacement.
        self.save(id)?;
        let copy = self.read_body(&note, &written)?;
        if copy.is_none_or(|body| text::fingerprint(&body.text) != ours) {
            return Err(Error::FileChanged);
        }

        for link in &old {
            // Relu juste avant de supprimer : il a pu changer depuis.
            let Some(body) = self.read_known(&note, link)? else {
                continue;
            };
            if let Some(header) = &body.header
                && written.frontmatter.as_ref() != Some(header)
            {
                let whole = format!("{header}{}", body.text);
                self.storage.push_history(id, &whole, now)?;
            }
            fsio::remove(&body.path)?;
        }
        self.update_meta(id, now, |note| {
            let left = old
                .into_iter()
                .map(|link| (link.at, link.base))
                .chain(note.remote_placements.drain(..).map(|at| (at, None)));
            for (at, base) in left {
                note.departures.retain(|known| known.at.folder != at.folder);
                note.departures.push(Departure {
                    at,
                    base,
                    since: now,
                });
            }
            note.departures.retain(|known| known.at.folder != folder);
            note.links
                .retain(|link| link.released || link.at.folder == folder);
            note.detached_from.retain(|other| other != folder);
            note.ruled_by = rule;
            note.phone_pending = false;
            note.local_only = false;
        })
    }

    /// Lit un fichier et vérifie que la note connaît son texte.
    fn read_known(&self, note: &Note, link: &Link) -> Result<Option<Body>> {
        let body = self.read_body(note, link)?;
        if let Some(body) = &body {
            let theirs = text::fingerprint(&body.text);
            if body.text != note.text && link.base.as_ref() != Some(&theirs) {
                return Err(Error::FileChanged);
            }
        }
        Ok(body)
    }

    /// Écrit dans les fichiers les changements faits dans l'application.
    fn send(&mut self, scans: &Scans, report: &mut SyncReport) {
        let ids: Vec<NoteId> = self
            .notes
            .values()
            .filter(|note| note.links.iter().any(|l| scans.contains_key(&l.at.folder)))
            .map(|note| note.id.clone())
            .collect();
        for id in ids {
            match self.push_note(&id, Some(scans)) {
                Ok(count) => report.sent += count,
                Err(Error::FileChanged | Error::FolderUnavailable) => {
                    // Changé pendant la synchronisation : la prochaine tranchera.
                }
                Err(e) => {
                    let title = self.notes.get(&id).map_or("", |note| note.title.as_str());
                    report.notices.push(write_failed(title, &e));
                }
            }
        }
    }

    /// Écrit une note dans ses fichiers. Renvoie le nombre d'écritures.
    pub(crate) fn push_note(&mut self, id: &str, scans: Option<&Scans>) -> Result<usize> {
        let mut note = self.note(id)?.clone();
        if !note.is_live() || !note.sync_enabled || note.conflict.is_some() {
            return Ok(0);
        }
        let mut written = 0;
        let mut failure = None;
        for index in 0..note.links.len() {
            let link = &note.links[index];
            if link.released || !self.direction(id, &link.at.folder)?.writes() {
                continue;
            }
            match self.push_file(&note, link, scans) {
                Ok(Some(updated)) => {
                    note.links[index] = updated;
                    written += 1;
                }
                Ok(None) => {}
                Err(e) => failure = Some(e),
            }
        }
        if written > 0 {
            self.storage.save_note(&note)?;
            self.notes.insert(id.to_owned(), note);
        }
        failure.map_or(Ok(written), Err)
    }

    fn push_file(&self, note: &Note, link: &Link, scans: Option<&Scans>) -> Result<Option<Link>> {
        let folder = self.folder(&link.at.folder)?;
        let hash = text::fingerprint(&note.text);
        let mut updated = link.clone();
        let own_header = text::split_frontmatter(&note.text).0.is_some();
        let write_tags = folder.write_tags && !folder.is_phone() && !own_header;

        // Relu juste avant d'écrire : le fichier a pu changer depuis.
        let current = match scans {
            Some(scans) => scans
                .get(&link.at.folder)
                .ok_or(Error::FolderUnavailable)?
                .get(&link.at.path)
                .map_or(Ok(None), |path| {
                    read_file(path, folder.is_phone(), &note.text)
                })?,
            None => self.read_body(note, link)?,
        };
        if let Some(body) = &current {
            updated.frontmatter.clone_from(&body.header);
        }
        // Sans changement de tags, l'en-tête reste tel que l'utilisateur l'a écrit.
        if write_tags && link.written_tags != note.tags {
            updated.frontmatter = text::merge_tags(
                updated.frontmatter.as_deref(),
                &link.written_tags,
                &note.tags,
            );
            updated.written_tags.clone_from(&note.tags);
        }
        let content = format!(
            "{}{}",
            updated.frontmatter.as_deref().unwrap_or_default(),
            note.text
        );
        updated.base = Some(hash.clone());

        match current {
            None if link.base.is_none() => {
                let path = self.resolve(&folder.path).join(&link.at.path);
                fsio::create_atomic(&path, &content)?;
            }
            // Effacé ou déplacé : `follow_moves` s'en occupe.
            None => return Ok(None),
            Some(body) => {
                let theirs = text::fingerprint(&body.text);
                if theirs == hash && body.header == updated.frontmatter {
                    return Ok(None);
                }
                if theirs != hash && link.base.as_ref() != Some(&theirs) {
                    return Err(Error::FileChanged);
                }
                fsio::write_atomic(&body.path, &content)?;
            }
        }
        Ok(Some(updated))
    }
}

/// Lit un fichier. L'en-tête YAML est mis à part dans les dossiers rattachés ;
/// le téléphone, lui, le montre dans la note : il y reste.
///
/// Si la note elle-même commence par un en-tête, il fait partie de son texte.
fn read_file(path: &Path, is_phone: bool, note_text: &str) -> Result<Option<Body>> {
    let Some(raw) = fsio::read_text(path)? else {
        return Ok(None);
    };
    let raw = text::normalize(&raw);
    let keep_header = is_phone || text::split_frontmatter(note_text).0.is_some();
    let (header, body) = if keep_header {
        (None, raw.as_str())
    } else {
        text::split_frontmatter(&raw)
    };
    Ok(Some(Body {
        path: path.to_path_buf(),
        text: body.to_owned(),
        header: header.map(ToOwned::to_owned),
    }))
}

/// Texte d'un fichier modifié après la mise à la corbeille de sa note.
fn changed_since_trash(note: &Note, scans: &Scans) -> Option<String> {
    note.links
        .iter()
        .filter(|link| !link.released)
        .find_map(|link| {
            let path = scans.get(&link.at.folder)?.get(&link.at.path)?;
            let body = read_file(path, link.at.folder == PHONE_FOLDER, &note.text).ok()??;
            (link.base.as_ref() != Some(&text::fingerprint(&body.text))).then_some(body.text)
        })
}

/// Le fichier contient-il encore le dernier texte commun ?
fn is_unchanged(path: &Path, link: &Link, note_text: &str) -> bool {
    matches!(
        read_file(path, link.at.folder == PHONE_FOLDER, note_text),
        Ok(Some(body)) if link.base.as_ref() == Some(&text::fingerprint(&body.text))
    )
}

/// Compare un fichier à la note. Renvoie `true` si la note a pris son texte.
fn receive_file(note: &mut Note, index: usize, body: Body, reads: bool, now: Millis) -> bool {
    let theirs = text::fingerprint(&body.text);
    let ours = text::fingerprint(&note.text);
    let at = note.links[index].at.clone();
    let from_here = note
        .conflict
        .as_ref()
        .and_then(|conflict| conflict.source.as_ref())
        // Le dossier suffit : le fichier a pu être renommé entre-temps.
        .is_some_and(|source| source.folder == at.folder);
    let link = &mut note.links[index];

    if theirs == ours {
        link.base = Some(theirs);
        link.frontmatter = body.header;
        if from_here {
            note.conflict = None;
        }
        return false;
    }
    if note.conflict.is_some() {
        if from_here {
            note.conflict = Some(Conflict {
                source: Some(at),
                other_text: body.text,
            });
        }
        return false;
    }
    let file_changed = link.base.as_ref() != Some(&theirs);
    let note_changed = link.base.as_ref() != Some(&ours);
    if file_changed && note_changed {
        note.conflict = Some(Conflict {
            source: Some(at),
            other_text: body.text,
        });
        return false;
    }
    if file_changed && reads {
        link.base = Some(theirs);
        link.frontmatter = body.header;
        let modified = fsio::modified_at(&body.path).unwrap_or(now);
        note.set_text(body.text, modified);
        note.received = true;
        return true;
    }
    false
}

/// Retire des fichiers sans note celui qui correspond au fichier disparu.
fn take_moved(
    orphans: &mut HashMap<String, Vec<(Placement, String)>>,
    link: &Link,
    note_text: &str,
) -> Option<Placement> {
    let base = link.base.as_ref()?;
    let name = |at: &Placement| at.path.rsplit('/').next().map(ToOwned::to_owned);
    let old_name = name(&link.at);

    if let Some(candidates) = orphans.get_mut(base) {
        let blank = candidates.first().is_some_and(|(_, t)| t.trim().is_empty());
        let best = candidates
            .iter()
            .enumerate()
            // Deux notes vides se ressemblent : le nom doit alors être le même.
            .filter(|(_, (at, _))| !blank || name(at) == old_name)
            .max_by_key(|(_, (at, _))| (name(at) == old_name, at.folder == link.at.folder))
            .map(|(index, _)| index);
        if let Some(index) = best {
            return Some(candidates.swap_remove(index).0);
        }
    }

    // Renommé et modifié dans la foulée, comme le fait le téléphone.
    let (hash, index) = orphans
        .iter()
        .flat_map(|(hash, list)| list.iter().enumerate().map(move |(i, c)| (hash, i, c)))
        .filter(|(_, _, (at, _))| at.folder == link.at.folder)
        .map(|(hash, i, (_, body))| (text::similarity(note_text, body), hash, i))
        .filter(|(score, _, _)| *score >= RENAME_SIMILARITY)
        .max()
        .map(|(_, hash, i)| (hash.clone(), i))?;
    Some(orphans.get_mut(&hash)?.swap_remove(index).0)
}

/// Fait suivre un lien vers le nouvel emplacement de son fichier.
fn relocate(note: &mut Note, index: usize, found: Placement) {
    let old = note.links[index].at.clone();
    let already_there = note
        .links
        .iter()
        .enumerate()
        .any(|(i, link)| i != index && link.at.folder == found.folder);
    if already_there {
        note.links.remove(index);
    } else {
        let new_title = names::title_from_path(&found.path);
        if names::file_stem(&new_title) != names::file_stem(&names::title_from_path(&old.path)) {
            note.title = new_title;
        }
        let link = &mut note.links[index];
        link.at = found;
        link.missing_since = None;
        if link.at.folder != old.folder {
            link.direction = None;
            link.frontmatter = None;
            link.written_tags.clear();
        }
    }
    note.remote_placements
        .retain(|at| !note.links.iter().any(|link| link.at.folder == at.folder));
    // Une unité de plus, sans l'heure : un titre choisi à la main sur un
    // autre ordinateur garde ainsi la priorité sur celui du fichier.
    note.meta_modified_at += 1;
}

/// Autant d'absences d'un coup trahissent un dossier mal synchronisé.
fn is_massive(absent: usize, linked: usize) -> bool {
    (absent >= 2 && absent >= linked) || (absent >= 3 && absent * 4 >= linked)
}

/// Règle du dossier que la note suit, s'il y en a une.
pub(crate) fn matching_rule(note: &Note, folder: &Folder) -> Option<AppliedRule> {
    if folder.is_phone() || !folder.direction.writes() {
        return None;
    }
    let tags = note.all_tags();
    let applied = |label: &String, notebook| AppliedRule {
        folder: folder.id.clone(),
        label: label.clone(),
        notebook,
        typed: !notebook && !note.tags.iter().any(|tag| text::follows(label, tag)),
    };
    let by_tag = folder
        .rule_tags
        .iter()
        .find(|rule| tags.iter().any(|tag| text::follows(rule, tag)))
        .map(|rule| applied(rule, false));
    by_tag.or_else(|| {
        let notebook = note.notebook.as_ref()?;
        folder
            .rule_notebooks
            .iter()
            .find(|rule| text::same_label(rule, notebook))
            .map(|rule| applied(rule, true))
    })
}

/// La note porte-t-elle encore le tag ou le carnet qui l'a rangée ?
fn still_applies(note: &Note, rule: &AppliedRule) -> bool {
    if rule.notebook {
        note.notebook
            .as_ref()
            .is_some_and(|notebook| text::same_label(&rule.label, notebook))
    } else {
        note.all_tags()
            .iter()
            .any(|tag| text::follows(&rule.label, tag))
    }
}

fn write_failed(title: &str, error: &Error) -> Notice {
    Notice::WriteFailed {
        title: title.to_owned(),
        message: error.to_string(),
    }
}
