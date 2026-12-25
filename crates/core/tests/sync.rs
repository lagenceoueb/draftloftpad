//! Synchronisation entre l'application, le téléphone et les dossiers choisis.

#![allow(clippy::unwrap_used)] // Un test qui échoue doit paniquer.

mod common;

use std::fs;

use common::{Computer, LATER, files, read, write};
use draftloftpad_core::{
    ConflictChoice, Direction, Error, Filter, FolderInput, Library, Notice, PHONE_FOLDER,
};

// ---- Allers-retours ------------------------------------------------------

#[test]
fn a_phone_note_reaches_the_computer() {
    let mut pc = Computer::new();
    write(&pc.phone, "L’été.md", "Un début");
    write(&pc.phone, "Sous-dossier/Autre.txt", "Texte simple");
    let report = pc.sync();
    assert_eq!(report.created, 2);
    let titles: Vec<String> = pc
        .library
        .list(&Filter::All, "")
        .into_iter()
        .map(|n| n.title)
        .collect();
    assert!(titles.contains(&"L’été".to_owned()) && titles.contains(&"Autre".to_owned()));
}

/// Premier essai sous Windows : un dossier au nom composé et un seul fichier,
/// enregistré par le Bloc-notes.
#[test]
fn a_notepad_file_reaches_the_computer() {
    let mut pc = Computer::new();
    let folder = pc.phone.with_file_name("Essai draftLoftPad");
    write(&folder, "Phare.txt", "Un gardien\r\nUne lampe\r\n");
    pc.library
        .set_phone_folder(folder.clone(), Direction::Both)
        .unwrap();
    let report = pc.sync();
    assert_eq!((report.created, report.notices.len()), (1, 0));
    let id = pc.only_note();
    assert_eq!(pc.library.note(&id).unwrap().title, "Phare");
    assert_eq!(read(&folder, "Phare.txt"), "Un gardien\r\nUne lampe\r\n");
}

#[test]
fn a_new_note_waits_for_a_title_and_a_pause() {
    let mut pc = Computer::new();
    let id = pc.library.create_note("", "Texte", pc.now).unwrap();
    pc.sync_later();
    assert!(files(&pc.phone).is_empty());

    pc.library.rename_note(&id, "Idée", false, pc.now).unwrap();
    pc.sync();
    assert!(files(&pc.phone).is_empty(), "la pause n'est pas écoulée");
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Idée.md"]);
    assert_eq!(read(&pc.phone, "Idée.md"), "Texte");
}

#[test]
fn new_notes_stay_here_when_the_setting_is_off() {
    let mut pc = Computer::new();
    pc.library.set_new_notes_to_phone(false).unwrap();
    let id = pc.library.create_note("Privé", "Texte", pc.now).unwrap();
    pc.sync_later();
    assert!(files(&pc.phone).is_empty());
    pc.library.attach(&id, PHONE_FOLDER, pc.now).unwrap();
    pc.sync();
    assert_eq!(files(&pc.phone), ["Privé.md"]);
}

#[test]
fn changes_travel_both_ways() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    write(&pc.phone, "Note.md", "deux");
    assert_eq!(pc.sync().received, 1);
    assert_eq!(pc.text(&id), "deux");

    pc.edit(&id, "trois");
    assert_eq!(pc.sync().sent, 1);
    assert_eq!(read(&pc.phone, "Note.md"), "trois");
    assert_eq!(pc.sync(), draftloftpad_core::SyncReport::default());
}

#[test]
fn an_obsidian_change_reaches_the_phone() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Note", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    assert_eq!(read(&pc.vault, "Note.md"), "un");

    write(&pc.vault, "Note.md", "deux");
    pc.sync();
    assert_eq!(read(&pc.phone, "Note.md"), "deux");

    write(&pc.phone, "Note.md", "trois");
    pc.sync();
    assert_eq!(read(&pc.vault, "Note.md"), "trois");
}

#[test]
fn everything_survives_a_restart() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    pc.reopen();
    assert_eq!(pc.text(&id), "un");
    write(&pc.phone, "Note.md", "deux");
    pc.sync();
    assert_eq!(pc.text(&id), "deux");
    assert_eq!(files(&pc.phone), ["Note.md"]);
}

#[test]
fn windows_line_endings_are_not_a_change() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un\ndeux");
    write(&pc.phone, "Note.md", "\u{feff}un\r\ndeux");
    assert_eq!(pc.sync().received, 0);
    assert_eq!(pc.text(&id), "un\ndeux");
}

// ---- Sens ----------------------------------------------------------------

#[test]
fn a_receive_only_folder_is_never_written() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    pc.library
        .set_phone_folder(pc.phone.clone(), Direction::FolderToApp)
        .unwrap();
    pc.edit(&id, "ici");
    pc.sync();
    assert_eq!(read(&pc.phone, "Note.md"), "un");

    pc.library.trash(&id, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Note.md"]);
    assert!(
        pc.library.list(&Filter::All, "").is_empty(),
        "la note effacée ne revient pas"
    );
}

#[test]
fn a_send_only_folder_is_never_read() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput {
        direction: Direction::AppToFolder,
        ..FolderInput::default()
    });
    let id = pc.note_on_phone("Note", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    write(&pc.vault, "Note.md", "brouillon local");
    pc.sync();
    assert_eq!(pc.text(&id), "un");
    assert_eq!(read(&pc.vault, "Note.md"), "brouillon local");

    // Effacer la copie n'efface pas la note.
    fs::remove_file(pc.vault.join("Note.md")).unwrap();
    pc.sync_later();
    assert_eq!(pc.text(&id), "un");
    assert_eq!(files(&pc.phone), ["Note.md"]);
    assert!(files(&pc.vault).is_empty());
}

#[test]
fn a_note_can_override_the_folder_direction() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    pc.library
        .set_link_direction(&id, PHONE_FOLDER, Some(Direction::AppToFolder))
        .unwrap();
    write(&pc.phone, "Note.md", "téléphone");
    pc.sync();
    assert_eq!(pc.text(&id), "un");
    pc.library
        .set_link_direction(&id, PHONE_FOLDER, None)
        .unwrap();
    pc.sync();
    assert_eq!(pc.text(&id), "téléphone");
}

#[test]
fn a_paused_note_is_left_alone() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    pc.library.set_sync_enabled(&id, false, pc.now).unwrap();
    pc.edit(&id, "ici");
    pc.sync_later();
    assert_eq!(read(&pc.phone, "Note.md"), "un");
    fs::remove_file(pc.phone.join("Note.md")).unwrap();
    pc.sync_later();
    assert_eq!(pc.text(&id), "ici");
}

// ---- Conflits ------------------------------------------------------------

fn conflicted() -> (Computer, String) {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "base");
    pc.edit(&id, "ordinateur");
    write(&pc.phone, "Note.md", "téléphone");
    let report = pc.sync();
    assert_eq!(report.conflicts, 1);
    assert_eq!(pc.text(&id), "ordinateur");
    assert_eq!(read(&pc.phone, "Note.md"), "téléphone");
    (pc, id)
}

#[test]
fn a_double_change_keeps_both_texts() {
    let (mut pc, id) = conflicted();
    // Rien ne bouge tant que personne n'a choisi.
    pc.sync_later();
    assert_eq!(read(&pc.phone, "Note.md"), "téléphone");
    let conflict = pc.library.note(&id).unwrap().conflict.clone().unwrap();
    assert_eq!(conflict.other_text, "téléphone");
}

#[test]
fn choosing_the_current_text_updates_the_phone() {
    let (mut pc, id) = conflicted();
    pc.library
        .resolve_conflict(&id, ConflictChoice::Current, pc.now)
        .unwrap();
    pc.sync();
    assert_eq!(read(&pc.phone, "Note.md"), "ordinateur");
    assert_eq!(pc.library.history(&id).unwrap()[0].text, "téléphone");
}

#[test]
fn choosing_the_other_text_updates_the_note() {
    let (mut pc, id) = conflicted();
    pc.library
        .resolve_conflict(&id, ConflictChoice::Other, pc.now)
        .unwrap();
    assert_eq!(pc.sync().conflicts, 0);
    assert_eq!(pc.text(&id), "téléphone");
    assert_eq!(pc.library.history(&id).unwrap()[0].text, "ordinateur");
}

#[test]
fn choosing_both_creates_a_second_note() {
    let (mut pc, id) = conflicted();
    let copy = pc
        .library
        .resolve_conflict(&id, ConflictChoice::Both, pc.now)
        .unwrap()
        .unwrap();
    pc.sync_later();
    assert_eq!(pc.text(&copy), "téléphone");
    assert_eq!(files(&pc.phone), ["Note (autre version).md", "Note.md"]);
    assert_eq!(read(&pc.phone, "Note.md"), "ordinateur");
}

#[test]
fn typing_over_a_received_change_is_a_conflict() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "base");
    let seen = pc.library.note(&id).unwrap().revision;
    write(&pc.phone, "Note.md", "téléphone");
    pc.sync();
    pc.library
        .save_text(&id, "saisie en cours", seen, pc.now)
        .unwrap();
    let note = pc.library.note(&id).unwrap();
    assert_eq!(note.text, "téléphone");
    assert_eq!(
        note.conflict.as_ref().unwrap().other_text,
        "saisie en cours"
    );
}

#[test]
fn a_text_overwritten_by_the_phone_can_be_recovered() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "base");
    pc.edit(&id, "long travail");
    pc.sync();
    write(&pc.phone, "Note.md", "vieux texte du téléphone");
    pc.sync();
    let old = pc.library.history(&id).unwrap()[0].clone();
    assert_eq!(old.text, "long travail");
    pc.library
        .restore_version(&id, old.replaced_at, pc.now)
        .unwrap();
    pc.sync();
    assert_eq!(read(&pc.phone, "Note.md"), "long travail");
}

// ---- Effacements ---------------------------------------------------------

#[test]
fn deleting_on_the_phone_uses_the_trash() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Note", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    fs::remove_file(pc.phone.join("Note.md")).unwrap();

    pc.sync();
    assert!(pc.library.note(&id).unwrap().is_live(), "délai de grâce");
    pc.now += LATER;
    assert_eq!(pc.sync().trashed, 1);
    pc.sync();
    assert!(files(&pc.vault).is_empty(), "la copie liée part aussi");

    pc.library.restore(&id, pc.now).unwrap();
    pc.sync();
    assert_eq!(read(&pc.phone, "Note.md"), "un");
    assert_eq!(read(&pc.vault, "Note.md"), "un");
    assert_eq!(pc.only_note(), id);
}

#[test]
fn deleting_here_deletes_the_files() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    pc.library.trash(&id, pc.now).unwrap();
    pc.sync();
    assert!(files(&pc.phone).is_empty());
    assert_eq!(pc.library.list(&Filter::Trash, "").len(), 1);
    pc.library.purge(&id).unwrap();
    assert_eq!(pc.library.note(&id), Err(Error::NoteNotFound));
}

#[test]
fn an_edit_beats_a_deletion() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    // Effacée ici, modifiée sur le téléphone.
    pc.library.trash(&id, pc.now).unwrap();
    write(&pc.phone, "Note.md", "deux");
    pc.sync_later();
    assert_eq!(pc.text(&id), "deux");
    assert!(pc.library.note(&id).unwrap().is_live());

    // Modifiée ici, effacée sur le téléphone.
    pc.edit(&id, "trois");
    fs::remove_file(pc.phone.join("Note.md")).unwrap();
    let report = pc.sync_later();
    assert_eq!(pc.text(&id), "trois");
    assert!(matches!(
        report.notices.as_slice(),
        [Notice::KeptAfterDeletion { .. }]
    ));
}

#[test]
fn an_unplugged_folder_deletes_nothing() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    fs::rename(&pc.phone, pc.phone.with_extension("absent")).unwrap();
    let report = pc.sync_later();
    assert!(matches!(
        report.notices.as_slice(),
        [Notice::FolderUnavailable { .. }]
    ));
    assert!(pc.library.note(&id).unwrap().is_live());
    fs::rename(pc.phone.with_extension("absent"), &pc.phone).unwrap();
    assert_eq!(pc.sync(), draftloftpad_core::SyncReport::default());
}

#[test]
fn massive_deletions_wait_for_an_answer() {
    let mut pc = Computer::new();
    for n in 0..5 {
        write(&pc.phone, &format!("Note {n}.md"), &format!("texte {n}"));
    }
    pc.sync();
    for n in 0..5 {
        fs::remove_file(pc.phone.join(format!("Note {n}.md"))).unwrap();
    }
    let report = pc.sync_later();
    assert_eq!(report.suspended[0].titles.len(), 5);
    assert_eq!(pc.library.list(&Filter::All, "").len(), 5);

    // Refus : les fichiers reviennent.
    pc.library.reject_deletions(PHONE_FOLDER).unwrap();
    pc.sync();
    assert_eq!(files(&pc.phone).len(), 5);

    // Accord : les notes partent à la corbeille.
    for n in 0..5 {
        fs::remove_file(pc.phone.join(format!("Note {n}.md"))).unwrap();
    }
    pc.sync_later();
    let count = pc.library.confirm_deletions(PHONE_FOLDER, pc.now).unwrap();
    assert_eq!(count, 5);
    assert_eq!(pc.library.list(&Filter::Trash, "").len(), 5);
}

// ---- Renommages et déplacements ------------------------------------------

#[test]
fn a_renamed_file_keeps_its_note() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Avant", "un\ndeux\ntrois\nquatre");
    pc.library
        .set_tags(&id, vec!["roman".into()], pc.now)
        .unwrap();
    fs::rename(pc.phone.join("Avant.md"), pc.phone.join("Après.md")).unwrap();
    pc.sync();
    assert_eq!(pc.only_note(), id);
    assert_eq!(pc.library.note(&id).unwrap().title, "Après");

    // Le téléphone renomme et modifie dans la même synchronisation.
    fs::remove_file(pc.phone.join("Après.md")).unwrap();
    write(&pc.phone, "Encore.md", "un\ndeux\ntrois\ncinq");
    pc.sync();
    assert_eq!(pc.only_note(), id);
    let note = pc.library.note(&id).unwrap();
    assert_eq!(
        (note.title.as_str(), note.tags.len()),
        ("Encore", 1),
        "{note:?}"
    );
    assert!(note.text.ends_with("cinq"));
}

#[test]
fn renaming_here_spares_the_phone_file_unless_asked() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Avant", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();

    pc.library.rename_note(&id, "Qui ?", false, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Avant.md"]);
    assert_eq!(files(&pc.vault), ["Qui _.md"]);
    assert_eq!(pc.library.note(&id).unwrap().title, "Qui ?");

    pc.library.rename_note(&id, "Après", true, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Après.md"]);
    assert_eq!(pc.only_note(), id);
}

#[test]
fn a_file_moved_in_obsidian_is_followed() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Étincelle", "Une idée");
    fs::create_dir(pc.vault.join("Chapitre 1")).unwrap();
    fs::rename(
        pc.phone.join("Étincelle.md"),
        pc.vault.join("Chapitre 1/Étincelle.md"),
    )
    .unwrap();
    let report = pc.sync_later();
    assert_eq!(report.trashed, 0);
    let note = pc.library.note(&id).unwrap();
    assert!(note.is_live() && note.link(PHONE_FOLDER).is_none());
    assert_eq!(
        note.link(&folder).unwrap().at.path,
        "Chapitre 1/Étincelle.md"
    );
    assert!(
        files(&pc.phone).is_empty(),
        "elle ne retourne pas au téléphone"
    );
}

#[test]
fn moving_takes_the_note_off_the_phone() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Étincelle", "Une idée");
    pc.library.move_from_phone(&id, &folder, pc.now).unwrap();
    assert!(files(&pc.phone).is_empty());
    assert_eq!(read(&pc.vault, "Étincelle.md"), "Une idée");
    pc.sync_later();
    assert_eq!(pc.only_note(), id);
    assert!(files(&pc.phone).is_empty());
}

#[test]
fn moving_refuses_to_lose_a_phone_change() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Étincelle", "Une idée");
    write(&pc.phone, "Étincelle.md", "Une idée revue");
    assert_eq!(
        pc.library.move_from_phone(&id, &folder, pc.now),
        Err(Error::FileChanged)
    );
    assert_eq!(read(&pc.phone, "Étincelle.md"), "Une idée revue");
}

// ---- Notes gardées ici ---------------------------------------------------

/// Contenu du dossier du téléphone, fiches cachées comprises.
fn mentions(dir: &std::path::Path, word: &str) -> bool {
    fs::read_dir(dir).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            return mentions(&path, word);
        }
        path.to_string_lossy().contains(word) || fs::read_to_string(&path).unwrap().contains(word)
    })
}

#[test]
fn a_local_note_writes_nothing_in_shared_folders() {
    let mut pc = Computer::new();
    pc.add_vault(FolderInput {
        rule_tags: vec!["roman".into()],
        ..FolderInput::default()
    });
    let id = pc
        .library
        .create_note("Secret", "Rien que moi", pc.now)
        .unwrap();
    pc.library.keep_local(&id, pc.now).unwrap();
    pc.library
        .set_tags(&id, vec!["roman".into()], pc.now)
        .unwrap();
    pc.sync_later();
    pc.edit(&id, "Rien que moi, revu");
    pc.reopen();
    pc.sync_later();
    assert!(!mentions(&pc.phone, "Secret") && !mentions(&pc.vault, "Secret"));
    assert_eq!(pc.text(&id), "Rien que moi, revu");
}

#[test]
fn a_shared_note_can_become_local_then_shared_again() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Phare", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    write(&pc.vault, "Phare.md", "---\nstatut: brouillon\n---\nun");
    pc.sync();

    pc.library.keep_local(&id, pc.now).unwrap();
    pc.sync_later();
    assert!(!mentions(&pc.phone, "Phare") && !mentions(&pc.vault, "Phare"));
    assert_eq!((pc.only_note(), pc.text(&id)), (id.clone(), "un".into()));
    let history = pc.library.history(&id).unwrap();
    assert!(history.iter().any(|h| h.text.contains("statut: brouillon")));

    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(read(&pc.vault, "Phare.md"), "un");
    assert!(files(&pc.phone).is_empty(), "Obsidian seulement");
}

#[test]
fn keeping_a_note_here_refuses_to_lose_a_change() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Phare", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    write(&pc.vault, "Phare.md", "deux");
    assert_eq!(pc.library.keep_local(&id, pc.now), Err(Error::FileChanged));
    assert_eq!(read(&pc.phone, "Phare.md"), "un");
    assert_eq!(read(&pc.vault, "Phare.md"), "deux");
}

#[test]
fn another_computer_does_not_bring_a_local_note_back() {
    let mut desk = Computer::new();
    let id = desk.note_on_phone("Phare", "un");
    let mut laptop = Computer::sharing(&desk);
    laptop.sync();
    desk.library.keep_local(&id, desk.now).unwrap();
    desk.sync();
    laptop
        .library
        .set_pinned(&id, true, laptop.now + LATER)
        .unwrap();
    laptop.sync_later();
    desk.sync_later();
    laptop.sync_later();
    desk.sync();
    assert!(!mentions(&desk.phone, "Phare"));
    assert_eq!(desk.text(&id), "un");
    assert_eq!(laptop.library.list(&Filter::Trash, "").len(), 1);
}

// ---- Rattachement --------------------------------------------------------

#[test]
fn rules_attach_and_detaching_is_remembered() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput {
        rule_tags: vec!["roman".into()],
        rule_notebooks: vec!["Nouvelles".into()],
        ..FolderInput::default()
    });
    let tagged = pc.note_on_phone("A", "a");
    let filed = pc.note_on_phone("B", "b");
    pc.note_on_phone("C", "c");
    pc.library
        .set_tags(&tagged, vec!["#Roman".into()], pc.now)
        .unwrap();
    pc.library
        .set_notebook(&filed, Some("nouvelles"), pc.now)
        .unwrap();
    pc.sync();
    assert_eq!(files(&pc.vault), ["A.md", "B.md"]);

    pc.library.detach(&tagged, &folder, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.vault), ["A.md", "B.md"], "le fichier reste");
    assert!(pc.library.note(&tagged).unwrap().link(&folder).is_none());
}

#[test]
fn a_tag_in_the_text_chooses_the_folder() {
    let mut pc = Computer::new();
    pc.add_vault(FolderInput {
        rule_tags: vec!["étincelle".into()],
        ..FolderInput::default()
    });
    pc.library
        .create_note("Idée", "Un phare #Etincelle", pc.now)
        .unwrap();
    pc.library
        .create_note("Courses", "# Étincelle\ndu pain", pc.now)
        .unwrap();
    pc.sync();
    assert!(files(&pc.vault).is_empty(), "la pause n'est pas écoulée");
    pc.sync_later();
    assert_eq!(files(&pc.vault), ["Idée.md"]);
    assert_eq!(files(&pc.phone), ["Courses.md"]);

    // Une note du téléphone y garde son original.
    write(&pc.phone, "Mobile.md", "Vu ce matin #étincelle/mer");
    pc.sync();
    assert_eq!(files(&pc.vault), ["Idée.md", "Mobile.md"]);
    assert_eq!(files(&pc.phone), ["Courses.md", "Mobile.md"]);
}

#[test]
fn a_missing_rule_folder_does_not_send_the_note_to_the_phone() {
    let mut pc = Computer::new();
    pc.add_vault(FolderInput {
        rule_tags: vec!["roman".into()],
        ..FolderInput::default()
    });
    let away = pc.vault.with_file_name("Débranché");
    fs::rename(&pc.vault, &away).unwrap();
    pc.library.create_note("Idée", "#roman", pc.now).unwrap();
    pc.sync_later();
    assert!(files(&pc.phone).is_empty());
    fs::rename(&away, &pc.vault).unwrap();
    pc.sync();
    assert_eq!(files(&pc.vault), ["Idée.md"]);
    assert!(files(&pc.phone).is_empty());
}

#[test]
fn new_files_arrive_in_the_inbox_and_can_be_sorted() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput {
        inbox: " Notes\\Inbox/ ".into(),
        ..FolderInput::default()
    });
    let id = pc.note_on_phone("Phare", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    assert_eq!(read(&pc.vault, "Notes/Inbox/Phare.md"), "un");

    fs::create_dir(pc.vault.join("Projets")).unwrap();
    fs::rename(
        pc.vault.join("Notes/Inbox/Phare.md"),
        pc.vault.join("Projets/Phare.md"),
    )
    .unwrap();
    assert_eq!(pc.sync_later().trashed, 0);
    pc.edit(&id, "deux");
    pc.sync();
    assert_eq!(read(&pc.vault, "Projets/Phare.md"), "deux");
    assert_eq!(read(&pc.phone, "Phare.md"), "deux");
}

#[test]
fn an_inbox_must_stay_visible_and_inside_its_folder() {
    let mut pc = Computer::new();
    let input = |name: &str, path: &std::path::Path, inbox: &str| FolderInput {
        name: name.into(),
        path: path.to_path_buf(),
        inbox: inbox.into(),
        ..FolderInput::default()
    };
    for inbox in ["..", ".caché", "a/../b", "C:"] {
        assert_eq!(
            pc.library.set_folder(input("V", &pc.vault, inbox)),
            Err(Error::InvalidInbox)
        );
    }
    let sparks = pc.vault.join("Étincelles");
    fs::create_dir(&sparks).unwrap();
    pc.library.set_folder(input("E", &sparks, "")).unwrap();
    assert_eq!(
        pc.library
            .set_folder(input("V", &pc.vault, "étincelles/Inbox")),
        Err(Error::FolderOverlap)
    );
    pc.library
        .set_folder(input("V", &pc.vault, "Inbox"))
        .unwrap();
}

#[test]
fn deleting_here_deletes_every_linked_file() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Phare", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    pc.library.trash(&id, pc.now).unwrap();
    pc.sync();
    assert!(files(&pc.phone).is_empty() && files(&pc.vault).is_empty());
    assert_eq!(pc.text(&id), "un");
    pc.library.restore(&id, pc.now).unwrap();
    pc.sync();
    assert_eq!(read(&pc.phone, "Phare.md"), "un");
    assert_eq!(read(&pc.vault, "Phare.md"), "un");
}

#[test]
fn an_existing_file_is_never_overwritten() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    write(&pc.vault, "note.md", "déjà là");
    let id = pc.note_on_phone("Note", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    assert_eq!(read(&pc.vault, "note.md"), "déjà là");
    assert_eq!(read(&pc.vault, "Note (2).md"), "un");
}

#[test]
fn other_vault_files_are_not_imported() {
    let mut pc = Computer::new();
    pc.add_vault(FolderInput::default());
    write(&pc.vault, "Roman.md", "chapitre");
    pc.sync_later();
    assert!(pc.library.list(&Filter::All, "").is_empty());
}

#[test]
fn obsidian_headers_never_reach_the_phone() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput {
        write_tags: true,
        ..FolderInput::default()
    });
    let id = pc.note_on_phone("Note", "un");
    pc.library
        .set_tags(&id, vec!["roman".into()], pc.now)
        .unwrap();
    pc.library.attach(&id, &folder, pc.now).unwrap();
    pc.sync();
    assert_eq!(
        read(&pc.vault, "Note.md"),
        "---\ntags:\n  - \"roman\"\n---\n\nun"
    );
    assert_eq!(read(&pc.phone, "Note.md"), "un");

    write(
        &pc.vault,
        "Note.md",
        "---\nstatut: brouillon\ntags: [roman, perso]\n---\n\ndeux",
    );
    pc.sync();
    assert_eq!(read(&pc.phone, "Note.md"), "deux");
    write(&pc.phone, "Note.md", "trois");
    pc.sync();
    assert_eq!(
        read(&pc.vault, "Note.md"),
        "---\nstatut: brouillon\ntags: [roman, perso]\n---\n\ntrois"
    );

    pc.library.set_tags(&id, vec![], pc.now).unwrap();
    pc.sync();
    assert_eq!(
        read(&pc.vault, "Note.md"),
        "---\nstatut: brouillon\ntags:\n  - \"perso\"\n---\n\ntrois"
    );
    assert_eq!(pc.sync().sent, 0);
}

#[test]
fn folders_inside_the_phone_folder_are_refused() {
    let mut pc = Computer::new();
    let inside = pc.phone.join("Sous");
    fs::create_dir(&inside).unwrap();
    let result = pc.library.set_folder(FolderInput {
        name: "Sous".into(),
        path: inside,
        ..FolderInput::default()
    });
    assert_eq!(result, Err(Error::FolderOverlap));
}

#[test]
fn the_vault_may_contain_the_phone_folder() {
    let mut pc = Computer::new();
    let sparks = pc.vault.join("Étincelles");
    fs::create_dir(&sparks).unwrap();
    pc.library
        .set_phone_folder(sparks.clone(), Direction::Both)
        .unwrap();
    pc.add_vault(FolderInput::default());
    write(&sparks, "Idée.md", "une");
    pc.sync();
    let id = pc.only_note();
    fs::rename(sparks.join("Idée.md"), pc.vault.join("Idée.md")).unwrap();
    assert_eq!(pc.sync_later().trashed, 0);
    assert!(pc.library.note(&id).unwrap().link("romans").is_some());
}

#[test]
fn changing_the_phone_folder_copies_and_deletes_nothing() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    let other = pc.vault.join("Neuf");
    fs::create_dir(&other).unwrap();
    pc.library
        .set_phone_folder(other.clone(), Direction::Both)
        .unwrap();
    pc.sync_later();
    assert!(files(&other).is_empty());
    assert_eq!(files(&pc.phone), ["Note.md"]);
    assert!(pc.library.note(&id).unwrap().is_live());

    pc.library
        .set_phone_folder(pc.phone.clone(), Direction::Both)
        .unwrap();
    pc.sync();
    assert_eq!(pc.only_note(), id);
    assert!(pc.library.note(&id).unwrap().link(PHONE_FOLDER).is_some());
}

// ---- Deux ordinateurs ----------------------------------------------------

#[test]
fn two_computers_share_tags_and_changes() {
    let mut desk = Computer::new();
    let mut laptop = Computer::sharing(&desk);
    write(&desk.phone, "Note.md", "un");
    desk.sync();
    laptop.sync();
    let id = desk.only_note();
    assert_eq!(laptop.only_note(), id, "même identifiant des deux côtés");

    desk.library
        .set_tags(&id, vec!["roman".into()], desk.now)
        .unwrap();
    desk.edit(&id, "deux");
    desk.sync();
    laptop.sync();
    let note = laptop.library.note(&id).unwrap();
    assert_eq!(note.tags, ["roman"]);
    assert_eq!(note.text, "deux");
    assert_eq!(desk.sync(), draftloftpad_core::SyncReport::default());
    assert_eq!(laptop.sync(), draftloftpad_core::SyncReport::default());
}

#[test]
fn a_deletion_reaches_the_other_computer_and_can_be_undone() {
    let mut desk = Computer::new();
    let id = desk.note_on_phone("Note", "un");
    let mut laptop = Computer::sharing(&desk);
    laptop.sync();
    desk.library.trash(&id, desk.now).unwrap();
    desk.sync();
    laptop.sync_later();
    assert!(!laptop.library.note(&id).unwrap().is_live());

    laptop.library.restore(&id, laptop.now).unwrap();
    laptop.sync();
    desk.sync();
    assert_eq!(desk.only_note(), id);
    assert_eq!(files(&desk.phone), ["Note.md"]);
}

#[test]
fn a_note_moved_off_the_phone_is_not_deleted_elsewhere() {
    let mut desk = Computer::new();
    let folder = desk.add_vault(FolderInput::default());
    let id = desk.note_on_phone("Note", "un");
    let mut laptop = Computer::sharing(&desk);
    laptop.sync();
    desk.library
        .move_from_phone(&id, &folder, desk.now)
        .unwrap();
    desk.sync();
    laptop.sync_later();
    assert!(laptop.library.note(&id).unwrap().is_live());
    assert_eq!(laptop.text(&id), "un");
}

#[test]
fn a_hostile_shared_card_cannot_leave_its_folder() {
    let mut pc = Computer::new();
    let id = "0123456789abcdef0123456789abcdef";
    write(pc.phone.parent().unwrap(), "secret.md", "secret");
    write(
        &pc.phone,
        &format!(".draftloftpad/notes/{id}.json"),
        &format!(
            r#"{{"id":"{id}","title":"x","createdAt":1,"syncEnabled":true,
            "placements":[{{"folder":"telephone","path":"../secret.md"}}]}}"#
        ),
    );
    pc.sync();
    assert_eq!(pc.library.note(id), Err(Error::NoteNotFound));
}

// ---- Robustesse ----------------------------------------------------------

#[test]
fn unreadable_files_are_reported_and_kept() {
    let mut pc = Computer::new();
    fs::write(pc.phone.join("Binaire.md"), [0xff, 0xfe, 0x00]).unwrap();
    let report = pc.sync();
    assert!(matches!(
        report.notices.as_slice(),
        [Notice::Unreadable { .. }]
    ));
    assert_eq!(files(&pc.phone), ["Binaire.md"]);
}

#[test]
fn a_damaged_card_does_not_block_the_library() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Note", "un");
    write(&pc.data_dir(), &format!("notes/{id}.json"), "{ tronqué");
    let library = Library::open(pc.data_dir()).unwrap();
    assert_eq!(library.damaged().len(), 1);
    pc.library = library;
    pc.sync();
    assert_eq!(pc.text(&id), "un", "la note revient depuis son fichier");
}
