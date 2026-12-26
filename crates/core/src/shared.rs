//! Tags, carnets, couleurs et emplacements partagés entre les ordinateurs.
//!
//! Chaque note a une fiche JSON dans `.quillnotepad/notes`, un dossier caché
//! placé dans celui du téléphone. Quillpad et Obsidian l'ignorent, et l'outil
//! qui synchronise le dossier le copie avec le reste. Le texte n'y est pas :
//! il voyage par les fichiers Markdown.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::former::{self, FORMER_SHARED_DIR};
use crate::fsio;
use crate::model::{AppliedRule, Departure, Millis, Note, NoteColor, NoteId, Placement};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SharedNote {
    pub id: NoteId,
    pub title: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub notebook: Option<String>,
    #[serde(default)]
    pub color: NoteColor,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    pub created_at: Millis,
    #[serde(default)]
    pub meta_modified_at: Millis,
    pub sync_enabled: bool,
    #[serde(default)]
    pub placements: Vec<Placement>,
    #[serde(default)]
    pub detached_from: Vec<String>,
    #[serde(default)]
    pub ruled_by: Option<AppliedRule>,
    #[serde(default)]
    pub departures: Vec<Departure>,
}

impl SharedNote {
    /// Fiche d'une note, ou `None` si elle n'a aucun fichier à partager.
    pub(crate) fn from_note(note: &Note) -> Option<Self> {
        if note.local_only {
            return None;
        }
        let mut placements: Vec<Placement> = note
            .links
            .iter()
            .filter(|link| !link.released)
            .map(|link| link.at.clone())
            .chain(note.remote_placements.iter().cloned())
            .collect();
        placements.sort();
        placements.dedup();
        (!placements.is_empty()).then(|| Self {
            id: note.id.clone(),
            title: note.title.clone(),
            tags: note.tags.clone(),
            notebook: note.notebook.clone(),
            color: note.color,
            pinned: note.pinned,
            archived: note.archived,
            created_at: note.created_at,
            meta_modified_at: note.meta_modified_at,
            sync_enabled: note.sync_enabled,
            placements,
            detached_from: note.detached_from.clone(),
            ruled_by: note.ruled_by.clone(),
            departures: note.departures.clone(),
        })
    }

    /// Cette fiche doit-elle remplacer l'autre ? À date égale, les deux
    /// ordinateurs comparent le contenu et font donc le même choix.
    pub(crate) fn supersedes(&self, other: &Self) -> bool {
        self != other
            && (self.meta_modified_at, format!("{self:?}"))
                > (other.meta_modified_at, format!("{other:?}"))
    }

    /// Copie les attributs dans la note locale.
    pub(crate) fn apply_to(&self, note: &mut Note) {
        note.title.clone_from(&self.title);
        note.tags.clone_from(&self.tags);
        note.notebook.clone_from(&self.notebook);
        note.color = self.color;
        note.pinned = self.pinned;
        note.archived = self.archived;
        note.created_at = self.created_at;
        note.meta_modified_at = self.meta_modified_at;
        note.sync_enabled = self.sync_enabled;
        note.detached_from.clone_from(&self.detached_from);
        note.ruled_by.clone_from(&self.ruled_by);
        note.departures.clone_from(&self.departures);
        for link in &mut note.links {
            // Un emplacement disparu de la fiche a été déplacé ailleurs :
            // son absence ici ne sera pas prise pour un effacement.
            link.released = !self.placements.contains(&link.at);
        }
        note.remote_placements = self
            .placements
            .iter()
            .filter(|at| !note.links.iter().any(|link| &link.at == *at))
            .cloned()
            .collect();
    }
}

/// Dossier des fiches partagées.
pub(crate) struct SharedStore {
    dir: PathBuf,
}

impl SharedStore {
    pub(crate) fn open(phone_root: &Path) -> Result<Self> {
        let root = phone_root.join(".quillnotepad");
        former::adopt_former_dir(&phone_root.join(FORMER_SHARED_DIR), &root)?;
        Ok(Self {
            dir: root.join("notes"),
        })
    }

    /// Lit les fiches. Celles qui sont illisibles, par exemple à moitié
    /// téléchargées, sont ignorées jusqu'à la synchronisation suivante.
    pub(crate) fn load(&self) -> Result<BTreeMap<NoteId, SharedNote>> {
        let mut notes = BTreeMap::new();
        if !self.dir.is_dir() {
            return Ok(notes);
        }
        for entry in fs::read_dir(&self.dir).map_err(|e| Error::io(&self.dir, &e))? {
            let path = entry.map_err(|e| Error::io(&self.dir, &e))?.path();
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            let Ok(Some(json)) = fsio::read_text(&path) else {
                continue;
            };
            let Ok(shared) = serde_json::from_str::<SharedNote>(&json) else {
                continue;
            };
            let safe = shared
                .placements
                .iter()
                .chain(shared.departures.iter().map(|departure| &departure.at))
                .all(|at| fsio::is_safe_relative(&at.path));
            // Le nom doit correspondre : les copies de conflit sont écartées,
            // et un identifiant ne peut pas désigner un autre fichier.
            if shared.id == stem && is_valid_id(stem) && safe {
                notes.insert(shared.id.clone(), shared);
            }
        }
        Ok(notes)
    }

    pub(crate) fn save(&self, shared: &SharedNote) -> Result<()> {
        let path = self.path(&shared.id);
        let json = serde_json::to_string_pretty(shared).map_err(|e| Error::Io {
            path: path.clone(),
            message: e.to_string(),
        })?;
        fsio::write_atomic(&path, &json)
    }

    pub(crate) fn remove(&self, id: &str) -> Result<()> {
        fsio::remove(&self.path(id))
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }
}

fn is_valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
