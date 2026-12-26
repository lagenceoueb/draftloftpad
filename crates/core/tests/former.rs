//! Passage de draftLoftPad, premier nom de l'application, à QuillNotePad.

mod common;

use std::fs;
use std::path::Path;

use common::{Computer, files, read, write};
use quillnotepad_core::{AppDirs, Error, adopt_former_dirs};
use tempfile::TempDir;

fn adopt(root: &Path) -> Result<(), Error> {
    adopt_into(root, "local/nouveau")
}

fn adopt_into(root: &Path, web: &str) -> Result<(), Error> {
    adopt_former_dirs(
        AppDirs {
            data: &root.join("roaming/ancien"),
            web: &root.join("local/ancien"),
        },
        AppDirs {
            data: &root.join("roaming/nouveau"),
            web: &root.join(web),
        },
    )
}

#[test]
fn notes_and_settings_follow_the_new_name() {
    let root = TempDir::new().unwrap();
    write(root.path(), "roaming/ancien/settings.json", "réglages");
    write(root.path(), "roaming/ancien/notes/a.json", "note");
    write(root.path(), "local/ancien/theme", "sombre");

    adopt(root.path()).unwrap();
    assert_eq!(
        read(root.path(), "roaming/nouveau/settings.json"),
        "réglages"
    );
    assert_eq!(read(root.path(), "roaming/nouveau/notes/a.json"), "note");
    assert_eq!(read(root.path(), "local/nouveau/theme"), "sombre");
    assert!(!root.path().join("roaming/ancien").exists());

    // Aux lancements suivants, et sans ancienne version, il ne se passe rien.
    adopt(root.path()).unwrap();
    adopt(TempDir::new().unwrap().path()).unwrap();
}

#[test]
fn existing_notes_are_never_replaced_by_former_ones() {
    let root = TempDir::new().unwrap();
    write(root.path(), "roaming/ancien/settings.json", "ancien");
    write(root.path(), "roaming/nouveau/settings.json", "nouveau");
    adopt(root.path()).unwrap();
    assert_eq!(
        read(root.path(), "roaming/nouveau/settings.json"),
        "nouveau"
    );
    assert_eq!(read(root.path(), "roaming/ancien/settings.json"), "ancien");
}

#[test]
fn a_blocked_folder_leaves_the_notes_where_they_are() {
    let root = TempDir::new().unwrap();
    write(root.path(), "roaming/ancien/settings.json", "réglages");
    write(root.path(), "local/ancien/theme", "sombre");
    // Le dossier parent manque : le système refuse le renommage.
    assert!(matches!(
        adopt_into(root.path(), "absent/nouveau"),
        Err(Error::FormerData { .. })
    ));
    assert_eq!(
        read(root.path(), "roaming/ancien/settings.json"),
        "réglages"
    );
    assert!(!root.path().join("roaming/nouveau").exists());

    // L'essai suivant reprend tout, malgré le dossier laissé par la fenêtre.
    write(root.path(), "local/nouveau/cache", "");
    adopt(root.path()).unwrap();
    assert_eq!(read(root.path(), "local/nouveau/theme"), "sombre");
    assert_eq!(
        read(root.path(), "roaming/nouveau/settings.json"),
        "réglages"
    );
}

#[test]
fn shared_cards_follow_the_new_name() {
    let mut desk = Computer::new();
    let id = desk.note_on_phone("Phare", "un");
    desk.library
        .set_tags(&id, vec!["mer".into()], desk.now)
        .unwrap();
    desk.sync();
    fs::rename(
        desk.phone.join(".quillnotepad"),
        desk.phone.join(".draftloftpad"),
    )
    .unwrap();

    let mut laptop = Computer::sharing(&desk);
    laptop.sync();
    assert_eq!(laptop.library.note(&id).unwrap().tags, ["mer"]);
    assert!(!desk.phone.join(".draftloftpad").exists());
    assert_eq!(files(&desk.phone), ["Phare.md"]);
    desk.sync_later();
    assert_eq!(desk.only_note(), id);
}
