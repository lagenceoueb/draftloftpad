//! Import d'une sauvegarde Quillpad : une archive zip contenant `backup.json`.
//!
//! Les fichiers du téléphone ne portent ni tags ni carnets. La sauvegarde les
//! apporte, et les notes déjà présentes sont complétées sans changer de texte.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::error::{Error, Result};
use crate::library::Library;
use crate::model::{Millis, Note, NoteColor};
use crate::names;
use crate::text;

/// Taille maximale de `backup.json`, contre les archives piégées.
const MAX_JSON_BYTES: u64 = 100 * 1024 * 1024;

/// Bilan d'un import.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// Notes ajoutées. Elles restent sur l'ordinateur jusqu'à leur envoi.
    pub created: usize,
    /// Notes déjà présentes, complétées avec leurs tags et leur carnet.
    pub completed: usize,
    /// Notes de la corbeille du téléphone, laissées de côté.
    pub skipped_deleted: usize,
    /// Pièces jointes non importées.
    pub skipped_attachments: usize,
    /// Rappels non importés.
    pub skipped_reminders: usize,
}

// Quillpad n'écrit pas les valeurs par défaut : chaque champ peut manquer.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Backup {
    notes: Vec<BackupNote>,
    notebooks: Vec<Named>,
    tags: Vec<Named>,
    joins: Vec<Join>,
    reminders: Vec<serde::de::IgnoredAny>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[allow(clippy::struct_excessive_bools)] // Format imposé par Quillpad.
struct BackupNote {
    id: i64,
    title: String,
    content: String,
    is_list: bool,
    task_list: Vec<Task>,
    is_archived: bool,
    is_deleted: bool,
    is_pinned: bool,
    is_hidden: bool,
    creation_date: Option<i64>,
    modified_date: Option<i64>,
    attachments: Vec<serde::de::IgnoredAny>,
    notebook_id: Option<i64>,
    color: NoteColor,
    tags: Vec<Named>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Task {
    content: String,
    is_done: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Named {
    id: i64,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Join {
    tag_id: i64,
    note_id: i64,
}

impl BackupNote {
    /// Texte tel que Quillpad l'écrit dans ses fichiers.
    fn body(&self) -> String {
        if !self.is_list {
            return text::normalize(&self.content);
        }
        let mut body = String::new();
        for (index, task) in self.task_list.iter().enumerate() {
            let line_break = if index == 0 { "" } else { "\n" };
            let mark = if task.is_done { 'x' } else { ' ' };
            let _ = write!(body, "{line_break}- [{mark}] {}", task.content.trim());
        }
        body
    }
}

impl Library {
    /// Importe une sauvegarde. Aucun fichier du téléphone n'est modifié, et
    /// importer deux fois la même sauvegarde ne crée pas de doublon.
    pub fn import_backup(&mut self, archive: &Path, now: Millis) -> Result<ImportReport> {
        let backup = read_backup(archive)?;
        let notebooks: HashMap<i64, &str> = by_id(&backup.notebooks);
        let tag_names: HashMap<i64, &str> = by_id(&backup.tags);
        let mut report = ImportReport {
            skipped_reminders: backup.reminders.len(),
            ..ImportReport::default()
        };

        for item in &backup.notes {
            report.skipped_attachments += item.attachments.len();
            if item.is_deleted {
                report.skipped_deleted += 1;
                continue;
            }
            let mut tags: Vec<String> = item.tags.iter().map(|tag| tag.name.clone()).collect();
            tags.extend(
                backup
                    .joins
                    .iter()
                    .filter(|join| join.note_id == item.id)
                    .filter_map(|join| tag_names.get(&join.tag_id))
                    .map(|name| (*name).to_owned()),
            );
            let notebook = item.notebook_id.and_then(|id| notebooks.get(&id).copied());
            let body = item.body();

            let id = if let Some(id) = self.find_imported(&item.title, &body) {
                report.completed += 1;
                id
            } else {
                report.created += 1;
                let id = self.create_note(&item.title, &body, now)?;
                self.date_imported(&id, item, now)?;
                id
            };
            // Ce qui a déjà été réglé sur l'ordinateur est gardé.
            let known = self.note(&id)?;
            let mut all_tags = known.tags.clone();
            all_tags.extend(tags);
            let notebook = known.notebook.clone().or(notebook.map(ToOwned::to_owned));
            let color = match known.color {
                NoteColor::Default => item.color,
                chosen => chosen,
            };
            let pinned = known.pinned || item.is_pinned;
            let archived = known.archived || item.is_archived || item.is_hidden;
            self.set_tags(&id, all_tags, now)?;
            self.set_notebook(&id, notebook.as_deref(), now)?;
            self.set_color(&id, color, now)?;
            self.set_pinned(&id, pinned, now)?;
            self.set_archived(&id, archived, now)?;
        }
        Ok(report)
    }

    /// Note de même texte et de même titre, sinon la seule note de ce titre
    /// qui a un fichier sur le téléphone.
    fn find_imported(&self, title: &str, body: &str) -> Option<String> {
        let stem = names::file_stem(title);
        let same_title: Vec<&Note> = self
            .notes
            .values()
            .filter(|note| note.is_live() && names::file_stem(&note.title) == stem)
            .collect();
        same_title
            .iter()
            .find(|note| note.text == body)
            .or(match same_title.as_slice() {
                [only] if !title.trim().is_empty() && !only.links.is_empty() => Some(only),
                _ => None,
            })
            .map(|note| note.id.clone())
    }

    fn date_imported(&mut self, id: &str, item: &BackupNote, now: Millis) -> Result<()> {
        if let Some(note) = self.notes.get_mut(id) {
            let modified = item.modified_date.map_or(now, |s| s.saturating_mul(1000));
            note.modified_at = modified;
            note.created_at = item
                .creation_date
                .map_or(modified, |s| s.saturating_mul(1000));
            // La note existe sans doute déjà sur le téléphone.
            note.phone_pending = false;
        }
        self.save(id)
    }
}

fn by_id(items: &[Named]) -> HashMap<i64, &str> {
    items
        .iter()
        .map(|item| (item.id, item.name.as_str()))
        .collect()
}

fn read_backup(archive: &Path) -> Result<Backup> {
    let invalid = |message: String| Error::InvalidBackup { message };
    let file = File::open(archive).map_err(|e| Error::io(archive, &e))?;
    let mut zip = ZipArchive::new(file).map_err(|e| invalid(e.to_string()))?;
    let entry = zip
        .by_name("backup.json")
        .map_err(|e| invalid(e.to_string()))?;
    let mut json = Vec::new();
    entry
        .take(MAX_JSON_BYTES + 1)
        .read_to_end(&mut json)
        .map_err(|e| invalid(e.to_string()))?;
    if json.len() as u64 > MAX_JSON_BYTES {
        return Err(invalid("backup.json dépasse 100 Mo".to_owned()));
    }
    serde_json::from_slice(&json).map_err(|e| invalid(e.to_string()))
}
