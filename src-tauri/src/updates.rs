//! Mises à jour : recherche, téléchargement vérifié, installation.
//!
//! Rien ne part sans un clic. La recherche lit un fichier publié avec les
//! versions sur GitHub, et la signature du paquet est vérifiée avec la clé
//! publique inscrite dans `tauri.conf.json`.

#![allow(clippy::needless_pass_by_value)] // Tauri impose de recevoir des valeurs.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt as _};

/// Attente maximale d'une réponse à la recherche.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// Durée maximale d'un téléchargement, connexion lente comprise.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_mins(15);

/// Version trouvée, puis son paquet une fois téléchargé.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<(Update, Vec<u8>)>>);

impl PendingUpdate {
    fn replace(&self, value: Option<(Update, Vec<u8>)>) -> Option<(Update, Vec<u8>)> {
        std::mem::replace(
            &mut *self.0.lock().unwrap_or_else(PoisonError::into_inner),
            value,
        )
    }
}

/// Version plus récente que celle-ci.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    version: String,
    notes: String,
    /// L'application sait-elle l'installer seule ? Sinon, l'interface ouvre
    /// la page de téléchargement.
    installable: bool,
}

/// Échec, identifié par un code comme les erreurs du cœur.
#[derive(Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum UpdateError {
    /// Aucune version publiée, ou réponse inattendue.
    NotPublished,
    /// Pas de réponse de GitHub.
    Unreachable,
    /// Paquet sans signature valable : rien n'est installé.
    NotTrusted,
    /// Installation refusée par le système.
    InstallFailed {
        /// Message du système.
        message: String,
    },
}

impl From<UpdaterError> for UpdateError {
    fn from(error: UpdaterError) -> Self {
        match error {
            UpdaterError::ReleaseNotFound
            | UpdaterError::TargetNotFound(_)
            | UpdaterError::TargetsNotFound(_) => Self::NotPublished,
            UpdaterError::Reqwest(_) | UpdaterError::Network(_) => Self::Unreachable,
            UpdaterError::Minisign(_)
            | UpdaterError::MissingSignedVersion
            | UpdaterError::SignedVersionMismatch { .. }
            | UpdaterError::Base64(_)
            | UpdaterError::SignatureUtf8(_) => Self::NotTrusted,
            other => Self::InstallFailed {
                message: other.to_string(),
            },
        }
    }
}

/// Demande à GitHub la dernière version publiée.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<AvailableUpdate>, UpdateError> {
    Ok(find(&app).await?.map(|update| AvailableUpdate {
        // Sous Linux, le paquet s'installe avec les droits d'administrateur :
        // l'application ne les demande pas.
        installable: !cfg!(target_os = "linux"),
        notes: update.body.clone().unwrap_or_default(),
        version: update.version,
    }))
}

/// Télécharge la version acceptée et vérifie sa signature.
#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
    version: String,
) -> Result<(), UpdateError> {
    // L'accord porte sur cette version, pas sur une autre parue depuis.
    let mut update = find(&app)
        .await?
        .filter(|update| update.version == version)
        .ok_or(UpdateError::NotPublished)?;
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let bytes = update.download(|_, _| {}, || {}).await?;
    pending.replace(Some((update, bytes)));
    Ok(())
}

/// Installe le paquet téléchargé, puis relance l'application.
#[tauri::command(async)]
pub fn install_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<(), UpdateError> {
    let (update, bytes) = pending.replace(None).ok_or(UpdateError::NotPublished)?;
    // Sous Windows, l'installeur ferme et relance lui-même l'application.
    update.install(bytes)?;
    app.restart()
}

async fn find(app: &AppHandle) -> Result<Option<Update>, UpdateError> {
    let updater = app.updater_builder().timeout(CHECK_TIMEOUT).build()?;
    Ok(updater.check().await?)
}
