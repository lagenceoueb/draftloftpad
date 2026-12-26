//! Erreurs renvoyées à l'interface, qui les traduit en phrases.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// Résultat d'une opération du cœur.
pub type Result<T> = std::result::Result<T, Error>;

/// Erreur identifiée par un code stable (`code` dans le JSON).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum Error {
    /// Lecture ou écriture impossible sur le disque.
    #[error("{path} : {message}")]
    Io {
        /// Fichier ou dossier concerné.
        path: PathBuf,
        /// Message du système.
        message: String,
    },
    /// Fichier de réglages illisible.
    #[error("réglages illisibles : {message}")]
    InvalidSettings {
        /// Détail technique.
        message: String,
    },
    /// Dossiers de l'ancien nom de l'application impossibles à reprendre.
    #[error("données de draftLoftPad non reprises : {message}")]
    FormerData {
        /// Message du système.
        message: String,
    },
    /// Aucune note ne porte cet identifiant.
    #[error("note introuvable")]
    NoteNotFound,
    /// Aucun dossier ne porte cet identifiant.
    #[error("dossier introuvable")]
    FolderNotFound,
    /// Le dossier existe dans les réglages mais pas sur le disque.
    #[error("dossier indisponible")]
    FolderUnavailable,
    /// Le sens choisi interdit d'écrire dans ce dossier.
    #[error("dossier en réception seule")]
    FolderReceiveOnly,
    /// Un dossier rattaché ne peut pas se trouver dans celui du téléphone.
    #[error("dossier déjà utilisé ou placé dans celui du téléphone")]
    FolderOverlap,
    /// Un dossier doit avoir un nom.
    #[error("nom de dossier vide")]
    EmptyFolderName,
    /// Le sous-dossier d'arrivée sort du dossier ou serait ignoré.
    #[error("sous-dossier d'arrivée refusé")]
    InvalidInbox,
    /// Obsidian ne lirait pas ce tag.
    #[error("tag refusé")]
    InvalidTag,
    /// Une note doit avoir un titre pour cette opération.
    #[error("titre vide")]
    EmptyTitle,
    /// Le fichier a changé depuis la dernière synchronisation.
    #[error("le fichier a changé entre-temps")]
    FileChanged,
    /// La note attend un choix entre deux textes.
    #[error("conflit à résoudre")]
    ConflictPending,
    /// La sauvegarde Quillpad est absente, abîmée ou trop grosse.
    #[error("sauvegarde illisible : {message}")]
    InvalidBackup {
        /// Détail technique.
        message: String,
    },
}

impl Error {
    pub(crate) fn io(path: &Path, source: &std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            message: source.to_string(),
        }
    }
}
