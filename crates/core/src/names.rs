//! Titres, noms de fichiers et identifiants.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// Titre donné aux notes sans titre dans les noms de fichiers.
const UNTITLED: &str = "Sans titre";
/// Android et la plupart des systèmes limitent un nom à 255 octets.
const MAX_STEM_BYTES: usize = 200;
/// Noms réservés par Windows, quelle que soit l'extension.
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Compose les accents : `e` suivi d'un accent devient `é`.
///
/// macOS et Windows ne les codent pas de la même façon.
pub(crate) fn nfc(value: &str) -> String {
    value.nfc().collect()
}

/// Nom de fichier, sans extension, valable sous Windows, macOS et Android.
pub(crate) fn file_stem(title: &str) -> String {
    let replaced: String = nfc(title)
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let mut stem = truncate(replaced.trim(), MAX_STEM_BYTES)
        .trim_end_matches(['.', ' '])
        .to_owned();
    if stem.starts_with('.') {
        // Un nom commençant par un point serait caché, donc ignoré par Quillpad.
        stem.replace_range(..1, "_");
    }
    if stem.is_empty() {
        UNTITLED.clone_into(&mut stem);
    }
    if is_reserved(&stem) {
        stem.push('_');
    }
    stem
}

fn truncate(value: &str, max_bytes: usize) -> &str {
    let mut end = value.len().min(max_bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

fn is_reserved(stem: &str) -> bool {
    let first = stem.split('.').next().unwrap_or(stem).trim().to_uppercase();
    let numbered = (first.starts_with("COM") || first.starts_with("LPT"))
        && first.len() == 4
        && first.ends_with(|c: char| c.is_ascii_digit());
    numbered || RESERVED.contains(&first.as_str())
}

/// Premier nom libre : `Titre.md`, puis `Titre (2).md`, etc.
pub(crate) fn unique_file_name(title: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let stem = file_stem(title);
    let first = format!("{stem}.md");
    if !is_taken(&first) {
        return first;
    }
    (2..=u32::MAX)
        .map(|n| format!("{stem} ({n}).md"))
        .find(|name| !is_taken(name))
        .unwrap_or(first)
}

/// Titre lu dans un chemin : le nom du fichier sans `.md` ni `.txt`.
pub(crate) fn title_from_path(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md")
        .or_else(|| name.strip_suffix(".txt"))
        .unwrap_or(name)
        .to_owned()
}

/// Quillpad ne lit que ces deux extensions, en minuscules.
#[allow(clippy::case_sensitive_file_extension_comparisons)] // Même règle que Quillpad.
pub(crate) fn is_note_file(path: &str) -> bool {
    path.ends_with(".md") || path.ends_with(".txt")
}

/// Clé de comparaison : Windows et macOS confondent majuscules et minuscules.
pub(crate) fn path_key(path: &str) -> String {
    nfc(path).to_lowercase()
}

/// Identifiant tiré d'un texte. Deux ordinateurs qui découvrent le même
/// fichier lui donnent ainsi le même identifiant sans se consulter.
pub(crate) fn derive_id(seed: &str) -> String {
    Sha256::digest(seed.as_bytes()).iter().take(16).fold(
        String::with_capacity(32),
        |mut id, byte| {
            let _ = write!(id, "{byte:02x}");
            id
        },
    )
}

/// Identifiant de dossier tiré de son nom.
pub(crate) fn folder_id(name: &str) -> String {
    path_key(name.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_accents_and_apostrophes() {
        assert_eq!(file_stem("L’été à Sète"), "L’été à Sète");
    }

    #[test]
    fn composes_decomposed_accents() {
        assert_eq!(file_stem("e\u{301}te\u{301}"), "été");
    }

    #[test]
    fn replaces_characters_refused_by_windows() {
        assert_eq!(file_stem("Qui ? Quoi : a/b"), "Qui _ Quoi _ a_b");
    }

    #[test]
    fn never_escapes_the_folder_nor_hides_the_file() {
        assert_eq!(file_stem("../secret"), "_._secret");
        assert_eq!(file_stem(".."), UNTITLED);
        assert_eq!(file_stem("  "), UNTITLED);
    }

    #[test]
    fn avoids_reserved_windows_names() {
        assert_eq!(file_stem("con"), "con_");
        assert_eq!(file_stem("COM1.test"), "COM1.test_");
        assert_eq!(file_stem("Concert"), "Concert");
    }

    #[test]
    fn cuts_long_titles_between_characters() {
        let stem = file_stem(&"é".repeat(300));
        assert!(stem.len() <= MAX_STEM_BYTES);
        assert!(stem.chars().all(|c| c == 'é'));
    }

    #[test]
    fn finds_a_free_name() {
        let taken = ["Idée.md", "Idée (2).md"];
        assert_eq!(
            unique_file_name("Idée", |name| taken.contains(&name)),
            "Idée (3).md"
        );
    }

    #[test]
    fn reads_the_title_like_quillpad() {
        assert_eq!(title_from_path("Sous/Une note.md"), "Une note");
        assert_eq!(title_from_path("v1.5.txt"), "v1.5");
    }
}
