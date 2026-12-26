//! Outils communs : un ordinateur fictif, ses dossiers et son horloge.
#![allow(dead_code, missing_docs, clippy::unwrap_used)] // Chaque fichier de tests n'en utilise qu'une partie.

use std::fs;
use std::path::{Path, PathBuf};

use quillnotepad_core::{Direction, FolderInput, Library, Millis, NoteId, SyncReport};
use tempfile::TempDir;

/// Au-delà du délai d'effacement et de la pause d'écriture.
pub const LATER: Millis = 10 * 60 * 1000;

pub struct Computer {
    pub library: Library,
    pub now: Millis,
    pub phone: PathBuf,
    pub vault: PathBuf,
    root: TempDir,
}

impl Computer {
    pub fn new() -> Self {
        let root = TempDir::new().unwrap();
        let phone = root.path().join("Quillpad");
        fs::create_dir(&phone).unwrap();
        Self::with_phone(root, phone)
    }

    /// Un second ordinateur, relié au même dossier du téléphone.
    pub fn sharing(other: &Self) -> Self {
        Self::with_phone(TempDir::new().unwrap(), other.phone.clone())
    }

    fn with_phone(root: TempDir, phone: PathBuf) -> Self {
        let vault = root.path().join("Coffre");
        fs::create_dir(&vault).unwrap();
        let mut library = Library::open(root.path().join("donnees")).unwrap();
        library
            .set_phone_folder(phone.clone(), Direction::Both)
            .unwrap();
        Self {
            library,
            now: 1_800_000_000_000,
            phone,
            vault,
            root,
        }
    }

    pub fn reopen(&mut self) {
        self.library = Library::open(self.root.path().join("donnees")).unwrap();
    }

    pub fn data_dir(&self) -> PathBuf {
        self.root.path().join("donnees")
    }

    /// Ajoute le dossier « Romans » du coffre et renvoie son identifiant.
    pub fn add_vault(&mut self, input: FolderInput) -> String {
        self.library
            .set_folder(FolderInput {
                name: "Romans".to_owned(),
                path: self.vault.clone(),
                ..input
            })
            .unwrap()
    }

    pub fn sync(&mut self) -> SyncReport {
        self.now += 1000;
        self.library.sync(self.now).unwrap()
    }

    /// Synchronise, laisse passer le délai, puis synchronise encore.
    pub fn sync_later(&mut self) -> SyncReport {
        self.sync();
        self.now += LATER;
        self.sync()
    }

    /// Crée une note, l'envoie au téléphone et renvoie son identifiant.
    pub fn note_on_phone(&mut self, title: &str, text: &str) -> NoteId {
        let id = self.library.create_note(title, text, self.now).unwrap();
        self.sync_later();
        assert_eq!(read(&self.phone, &format!("{title}.md")), text);
        id
    }

    pub fn edit(&mut self, id: &str, text: &str) {
        let revision = self.library.note(id).unwrap().revision;
        self.library
            .save_text(id, text, revision, self.now)
            .unwrap();
    }

    pub fn text(&self, id: &str) -> String {
        self.library.note(id).unwrap().text.clone()
    }

    pub fn only_note(&self) -> NoteId {
        let notes = self.library.list(&quillnotepad_core::Filter::All, "");
        assert_eq!(notes.len(), 1, "{notes:?}");
        notes[0].id.clone()
    }
}

pub fn read(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name} : {e}"))
}

pub fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Fichiers visibles d'un dossier, triés.
pub fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}
