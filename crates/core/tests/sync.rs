//! Synchronisation entre l'application, le téléphone et les dossiers choisis.

#![allow(clippy::unwrap_used)] // Un test qui échoue doit paniquer.

mod common;

use std::fs;

use common::{Computer, LATER, files, read, write};
use quillnotepad_core::{
    ConflictChoice, Direction, Error, Filter, FolderInput, Library, NoteColor, Notice,
    PHONE_FOLDER, RuleState,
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
    let folder = pc.phone.with_file_name("Essai QuillNotePad");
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
    assert_eq!(pc.sync(), quillnotepad_core::SyncReport::default());
}

#[test]
fn a_moved_note_follows_its_obsidian_file() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput::default());
    let id = pc.note_on_phone("Note", "un");
    pc.library.attach(&id, &folder, pc.now).unwrap();
    assert!(files(&pc.phone).is_empty(), "un seul fichier");
    write(&pc.vault, "Note.md", "deux");
    pc.sync();
    assert_eq!(pc.text(&id), "deux");
    pc.edit(&id, "trois");
    pc.sync();
    assert_eq!(read(&pc.vault, "Note.md"), "trois");
    assert!(files(&pc.phone).is_empty());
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
    assert!(pc.library.note(&id).unwrap().is_live());
    assert!(files(&pc.phone).is_empty() && files(&pc.vault).is_empty());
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
    let id = pc.note_on_phone("Note", "un");
    fs::remove_file(pc.phone.join("Note.md")).unwrap();

    pc.sync();
    assert!(pc.library.note(&id).unwrap().is_live(), "délai de grâce");
    pc.now += LATER;
    assert_eq!(pc.sync().trashed, 1);

    pc.library.restore(&id, pc.now).unwrap();
    pc.sync();
    assert_eq!(read(&pc.phone, "Note.md"), "un");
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
    assert_eq!(pc.sync(), quillnotepad_core::SyncReport::default());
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
    let phone = pc.note_on_phone("Avant", "un");
    let vault = pc.note_on_phone("Coffre", "deux");
    pc.library.attach(&vault, &folder, pc.now).unwrap();

    for id in [&phone, &vault] {
        pc.library.rename_note(id, "Qui ?", false, pc.now).unwrap();
    }
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Avant.md"]);
    assert_eq!(files(&pc.vault), ["Qui _.md"]);
    assert_eq!(pc.library.note(&phone).unwrap().title, "Qui ?");

    pc.library
        .rename_note(&phone, "Après", true, pc.now)
        .unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Après.md"]);
    assert_eq!(pc.library.list(&Filter::All, "").len(), 2);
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
    pc.library.attach(&id, &folder, pc.now).unwrap();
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
        pc.library.attach(&id, &folder, pc.now),
        Err(Error::FileChanged)
    );
    assert_eq!(read(&pc.phone, "Étincelle.md"), "Une idée revue");
    assert!(files(&pc.vault).is_empty());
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
fn a_manual_move_wins_over_the_rules() {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput {
        rule_tags: vec!["roman".into()],
        rule_notebooks: vec!["Nouvelles".into()],
        ..FolderInput::default()
    });
    pc.library
        .answer_relocations(&folder, true, pc.now)
        .unwrap();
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
    assert_eq!(files(&pc.phone), ["C.md"]);

    pc.library.attach(&tagged, PHONE_FOLDER, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.vault), ["B.md"]);
    assert_eq!(files(&pc.phone), ["A.md", "C.md"]);

    // La case remet la règle en route.
    pc.library
        .set_folder_rule(&tagged, &folder, true, pc.now)
        .unwrap();
    pc.sync();
    assert_eq!(files(&pc.vault), ["A.md", "B.md"]);
    // Carnet retiré : retour sur le téléphone.
    pc.library.set_notebook(&filed, None, pc.now).unwrap();
    pc.sync();
    assert_eq!(files(&pc.phone), ["B.md", "C.md"]);
    assert_eq!(pc.library.list(&Filter::All, "").len(), 3);
}

// ---- Un seul fichier par note --------------------------------------------

/// Un coffre qui reçoit les notes portant `#ecriture`.
fn with_sparks() -> (Computer, String) {
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput {
        rule_tags: vec!["ecriture".into()],
        inbox: "Inbox".into(),
        ..FolderInput::default()
    });
    pc.library
        .answer_relocations(&folder, true, pc.now)
        .unwrap();
    fs::create_dir_all(pc.vault.join("Inbox")).unwrap();
    (pc, folder)
}

/// Une note rangée par la règle, son ancien fichier retiré du téléphone.
fn moved_by_the_rule() -> (Computer, String, String) {
    let (mut pc, folder) = with_sparks();
    let id = pc.note_on_phone("Idée", "Un phare\nUne lampe\nUn gardien");
    pc.library
        .set_folder_rule(&id, &folder, true, pc.now)
        .unwrap();
    pc.sync();
    assert!(files(&pc.phone).is_empty());
    assert_eq!(files(&pc.vault.join("Inbox")), ["Idée.md"]);
    (pc, folder, id)
}

#[test]
fn a_tag_in_the_text_chooses_the_folder() {
    let (mut pc, _) = with_sparks();
    let inbox = pc.vault.join("Inbox");
    pc.library
        .create_note("Idée", "Un phare #Écriture", pc.now)
        .unwrap();
    pc.library.create_note("Courses", "Pain", pc.now).unwrap();
    pc.sync();
    assert!(files(&inbox).is_empty(), "la pause n'est pas écoulée");
    pc.sync_later();
    assert_eq!(files(&inbox), ["Idée.md"]);
    assert_eq!(files(&pc.phone), ["Courses.md"]);

    // Une note du téléphone suit la même règle.
    write(&pc.phone, "Mobile.md", "Vu ce matin #ecriture/mer");
    pc.sync();
    assert_eq!(files(&inbox), ["Idée.md", "Mobile.md"]);
    assert_eq!(files(&pc.phone), ["Courses.md"]);
    assert_eq!(pc.library.list(&Filter::All, "").len(), 3);
    assert_eq!(pc.sync(), quillnotepad_core::SyncReport::default());
}

#[test]
fn a_removed_tag_brings_the_note_back_to_the_phone() {
    let (mut pc, folder, id) = moved_by_the_rule();
    // Texte tout juste modifié : la case agit sans attendre la pause.
    pc.edit(&id, "Un phare\nUne lampe");
    pc.library
        .set_folder_rule(&id, &folder, false, pc.now)
        .unwrap();
    pc.sync();
    assert_eq!(files(&pc.phone), ["Idée.md"]);
    assert!(files(&pc.vault.join("Inbox")).is_empty());
    assert_eq!(pc.only_note(), id);

    // Le même aller-retour avec un tag écrit dans le texte.
    pc.edit(&id, "Un phare #ecriture");
    pc.sync();
    assert_eq!(files(&pc.phone), ["Idée.md"], "la pause n'est pas écoulée");
    pc.sync_later();
    assert!(files(&pc.phone).is_empty());
    write(&pc.vault, "Inbox/Idée.md", "Un phare");
    pc.sync_later();
    assert_eq!(read(&pc.phone, "Idée.md"), "Un phare");
    assert!(files(&pc.vault.join("Inbox")).is_empty());
}

#[test]
fn the_first_departures_wait_for_an_answer() {
    let rule = || FolderInput {
        rule_tags: vec!["ecriture".into()],
        ..FolderInput::default()
    };
    for accept in [true, false] {
        let mut pc = Computer::new();
        write(&pc.phone, "Un.md", "a #ecriture");
        write(&pc.phone, "Deux.md", "b #ecriture");
        write(&pc.phone, "Trois.md", "c");
        pc.sync();
        let folder = pc.add_vault(rule());
        let report = pc.sync_later();
        let mut titles = report.relocations[0].titles.clone();
        titles.sort();
        assert_eq!(titles, ["Deux", "Un"]);
        assert_eq!(files(&pc.phone).len(), 3);
        assert!(files(&pc.vault).is_empty());

        pc.library
            .answer_relocations(&folder, accept, pc.now)
            .unwrap();
        pc.reopen();
        assert!(pc.sync_later().relocations.is_empty());
        let (phone, vault) = if accept { (1, 2) } else { (3, 0) };
        assert_eq!(files(&pc.phone).len(), phone);
        assert_eq!(files(&pc.vault).len(), vault);

        // Ensuite, une note taguée part sans question.
        write(&pc.phone, "Quatre.md", "d #ecriture");
        assert!(pc.sync_later().relocations.is_empty());
        assert_eq!(files(&pc.vault).len(), vault + 1);

        // Un autre tag, une autre question.
        pc.add_vault(FolderInput {
            rule_tags: vec!["mer".into()],
            ..FolderInput::default()
        });
        write(&pc.phone, "Cinq.md", "e #mer");
        assert_eq!(pc.sync_later().relocations[0].titles, ["Cinq"]);
    }
}

#[test]
fn a_file_recreated_by_the_phone_is_not_a_second_note() {
    let (mut pc, _, id) = moved_by_the_rule();
    let inbox = pc.vault.join("Inbox");

    // Le même texte : le fichier est en trop.
    write(&pc.phone, "Idée.md", "Un phare\nUne lampe\nUn gardien");
    pc.sync();
    assert_eq!(pc.only_note(), id);
    assert!(files(&pc.phone).is_empty());

    // Un texte modifié sur le téléphone est repris.
    write(&pc.phone, "Idée.md", "Un phare\nUne lampe\nUn chien");
    pc.sync();
    assert_eq!(pc.only_note(), id);
    assert_eq!(read(&inbox, "Idée.md"), "Un phare\nUne lampe\nUn chien");
    assert!(files(&pc.phone).is_empty());

    // Une courte note complétée se reconnaît aussi.
    pc.edit(&id, "Un chien");
    pc.sync();
    write(&pc.phone, "Idée.md", "Un chien\nnoir");
    assert_eq!(pc.sync().conflicts, 0);
    assert_eq!(read(&inbox, "Idée.md"), "Un chien\nnoir");
    assert!(files(&pc.phone).is_empty());

    // Modifié des deux côtés : les deux textes sont gardés.
    pc.edit(&id, "Un phare\nUne lampe\nUn chat");
    write(&pc.phone, "Idée.md", "Un phare\nUne lampe\nUn marin");
    assert_eq!(pc.sync().conflicts, 1);
    assert_eq!(read(&pc.phone, "Idée.md"), "Un phare\nUne lampe\nUn marin");
    pc.library
        .resolve_conflict(&id, ConflictChoice::Current, pc.now)
        .unwrap();
    pc.sync();
    assert_eq!(pc.only_note(), id);
    assert_eq!(read(&inbox, "Idée.md"), "Un phare\nUne lampe\nUn chat");
    assert!(files(&pc.phone).is_empty());

    // Revenu puis reparti : ce n'est pas un effacement.
    write(&pc.phone, "Idée.md", "Autre chose");
    assert_eq!(pc.sync().conflicts, 1);
    fs::remove_file(pc.phone.join("Idée.md")).unwrap();
    pc.sync_later();
    assert!(pc.library.note(&id).unwrap().is_live());
    assert_eq!(files(&inbox), ["Idée.md"]);
}

#[test]
fn an_unrelated_phone_note_with_the_old_name_can_be_kept_apart() {
    let (mut pc, _, id) = moved_by_the_rule();
    write(&pc.phone, "Idée.md", "Pain, lait");
    assert_eq!(pc.sync().conflicts, 1);
    pc.library
        .set_folder_rule(&id, "romans", false, pc.now)
        .unwrap();
    pc.library
        .resolve_conflict(&id, ConflictChoice::Both, pc.now)
        .unwrap();
    pc.sync_later();
    assert_eq!(pc.library.list(&Filter::All, "").len(), 2);
    let texts: Vec<String> = files(&pc.phone)
        .iter()
        .map(|name| read(&pc.phone, name))
        .collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts.contains(&"Pain, lait".to_owned()));
}

/// Écrit une fiche comme l'ancienne version : une copie liée dans le coffre.
fn with_linked_copy(tag: &str) -> (Computer, String, String) {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Phare", "un");
    let folder = pc.add_vault(FolderInput {
        rule_tags: vec!["ecriture".into()],
        ..FolderInput::default()
    });
    let card = format!("notes/{id}.json");
    let mut note: serde_json::Value = serde_json::from_str(&read(&pc.data_dir(), &card)).unwrap();
    let mut link = note["links"][0].clone();
    link["folder"] = folder.clone().into();
    note["links"].as_array_mut().unwrap().push(link);
    if !tag.is_empty() {
        note["tags"] = serde_json::json!([tag]);
    }
    for field in ["departures", "ruledBy"] {
        note.as_object_mut().unwrap().remove(field);
    }
    write(&pc.data_dir(), &card, &note.to_string());
    fs::remove_dir_all(pc.phone.join(".quillnotepad")).unwrap();
    write(&pc.vault, "Phare.md", "un");
    pc.reopen();
    (pc, folder, id)
}

#[test]
fn old_linked_copies_are_brought_together() {
    // Sans tag : le fichier du téléphone reste.
    let (mut pc, _, id) = with_linked_copy("");
    write(&pc.vault, "Phare.md", "---\nstatut: vu\n---\ndeux");
    pc.sync();
    assert_eq!(read(&pc.phone, "Phare.md"), "deux");
    assert!(files(&pc.vault).is_empty());
    assert_eq!(pc.only_note(), id);
    let history = pc.library.history(&id).unwrap();
    assert!(history.iter().any(|h| h.text.contains("statut: vu")));

    // Avec le tag : le coffre garde la note, après accord.
    let (mut pc, folder, id) = with_linked_copy("ecriture");
    assert_eq!(pc.sync().relocations[0].titles, ["Phare"]);
    assert_eq!(files(&pc.phone), ["Phare.md"]);
    pc.library
        .answer_relocations(&folder, true, pc.now)
        .unwrap();
    pc.sync();
    assert!(files(&pc.phone).is_empty());
    assert_eq!(
        (read(&pc.vault, "Phare.md"), pc.only_note()),
        ("un".into(), id)
    );
}

#[test]
fn different_linked_copies_wait_for_a_choice() {
    let (mut pc, _, id) = with_linked_copy("");
    write(&pc.phone, "Phare.md", "téléphone");
    write(&pc.vault, "Phare.md", "coffre");
    assert_eq!(pc.sync_later().conflicts, 1);
    assert_eq!(read(&pc.phone, "Phare.md"), "téléphone");
    assert_eq!(read(&pc.vault, "Phare.md"), "coffre");
    pc.library
        .resolve_conflict(&id, ConflictChoice::Other, pc.now)
        .unwrap();
    pc.sync();
    assert_eq!(files(&pc.phone).len() + files(&pc.vault).len(), 1);
    let history = pc.library.history(&id).unwrap();
    let kept = pc.text(&id);
    for text in ["téléphone", "coffre"] {
        assert!(kept == text || history.iter().any(|h| h.text == text));
    }
}

#[test]
fn a_change_made_during_the_move_is_not_lost() {
    let (mut pc, folder) = with_sparks();
    let id = pc.note_on_phone("Idée", "un");
    pc.library
        .set_folder_rule(&id, &folder, true, pc.now)
        .unwrap();
    // Le téléphone écrit juste avant la synchronisation.
    write(&pc.phone, "Idée.md", "deux");
    pc.sync();
    assert_eq!(read(&pc.vault, "Inbox/Idée.md"), "deux");
    assert!(files(&pc.phone).is_empty());
    assert_eq!(pc.only_note(), id);
}

#[test]
fn an_unplugged_destination_removes_nothing() {
    let (mut pc, folder) = with_sparks();
    let id = pc.note_on_phone("Idée", "un");
    let away = pc.vault.with_file_name("Débranché");
    fs::rename(&pc.vault, &away).unwrap();
    pc.library
        .set_folder_rule(&id, &folder, true, pc.now)
        .unwrap();
    pc.library
        .create_note("Neuve", "#ecriture", pc.now)
        .unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Idée.md"]);
    assert_eq!(
        pc.library.attach(&id, &folder, pc.now),
        Err(Error::FolderUnavailable)
    );
    assert_eq!(files(&pc.phone), ["Idée.md"]);

    fs::rename(&away, &pc.vault).unwrap();
    pc.sync();
    assert!(files(&pc.phone).is_empty());
    assert_eq!(files(&pc.vault.join("Inbox")), ["Idée.md", "Neuve.md"]);

    // Même prudence au retour, si le téléphone n'est pas là.
    let away = pc.phone.with_file_name("Débranché");
    fs::rename(&pc.phone, &away).unwrap();
    pc.library
        .set_folder_rule(&id, &folder, false, pc.now)
        .unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.vault.join("Inbox")).len(), 2);
    fs::rename(&away, &pc.phone).unwrap();
    pc.sync();
    assert_eq!(files(&pc.phone), ["Idée.md"]);
}

#[test]
fn a_note_sorted_in_obsidian_stays_where_it_was_put() {
    let (mut pc, folder, id) = moved_by_the_rule();
    fs::create_dir(pc.vault.join("Roman")).unwrap();
    fs::rename(
        pc.vault.join("Inbox/Idée.md"),
        pc.vault.join("Roman/Idée.md"),
    )
    .unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.vault.join("Roman")), ["Idée.md"]);
    let note = pc.library.note(&id).unwrap();
    assert_eq!(note.link(&folder).unwrap().at.path, "Roman/Idée.md");

    // Remise à la main sur le téléphone, tag compris : elle y reste.
    fs::rename(pc.vault.join("Roman/Idée.md"), pc.phone.join("Idée.md")).unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Idée.md"]);
    assert!(files(&pc.vault.join("Inbox")).is_empty());
}

#[test]
fn a_receive_only_phone_folder_keeps_its_file() {
    let (mut pc, folder) = with_sparks();
    let id = pc.note_on_phone("Idée", "un");
    pc.library
        .set_phone_folder(pc.phone.clone(), Direction::FolderToApp)
        .unwrap();
    pc.library
        .set_folder_rule(&id, &folder, true, pc.now)
        .unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Idée.md"]);
    assert!(files(&pc.vault.join("Inbox")).is_empty());
}

#[test]
fn the_box_reads_and_sets_the_tag() {
    let (mut pc, folder) = with_sparks();
    let id = pc.library.create_note("Idée", "un", pc.now).unwrap();
    let state = |pc: &Computer| {
        let rules = pc.library.folder_rules(&id).unwrap();
        assert_eq!((rules.len(), rules[0].tag.as_str()), (1, "ecriture"));
        rules[0].state
    };
    assert_eq!(state(&pc), RuleState::Off);
    for _ in 0..2 {
        pc.library
            .set_folder_rule(&id, &folder, true, pc.now)
            .unwrap();
    }
    assert_eq!(state(&pc), RuleState::Field);
    assert_eq!(pc.library.note(&id).unwrap().tags, ["ecriture"]);
    pc.library
        .set_folder_rule(&id, &folder, false, pc.now)
        .unwrap();
    assert_eq!(state(&pc), RuleState::Off);
    pc.edit(&id, "un #Écriture/mer");
    assert_eq!(state(&pc), RuleState::Text);
}

#[test]
fn another_computer_follows_a_move_and_can_undo_it() {
    let (mut desk, folder) = with_sparks();
    let id = desk.note_on_phone("Idée", "un");
    // Le portable n'a ni le coffre ni la règle.
    let mut laptop = Computer::sharing(&desk);
    laptop.now = desk.now;
    laptop.sync();
    desk.library
        .set_folder_rule(&id, &folder, true, desk.now)
        .unwrap();
    desk.sync();
    laptop.sync_later();
    assert_eq!(laptop.only_note(), id);
    assert!(files(&desk.phone).is_empty(), "le portable n'y touche pas");

    // Le téléphone recrée le fichier : le portable ne crée pas de doublon.
    write(&desk.phone, "Idée.md", "un");
    laptop.sync();
    assert_eq!(laptop.only_note(), id);
    desk.now = laptop.now;
    desk.sync();
    assert!(files(&desk.phone).is_empty());
    laptop.sync_later();
    assert!(laptop.library.note(&id).unwrap().is_live());

    // Tag retiré sur le portable : l'ordinateur du coffre ramène la note.
    laptop.library.set_tags(&id, vec![], laptop.now).unwrap();
    laptop.sync();
    desk.now = laptop.now;
    desk.sync();
    laptop.sync_later();
    assert_eq!(files(&desk.phone), ["Idée.md"]);
    assert!(files(&desk.vault.join("Inbox")).is_empty());
    assert_eq!((desk.only_note(), laptop.only_note()), (id.clone(), id));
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
fn a_new_note_leaves_after_a_stay_in_the_trash() {
    let mut pc = Computer::new();
    let id = pc.library.create_note("Idée", "x", pc.now).unwrap();
    pc.library.trash(&id, pc.now).unwrap();
    pc.sync_later();
    assert!(files(&pc.phone).is_empty());
    pc.library.restore(&id, pc.now).unwrap();
    pc.sync();
    assert_eq!(files(&pc.phone), ["Idée.md"]);
}

#[test]
fn a_color_is_shared_without_touching_the_files() {
    let mut pc = Computer::new();
    let id = pc.note_on_phone("Phare", "un");
    let before = fs::metadata(pc.phone.join("Phare.md")).unwrap().modified();
    let mut other = Computer::sharing(&pc);
    other.now = pc.now;
    other.sync();
    pc.library.set_color(&id, NoteColor::Teal, pc.now).unwrap();
    assert_eq!(pc.sync().sent, 0);
    let after = fs::metadata(pc.phone.join("Phare.md")).unwrap().modified();
    assert_eq!(before.unwrap(), after.unwrap());
    other.sync();
    assert_eq!(other.library.note(&id).unwrap().color, NoteColor::Teal);
    pc.reopen();
    assert_eq!(pc.library.note(&id).unwrap().color, NoteColor::Teal);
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
fn deleting_here_deletes_the_obsidian_file() {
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
    assert_eq!(read(&pc.vault, "Phare.md"), "un");
    assert!(files(&pc.phone).is_empty());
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
    assert_eq!(
        read(&pc.vault, "Note.md"),
        "---\ntags:\n  - \"roman\"\n---\n\nun"
    );

    write(
        &pc.vault,
        "Note.md",
        "---\nstatut: brouillon\ntags: [roman, perso]\n---\n\ndeux",
    );
    pc.sync();
    assert_eq!(pc.text(&id), "deux");
    pc.edit(&id, "trois");
    pc.sync();
    assert_eq!(
        read(&pc.vault, "Note.md"),
        "---\nstatut: brouillon\ntags: [roman, perso]\n---\n\ntrois"
    );

    pc.library.set_tags(&id, vec![], pc.now).unwrap();
    pc.sync();
    let whole = "---\nstatut: brouillon\ntags:\n  - \"perso\"\n---\n\ntrois";
    assert_eq!(read(&pc.vault, "Note.md"), whole);
    assert_eq!(pc.sync().sent, 0);

    // De retour sur le téléphone, l'en-tête reste dans les anciennes versions.
    pc.library.attach(&id, PHONE_FOLDER, pc.now).unwrap();
    assert_eq!(read(&pc.phone, "Note.md"), "trois");
    assert!(files(&pc.vault).is_empty());
    assert_eq!(pc.library.history(&id).unwrap()[0].text, whole);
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
    assert_eq!(desk.sync(), quillnotepad_core::SyncReport::default());
    assert_eq!(laptop.sync(), quillnotepad_core::SyncReport::default());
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
    desk.library.attach(&id, &folder, desk.now).unwrap();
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
        &format!(".quillnotepad/notes/{id}.json"),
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

#[test]
fn the_box_writes_its_tag_in_the_file_which_stays_in_place() {
    let mut pc = Computer::new();
    write(&pc.phone, "Phare.md", "Une idée");
    pc.sync();
    let id = pc.library.list(&Filter::All, "")[0].id.clone();
    assert_eq!(pc.library.tag_box_checked(&id).unwrap(), None);
    pc.library.set_tag_box("#ecriture", "Étincelles").unwrap();
    pc.reopen();
    assert_eq!(pc.library.tag_box_checked(&id).unwrap(), Some(false));

    pc.library.check_tag_box(&id, true, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(files(&pc.phone), ["Phare.md"]);
    assert_eq!(read(&pc.phone, "Phare.md"), "Une idée\n\n#ecriture");
    assert_eq!(pc.library.tag_box_checked(&id).unwrap(), Some(true));

    pc.library.check_tag_box(&id, false, pc.now).unwrap();
    pc.sync_later();
    assert_eq!(read(&pc.phone, "Phare.md"), "Une idée");
    // Le texte retiré reste récupérable.
    let history = pc.library.history(&id).unwrap();
    assert_eq!(history[0].text, "Une idée\n\n#ecriture");

    assert_eq!(pc.library.set_tag_box("1", ""), Err(Error::InvalidTag));
    pc.library.set_tag_box("", "").unwrap();
    assert_eq!(pc.library.tag_box_checked(&id).unwrap(), None);
}
