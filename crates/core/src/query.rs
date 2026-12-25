//! Listes, compteurs et recherche.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::library::Library;
use crate::model::{Millis, Note, NoteId};
use crate::text;

/// Longueur de l'extrait affiché dans la liste.
const EXCERPT_CHARS: usize = 120;

/// Partie de la bibliothèque à lister.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Filter {
    /// Notes ni archivées ni à la corbeille.
    #[default]
    All,
    /// Notes d'un carnet.
    Notebook(String),
    /// Notes portant un tag.
    Tag(String),
    /// Notes liées à un dossier.
    Folder(String),
    /// Notes en conflit.
    Conflicts,
    /// Notes absentes des dossiers suivis, ou plus à jour qu'eux.
    NotSynced,
    /// Notes archivées.
    Archived,
    /// Corbeille.
    Trash,
}

/// Où en est une note vis-à-vis des dossiers suivis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncState {
    /// Ses fichiers contiennent son texte, aucun dossier n'est suivi, ou
    /// elle est à la corbeille.
    Synced,
    /// Le texte n'est pas encore écrit dans tous ses fichiers.
    Waiting,
    /// Elle attend un titre, qui donnera le nom du fichier.
    Untitled,
    /// Sa synchronisation est suspendue.
    Suspended,
    /// Gardée dans l'application par choix.
    Local,
    /// Aucun fichier, et aucun envoi prévu.
    Unshared,
}

/// Ligne de la liste des notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // Indicateurs indépendants, affichés tels quels.
pub struct NoteSummary {
    /// Identifiant.
    pub id: NoteId,
    /// Titre.
    pub title: String,
    /// Début du texte.
    pub excerpt: String,
    /// Tags.
    pub tags: Vec<String>,
    /// Carnet.
    pub notebook: Option<String>,
    /// Épinglée.
    pub pinned: bool,
    /// Dernier changement.
    pub modified_at: Millis,
    /// Tâches faites et total, pour une liste de tâches.
    pub tasks: Option<(usize, usize)>,
    /// En conflit.
    pub conflict: bool,
    /// Présente dans le dossier du téléphone.
    pub on_phone: bool,
    /// État vis-à-vis des dossiers.
    pub sync: SyncState,
}

/// Nom et nombre de notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NavCount {
    /// Nom du carnet ou du tag, ou identifiant du dossier.
    pub name: String,
    /// Nombre de notes.
    pub count: usize,
}

/// Compteurs du menu.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Navigation {
    /// Notes ni archivées ni à la corbeille.
    pub all: usize,
    /// Notes en conflit.
    pub conflicts: usize,
    /// Notes absentes des dossiers suivis, ou plus à jour qu'eux.
    pub not_synced: usize,
    /// Notes archivées.
    pub archived: usize,
    /// Notes à la corbeille.
    pub trash: usize,
    /// Carnets.
    pub notebooks: Vec<NavCount>,
    /// Tags.
    pub tags: Vec<NavCount>,
    /// Dossiers.
    pub folders: Vec<NavCount>,
}

impl Library {
    /// Liste les notes d'un filtre qui contiennent tous les mots cherchés,
    /// sans tenir compte des accents ni des majuscules. Les notes épinglées
    /// viennent d'abord, puis les plus récentes.
    #[must_use]
    pub fn list(&self, filter: &Filter, search: &str) -> Vec<NoteSummary> {
        let folded = text::fold(search);
        let words: Vec<&str> = folded.split_whitespace().collect();
        let mut notes: Vec<&Note> = self
            .notes
            .values()
            .filter(|note| !note.purged && self.matches_filter(note, filter))
            .filter(|note| words.is_empty() || contains_all(note, &words))
            .collect();
        notes.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then(b.modified_at.cmp(&a.modified_at))
                .then(a.id.cmp(&b.id))
        });
        notes.into_iter().map(|note| self.summarize(note)).collect()
    }

    /// Compteurs du menu.
    #[must_use]
    pub fn navigation(&self) -> Navigation {
        let mut nav = Navigation::default();
        let mut notebooks = BTreeMap::new();
        let mut tags: BTreeMap<String, NavCount> = BTreeMap::new();
        for note in self.notes.values().filter(|note| !note.purged) {
            if !note.is_live() {
                nav.trash += 1;
                continue;
            }
            nav.conflicts += usize::from(note.conflict.is_some());
            nav.not_synced += usize::from(self.sync_state(note) != SyncState::Synced);
            if note.archived {
                nav.archived += 1;
                continue;
            }
            nav.all += 1;
            if let Some(notebook) = &note.notebook {
                *notebooks.entry(notebook.clone()).or_insert(0) += 1;
            }
            for tag in note.all_tags() {
                tags.entry(text::fold(&tag))
                    .or_insert(NavCount {
                        name: tag,
                        count: 0,
                    })
                    .count += 1;
            }
        }
        nav.notebooks = sorted(notebooks);
        nav.tags = tags.into_values().collect();
        nav.folders = self
            .settings
            .folders
            .iter()
            .map(|folder| NavCount {
                name: folder.id.clone(),
                count: self
                    .notes
                    .values()
                    .filter(|note| self.matches_filter(note, &Filter::Folder(folder.id.clone())))
                    .count(),
            })
            .collect();
        nav
    }

    /// Compare la note à ses fichiers, d'après la dernière synchronisation.
    fn sync_state(&self, note: &Note) -> SyncState {
        if self.settings.folders.is_empty() || !note.is_live() {
            return SyncState::Synced;
        }
        if note.local_only {
            return SyncState::Local;
        }
        if !note.sync_enabled {
            return SyncState::Suspended;
        }
        let mut links = note.links.iter().filter(|link| !link.released).peekable();
        if links.peek().is_none() {
            return match (note.phone_pending, note.title.is_empty()) {
                (true, true) => SyncState::Untitled,
                (true, false) => SyncState::Waiting,
                (false, _) => SyncState::Unshared,
            };
        }
        let hash = text::fingerprint(&note.text);
        if links.all(|link| link.base.as_ref() == Some(&hash)) {
            SyncState::Synced
        } else {
            SyncState::Waiting
        }
    }

    fn matches_filter(&self, note: &Note, filter: &Filter) -> bool {
        if !note.is_live() {
            return *filter == Filter::Trash;
        }
        let active = !note.archived;
        match filter {
            Filter::All => active,
            Filter::Notebook(name) => active && note.notebook.as_ref() == Some(name),
            Filter::Tag(name) => {
                active
                    && note
                        .all_tags()
                        .iter()
                        .any(|tag| text::same_label(tag, name))
            }
            Filter::Folder(id) => active && note.link(id).is_some(),
            Filter::Conflicts => note.conflict.is_some(),
            Filter::NotSynced => self.sync_state(note) != SyncState::Synced,
            Filter::Archived => note.archived,
            Filter::Trash => false,
        }
    }

    fn summarize(&self, note: &Note) -> NoteSummary {
        let excerpt = note
            .text
            .split_whitespace()
            .take(EXCERPT_CHARS)
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(EXCERPT_CHARS)
            .collect();
        NoteSummary {
            id: note.id.clone(),
            title: note.title.clone(),
            excerpt,
            tags: note.tags.clone(),
            notebook: note.notebook.clone(),
            pinned: note.pinned,
            modified_at: note.modified_at,
            tasks: text::task_progress(&note.text),
            conflict: note.conflict.is_some(),
            on_phone: note.link(crate::model::PHONE_FOLDER).is_some(),
            sync: self.sync_state(note),
        }
    }
}

fn sorted(counts: BTreeMap<String, usize>) -> Vec<NavCount> {
    let mut list: Vec<NavCount> = counts
        .into_iter()
        .map(|(name, count)| NavCount { name, count })
        .collect();
    list.sort_by_cached_key(|item| text::fold(&item.name));
    list
}

fn contains_all(note: &Note, words: &[&str]) -> bool {
    let haystack = text::fold(&format!(
        "{}\n{}\n{}\n{}",
        note.title,
        note.text,
        note.tags.join("\n"),
        note.notebook.as_deref().unwrap_or_default()
    ));
    words.iter().all(|word| haystack.contains(word))
}
