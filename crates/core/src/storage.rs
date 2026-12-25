//! Dossier de données local : réglages, notes et anciennes versions.
//!
//! Une note = un fichier JSON. Un fichier abîmé ne bloque pas les autres.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::fsio;
use crate::model::{Millis, Note, NoteId, Settings};

/// Nombre d'anciennes versions gardées par note.
const HISTORY_LIMIT: usize = 20;

#[derive(Debug)]
pub(crate) struct Storage {
    root: PathBuf,
}

/// Notes lues au démarrage, et fichiers mis de côté car illisibles.
pub(crate) struct Loaded {
    pub notes: BTreeMap<NoteId, Note>,
    pub damaged: Vec<PathBuf>,
}

impl Storage {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    fn notes_dir(&self) -> PathBuf {
        self.root.join("notes")
    }

    fn note_path(&self, id: &str) -> PathBuf {
        self.notes_dir().join(format!("{id}.json"))
    }

    fn history_dir(&self, id: &str) -> PathBuf {
        self.root.join("history").join(id)
    }

    pub(crate) fn load_settings(&self) -> Result<Settings> {
        match fsio::read_text(&self.settings_path())? {
            None => Ok(Settings::default()),
            Some(json) => serde_json::from_str(&json).map_err(|e| Error::InvalidSettings {
                message: e.to_string(),
            }),
        }
    }

    pub(crate) fn save_settings(&self, settings: &Settings) -> Result<()> {
        let path = self.settings_path();
        fsio::write_atomic(&path, &to_json(&path, settings)?)
    }

    pub(crate) fn load_notes(&self) -> Result<Loaded> {
        let dir = self.notes_dir();
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, &e))?;
        let mut loaded = Loaded {
            notes: BTreeMap::new(),
            damaged: Vec::new(),
        };
        for entry in fs::read_dir(&dir).map_err(|e| Error::io(&dir, &e))? {
            let path = entry.map_err(|e| Error::io(&dir, &e))?.path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let parsed = fsio::read_text(&path)
                .ok()
                .flatten()
                .and_then(|json| serde_json::from_str::<Note>(&json).ok());
            if let Some(note) = parsed {
                loaded.notes.insert(note.id.clone(), note);
            } else {
                // Mis de côté : une nouvelle note ne doit pas l'écraser.
                let aside = path.with_extension("json.damaged");
                fs::rename(&path, &aside).map_err(|e| Error::io(&path, &e))?;
                loaded.damaged.push(aside);
            }
        }
        Ok(loaded)
    }

    pub(crate) fn save_note(&self, note: &Note) -> Result<()> {
        let path = self.note_path(&note.id);
        fsio::write_atomic(&path, &to_json(&path, note)?)
    }

    /// Efface la note et ses anciennes versions.
    pub(crate) fn delete_note(&self, id: &str) -> Result<()> {
        let history = self.history_dir(id);
        if history.is_dir() {
            fs::remove_dir_all(&history).map_err(|e| Error::io(&history, &e))?;
        }
        fsio::remove(&self.note_path(id))
    }

    /// Garde un texte sur le point d'être remplacé.
    pub(crate) fn push_history(&self, id: &str, text: &str, now: Millis) -> Result<()> {
        if text.trim().is_empty() {
            return Ok(());
        }
        let versions = self.history(id)?;
        if let Some(&last) = versions.first()
            && self.read_history(id, last)?.as_deref() == Some(text)
        {
            return Ok(());
        }
        let stamp = versions.first().map_or(now, |&last| now.max(last + 1));
        let dir = self.history_dir(id);
        fsio::write_atomic(&dir.join(format!("{stamp}.md")), text)?;
        for old in versions.iter().skip(HISTORY_LIMIT - 1) {
            fsio::remove(&dir.join(format!("{old}.md")))?;
        }
        Ok(())
    }

    /// Dates des anciennes versions, de la plus récente à la plus vieille.
    pub(crate) fn history(&self, id: &str) -> Result<Vec<Millis>> {
        let dir = self.history_dir(id);
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut stamps: Vec<Millis> = fs::read_dir(&dir)
            .map_err(|e| Error::io(&dir, &e))?
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                path.file_stem()?.to_str()?.parse().ok()
            })
            .collect();
        stamps.sort_unstable_by(|a, b| b.cmp(a));
        Ok(stamps)
    }

    pub(crate) fn read_history(&self, id: &str, stamp: Millis) -> Result<Option<String>> {
        fsio::read_text(&self.history_dir(id).join(format!("{stamp}.md")))
    }
}

fn to_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<String> {
    serde_json::to_string_pretty(value).map_err(|e| Error::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })
}
