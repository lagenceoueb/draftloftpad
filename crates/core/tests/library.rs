//! Import Quillpad, recherche et compteurs.

#![allow(clippy::unwrap_used)] // Un test qui échoue doit paniquer.

mod common;

use std::fs::File;
use std::io::Write as _;
use std::path::PathBuf;

use common::{Computer, files, write};
use draftloftpad_core::{Error, Filter, NoteColor};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const BACKUP: &str = r#"{
  "version": 3,
  "notes": [
    {"id": 1, "title": "Étincelle", "content": "Une idée", "notebookId": 7,
     "isPinned": true, "color": "Teal", "creationDate": 1700000000, "modifiedDate": 1700000100,
     "tags": [{"name": "roman", "id": 4}], "champInconnu": 1},
    {"id": 2, "title": "Courses", "isList": true, "taskList": [
      {"id": 0, "content": "Papier", "isDone": true},
      {"id": 1, "content": "Encre", "isDone": false}]},
    {"id": 3, "title": "Jetée", "content": "x", "isDeleted": true},
    {"id": 5, "title": "Photo", "content": "y", "color": "Inconnue",
     "attachments": [{"path": "a.jpg"}], "isArchived": true}
  ],
  "notebooks": [{"name": "Nouvelles", "id": 7}],
  "tags": [{"name": "roman", "id": 4}, {"name": "maison", "id": 5}],
  "joins": [{"tagId": 4, "noteId": 1}, {"tagId": 5, "noteId": 2}],
  "reminders": [{"name": "r", "noteId": 1, "date": 1, "id": 1}]
}"#;

fn archive(pc: &Computer, name: &str, content: &str) -> PathBuf {
    let path = pc.vault.join("sauvegarde.zip");
    let mut zip = ZipWriter::new(File::create(&path).unwrap());
    zip.start_file(name, SimpleFileOptions::default()).unwrap();
    zip.write_all(content.as_bytes()).unwrap();
    zip.finish().unwrap();
    path
}

#[test]
fn a_backup_brings_notebooks_tags_and_tasks() {
    let mut pc = Computer::new();
    let zip = archive(&pc, "backup.json", BACKUP);
    let report = pc.library.import_backup(&zip, pc.now).unwrap();
    assert_eq!((report.created, report.completed), (3, 0));
    assert_eq!(report.skipped_deleted, 1);
    assert_eq!(report.skipped_attachments, 1);
    assert_eq!(report.skipped_reminders, 1);

    let notes = pc.library.list(&Filter::Notebook("Nouvelles".into()), "");
    assert_eq!(notes[0].title, "Étincelle");
    assert_eq!(notes[0].tags, ["roman"]);
    assert!(notes[0].pinned);
    assert_eq!(notes[0].color, NoteColor::Teal);
    assert_eq!(
        serde_json::to_value(notes[0].color).unwrap(),
        serde_json::json!("teal")
    );
    assert_eq!(notes[0].modified_at, 1_700_000_100_000);
    let tasks = pc.library.list(&Filter::Tag("maison".into()), "");
    assert_eq!(tasks[0].tasks, Some((1, 2)));
    assert_eq!(pc.text(&tasks[0].id), "- [x] Papier\n- [ ] Encre");
    assert_eq!(pc.library.list(&Filter::Archived, "").len(), 1);

    let again = pc.library.import_backup(&zip, pc.now).unwrap();
    assert_eq!((again.created, again.completed), (0, 3));
    pc.sync_later();
    assert!(files(&pc.phone).is_empty(), "l'import n'écrit rien");
}

#[test]
fn a_backup_completes_synced_notes_without_changing_them() {
    let mut pc = Computer::new();
    write(&pc.phone, "Étincelle.md", "Une idée retravaillée");
    pc.sync();
    let zip = archive(&pc, "backup.json", BACKUP);
    let report = pc.library.import_backup(&zip, pc.now).unwrap();
    assert_eq!((report.created, report.completed), (2, 1));
    let note = &pc.library.list(&Filter::Tag("roman".into()), "")[0];
    assert_eq!(pc.text(&note.id), "Une idée retravaillée");
    assert!(note.on_phone);
}

#[test]
fn an_imported_note_finds_its_phone_file_later() {
    let mut pc = Computer::new();
    let zip = archive(&pc, "backup.json", BACKUP);
    pc.library.import_backup(&zip, pc.now).unwrap();
    write(&pc.phone, "Étincelle.md", "Une idée");
    assert_eq!(pc.sync().created, 0);
    let notes = pc.library.list(&Filter::Tag("roman".into()), "");
    assert_eq!(notes.len(), 1);
    assert!(notes[0].on_phone);
}

#[test]
fn a_wrong_archive_is_refused() {
    let mut pc = Computer::new();
    for (name, content) in [("autre.txt", "x"), ("backup.json", "pas du JSON")] {
        let zip = archive(&pc, name, content);
        assert!(matches!(
            pc.library.import_backup(&zip, pc.now),
            Err(Error::InvalidBackup { .. })
        ));
    }
}

#[test]
fn search_covers_text_tags_and_notebooks() {
    let mut pc = Computer::new();
    let id = pc
        .library
        .create_note("L’Été à Sète", "Le phare s'éteint", pc.now)
        .unwrap();
    pc.library
        .set_tags(&id, vec![" #roman ".into(), "roman".into()], pc.now)
        .unwrap();
    pc.library
        .set_notebook(&id, Some("Carnet bleu"), pc.now)
        .unwrap();
    for query in ["ete", "PHARE sete", "roman", "bleu", "l'ete", ""] {
        assert_eq!(pc.library.list(&Filter::All, query).len(), 1, "{query}");
    }
    assert!(pc.library.list(&Filter::All, "phare absent").is_empty());

    let nav = pc.library.navigation();
    assert_eq!((nav.all, nav.archived, nav.trash), (1, 0, 0));
    assert_eq!(nav.tags[0].count, 1);
    pc.library.set_archived(&id, true, pc.now).unwrap();
    assert_eq!(pc.library.navigation().all, 0);
}

#[test]
fn notes_missing_from_the_folders_are_listed() {
    use draftloftpad_core::SyncState;
    let mut pc = Computer::new();
    let state = |pc: &Computer, id: &str| {
        let notes = pc.library.list(&Filter::All, "");
        notes.iter().find(|note| note.id == id).unwrap().sync
    };
    let shared = pc.note_on_phone("Phare", "un");
    assert_eq!(state(&pc, &shared), SyncState::Synced);
    assert_eq!(pc.library.navigation().not_synced, 0);

    pc.edit(&shared, "deux");
    assert_eq!(state(&pc, &shared), SyncState::Waiting);
    pc.sync();
    assert_eq!(state(&pc, &shared), SyncState::Synced);

    let untitled = pc.library.create_note("", "texte", pc.now).unwrap();
    let local = pc.library.create_note("Ici", "texte", pc.now).unwrap();
    pc.library.keep_local(&local, pc.now).unwrap();
    pc.library.set_sync_enabled(&shared, false, pc.now).unwrap();
    pc.library.set_new_notes_to_phone(false).unwrap();
    let alone = pc.library.create_note("Seule", "texte", pc.now).unwrap();
    pc.sync_later();
    assert_eq!(state(&pc, &untitled), SyncState::Untitled);
    assert_eq!(state(&pc, &local), SyncState::Local);
    assert_eq!(state(&pc, &shared), SyncState::Suspended);
    assert_eq!(state(&pc, &alone), SyncState::Unshared);
    assert_eq!(pc.library.navigation().not_synced, 4);
    assert_eq!(pc.library.list(&Filter::NotSynced, "").len(), 4);

    pc.library.trash(&alone, pc.now).unwrap();
    let trashed = pc.library.list(&Filter::Trash, "");
    assert_eq!(trashed[0].sync, SyncState::Synced);
    assert_eq!(pc.library.navigation().not_synced, 3);
}

#[test]
fn counters_keep_the_names_read_by_the_interface() {
    let pc = Computer::new();
    let value = serde_json::to_value(pc.library.navigation()).unwrap();
    let names: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        names,
        [
            "all",
            "archived",
            "conflicts",
            "folders",
            "notSynced",
            "notebooks",
            "tags",
            "trash"
        ]
    );
}
