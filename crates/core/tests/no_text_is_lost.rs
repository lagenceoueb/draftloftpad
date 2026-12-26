//! Des centaines d'actions tirées au sort, puis une seule question : chaque
//! texte saisi existe-t-il encore quelque part ?

#![allow(clippy::unwrap_used, clippy::too_many_lines)] // Un test qui échoue doit paniquer.

mod common;

use std::collections::BTreeSet;
use std::fs;

use common::{Computer, LATER, files};
use quillnotepad_core::{ConflictChoice, Filter, FolderInput, PHONE_FOLDER};

/// Générateur pseudo-aléatoire simple : même graine, même déroulé.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % sides as u64).unwrap()
    }

    fn pick<T: Clone>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.roll(items.len())].clone())
    }
}

/// Tous les textes présents : notes, conflits, anciennes versions, fichiers.
fn everything(pc: &Computer) -> BTreeSet<String> {
    let mut texts = BTreeSet::new();
    let live = pc.library.list(&Filter::All, "");
    let trash = pc.library.list(&Filter::Trash, "");
    for summary in live.iter().chain(&trash) {
        let note = pc.library.note(&summary.id).unwrap();
        texts.insert(note.text.clone());
        texts.extend(note.conflict.iter().map(|c| c.other_text.clone()));
        texts.extend(
            pc.library
                .history(&summary.id)
                .unwrap()
                .into_iter()
                .map(|h| h.text),
        );
    }
    for dir in [&pc.phone, &pc.vault] {
        texts.extend(
            files(dir)
                .iter()
                .map(|name| fs::read_to_string(dir.join(name)).unwrap()),
        );
    }
    texts
}

fn remember(current: &mut Vec<(String, String)>, place: String, text: &str) {
    current.retain(|(other, _)| *other != place);
    current.push((place, text.to_owned()));
}

fn play(seed: u64) {
    let mut dice = Dice(seed * 2 + 1);
    let mut pc = Computer::new();
    let folder = pc.add_vault(FolderInput {
        rule_tags: vec!["roman".into()],
        ..FolderInput::default()
    });
    pc.library
        .answer_relocations(&folder, true, pc.now)
        .unwrap();
    // Textes que personne n'a remplacés ni effacés en les ayant sous les yeux.
    let mut current: Vec<(String, String)> = Vec::new();
    let mut serial = 0;

    for step in 0..60 {
        let ids: Vec<String> = pc
            .library
            .list(&Filter::All, "")
            .into_iter()
            .map(|n| n.id)
            .collect();
        serial += 1;
        let fresh = format!("graine {seed}, texte {serial}");
        match dice.roll(13) {
            0 => {
                let title = format!("Note {serial}");
                let id = pc.library.create_note(&title, &fresh, pc.now).unwrap();
                remember(&mut current, id, &fresh);
            }
            1 => {
                let name = format!("Téléphone {serial}.md");
                fs::write(pc.phone.join(&name), &fresh).unwrap();
                remember(&mut current, format!("fichier {name}"), &fresh);
            }
            2 | 3 => {
                if let Some(id) = dice.pick(&ids) {
                    pc.edit(&id, &fresh);
                    remember(&mut current, id, &fresh);
                }
            }
            4 | 5 => {
                let dir = [&pc.phone, &pc.vault][dice.roll(2)].clone();
                if let Some(name) = dice.pick(&files(&dir)) {
                    // Un auteur part du texte qu'il a sous les yeux : on
                    // synchronise d'abord, sinon il écrase lui-même le fichier.
                    pc.sync();
                    if dir.join(&name).exists() {
                        let old = fs::read_to_string(dir.join(&name)).unwrap();
                        fs::write(dir.join(&name), &fresh).unwrap();
                        current.retain(|(_, text)| *text != old);
                        current.push((format!("fichier {name}"), fresh));
                    }
                }
            }
            6 => {
                if let Some(id) = dice.pick(&ids) {
                    pc.library.trash(&id, pc.now).unwrap();
                }
            }
            7 => {
                if let Some(id) = dice.pick(&ids) {
                    let target = [folder.as_str(), PHONE_FOLDER][dice.roll(2)];
                    // Refusé si le fichier a changé : c'est le but.
                    let _ = pc.library.attach(&id, target, pc.now);
                }
            }
            8 => {
                if let Some(id) = dice.pick(&ids) {
                    let title = format!("Titre {serial}");
                    let phone_too = dice.roll(2) == 0;
                    pc.library
                        .rename_note(&id, &title, phone_too, pc.now)
                        .unwrap();
                }
            }
            9 => {
                if let Some(id) = dice.pick(&ids) {
                    let value = dice.roll(2) == 0;
                    pc.library
                        .set_folder_rule(&id, &folder, value, pc.now)
                        .unwrap();
                }
            }
            10 => {
                if let Some(id) = dice.pick(&ids) {
                    let _ = pc.library.keep_local(&id, pc.now);
                }
            }
            11 => {
                if let Some(id) = dice.pick(&ids) {
                    let choice = [
                        ConflictChoice::Current,
                        ConflictChoice::Other,
                        ConflictChoice::Both,
                    ][dice.roll(3)];
                    pc.library.resolve_conflict(&id, choice, pc.now).unwrap();
                }
            }
            _ => {
                // Effacement hors de l'application, après synchronisation.
                pc.sync();
                if let Some(name) = dice.pick(&files(&pc.phone)) {
                    let old = fs::read_to_string(pc.phone.join(&name)).unwrap();
                    fs::remove_file(pc.phone.join(name)).unwrap();
                    current.retain(|(_, text)| *text != old);
                }
            }
        }
        if dice.roll(3) == 0 {
            pc.now += LATER;
        }
        if dice.roll(2) == 0 {
            pc.sync();
        }
        if dice.roll(10) == 0 {
            pc.reopen();
        }
        let present = everything(&pc);
        for (place, text) in &current {
            assert!(
                present.contains(text),
                "graine {seed}, étape {step} : « {text} » ({place}) a disparu"
            );
        }
    }

    // Une fois au calme, plus rien ne bouge.
    for _ in 0..3 {
        pc.sync_later();
    }
    let report = pc.sync();
    assert_eq!(
        (report.created, report.received, report.sent, report.trashed),
        (0, 0, 0, 0),
        "graine {seed} : {report:?}"
    );

    // Une note, un fichier : jamais deux copies du même texte.
    if report.conflicts == 0 {
        let mut known = BTreeSet::new();
        for dir in [&pc.phone, &pc.vault] {
            for name in files(dir) {
                let text = fs::read_to_string(dir.join(&name)).unwrap();
                assert!(known.insert(text), "graine {seed} : {name} en double");
            }
        }
        for summary in pc.library.list(&Filter::All, "") {
            let note = pc.library.note(&summary.id).unwrap();
            assert!(note.links.len() <= 1, "graine {seed} : {note:?}");
        }
    }
}

// Quatre tests, que cargo lance en même temps sur plusieurs cœurs.
#[test]
fn random_actions_never_lose_a_text_1() {
    (0..50).for_each(play);
}

#[test]
fn random_actions_never_lose_a_text_2() {
    (50..100).for_each(play);
}

#[test]
fn random_actions_never_lose_a_text_3() {
    (100..150).for_each(play);
}

#[test]
fn random_actions_never_lose_a_text_4() {
    (150..200).for_each(play);
}
