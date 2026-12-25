//! Accès aux fichiers : lecture, écriture sans demi-fichier, parcours.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use tempfile::{Builder, NamedTempFile};
use walkdir::WalkDir;

use crate::error::{Error, Result};
use crate::model::Millis;
use crate::names::{is_note_file, nfc};

/// Fichiers d'un dossier : chemin normalisé vers chemin réel.
pub(crate) type Scan = BTreeMap<String, PathBuf>;

/// Écrit dans un fichier temporaire voisin, puis remplace l'original.
/// Une coupure de courant laisse l'ancien texte ou le nouveau, jamais un mélange.
pub(crate) fn write_atomic(path: &Path, content: &str) -> Result<()> {
    temporary(path, content)?
        .persist(path)
        .map(drop)
        .map_err(|e| Error::io(path, &e.error))
}

/// Comme [`write_atomic`], mais échoue si le fichier existe déjà.
pub(crate) fn create_atomic(path: &Path, content: &str) -> Result<()> {
    temporary(path, content)?
        .persist_noclobber(path)
        .map(drop)
        .map_err(|e| {
            if e.error.kind() == ErrorKind::AlreadyExists {
                Error::FileChanged
            } else {
                Error::io(path, &e.error)
            }
        })
}

fn temporary(path: &Path, content: &str) -> Result<NamedTempFile> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| Error::io(parent, &e))?;
    let mut builder = Builder::new();
    // Le point initial cache le fichier à Quillpad et à Obsidian.
    builder.prefix(".draftloftpad-").suffix(".tmp");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        // Par défaut, un fichier temporaire n'est lisible que par son auteur.
        // On garde les droits du fichier remplacé, ou ceux d'un fichier courant.
        let permissions = fs::metadata(path).map_or_else(
            |_| fs::Permissions::from_mode(0o644),
            |metadata| metadata.permissions(),
        );
        builder.permissions(permissions);
    }
    let mut file = builder
        .tempfile_in(parent)
        .map_err(|e| Error::io(parent, &e))?;
    file.write_all(content.as_bytes())
        .and_then(|()| file.as_file().sync_all())
        .map_err(|e| Error::io(path, &e))?;
    Ok(file)
}

/// Lit un fichier texte. Renvoie `None` s'il n'existe pas.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(path, &e)),
    }
}

/// Supprime un fichier. Un fichier déjà absent n'est pas une erreur.
pub(crate) fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(Error::io(path, &e)),
        _ => Ok(()),
    }
}

/// Date de modification du fichier, si le système la donne.
pub(crate) fn modified_at(path: &Path) -> Option<Millis> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let elapsed = modified.duration_since(UNIX_EPOCH).ok()?;
    Millis::try_from(elapsed.as_millis()).ok()
}

/// Liste les notes d'un dossier, sans les fichiers ni dossiers cachés.
///
/// `max_depth` vaut 2 pour le téléphone, qui lit la racine et un niveau de
/// sous-dossiers. `excluded` contient les autres dossiers suivis.
pub(crate) fn scan(root: &Path, max_depth: usize, excluded: &[PathBuf]) -> Result<Scan> {
    let mut found = Scan::new();
    let walker = WalkDir::new(root)
        .min_depth(1)
        .max_depth(max_depth)
        .into_iter()
        .filter_entry(|entry| {
            let hidden = entry.depth() > 0 && entry.file_name().to_string_lossy().starts_with('.');
            !hidden && !excluded.iter().any(|path| path == entry.path())
        });
    for entry in walker {
        // Une erreur de lecture ne doit pas passer pour des fichiers disparus.
        let entry = entry.map_err(|e| Error::Io {
            path: e.path().unwrap_or(root).to_path_buf(),
            message: e.to_string(),
        })?;
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(root) else {
            continue;
        };
        let Some(key) = relative_key(relative) else {
            continue;
        };
        if is_note_file(&key) {
            found.insert(key, entry.into_path());
        }
    }
    Ok(found)
}

/// Chemin relatif avec des `/` et des accents composés.
pub(crate) fn relative_key(relative: &Path) -> Option<String> {
    let parts: Option<Vec<String>> = relative
        .components()
        .map(|part| match part {
            Component::Normal(name) => name.to_str().map(nfc),
            _ => None,
        })
        .collect();
    parts.map(|parts| parts.join("/"))
}

/// Un chemin venu d'un fichier partagé reste-t-il dans son dossier ?
pub(crate) fn is_safe_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}
