//! Reprise des données de draftLoftPad, premier nom de l'application.
//!
//! Le nom de l'application fixe celui de ses dossiers. Ceux de l'ancien nom
//! sont renommés au premier lancement. Rien n'est copié ni fusionné : si les
//! nouveaux dossiers existent déjà, les anciens restent tels quels.

use std::fs;
use std::path::Path;

use crate::error::{Error, Result};

/// Identifiant de l'application sous son ancien nom.
pub const FORMER_IDENTIFIER: &str = "tech.lagenceoueb.draftloftpad";
/// Ancien dossier caché des fiches partagées.
pub(crate) const FORMER_SHARED_DIR: &str = ".draftloftpad";

/// Dossiers où le système range les données d'une application.
#[derive(Debug, Clone, Copy)]
pub struct AppDirs<'a> {
    /// Notes et réglages.
    pub data: &'a Path,
    /// Données de la page web : thème et affichage choisis. Sous Linux et
    /// macOS, c'est le même dossier que `data`.
    pub web: &'a Path,
}

/// Donne aux dossiers de l'ancien nom leur nouveau nom.
///
/// À appeler avant d'ouvrir la fenêtre, qui crée le dossier `web`.
pub fn adopt_former_dirs(former: AppDirs<'_>, current: AppDirs<'_>) -> Result<()> {
    if current.data.exists() || !former.data.is_dir() {
        return Ok(());
    }
    // Sous Windows, ce dossier est verrouillé tant que l'ancienne version
    // tourne. Il passe donc en premier : s'il résiste, les notes ne bougent
    // pas, et l'ancienne version ne se retrouve pas sans elles.
    if former.web != former.data && former.web.is_dir() {
        if current.web.is_dir() {
            // Reste d'un lancement où la reprise a échoué, sans aucune note.
            fs::remove_dir_all(current.web).map_err(|e| failed(&e))?;
        }
        rename(former.web, current.web)?;
    }
    rename(former.data, current.data)
}

/// Comme [`adopt_former_dirs`], pour un seul dossier.
pub(crate) fn adopt_former_dir(former: &Path, current: &Path) -> Result<()> {
    if current.exists() || !former.is_dir() {
        return Ok(());
    }
    rename(former, current)
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to).map_err(|e| failed(&e))
}

fn failed(source: &std::io::Error) -> Error {
    Error::FormerData {
        message: source.to_string(),
    }
}
