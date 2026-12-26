//! Commandes appelées par l'interface.
//!
//! Chacune s'exécute hors du fil de la fenêtre (`async`), qui reste fluide
//! pendant une synchronisation.

#![allow(clippy::needless_pass_by_value)] // Tauri impose de recevoir des valeurs.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use quillnotepad_core::{
    ConflictChoice, Direction, Error, Filter, FolderInput, FolderRule, HistoryEntry, ImportReport,
    Library, Millis, Navigation, Note, NoteColor, NoteId, NoteSummary, PHONE_FOLDER, Result,
    Settings, SyncReport,
};
use serde::Serialize;
use tauri::ipc::Invoke;
use tauri::{AppHandle, State};

use crate::{closing, updates};

/// Bibliothèque ouverte à la première demande : une erreur d'ouverture
/// arrive ainsi jusqu'à l'interface, qui peut l'expliquer.
pub struct AppState {
    data_dir: PathBuf,
    /// Pourquoi les données de l'ancien nom n'ont pas été reprises. Ouvrir une
    /// bibliothèque vide à leur place les ferait oublier.
    not_adopted: Option<Error>,
    library: Mutex<Option<Library>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf, not_adopted: Option<Error>) -> Self {
        Self {
            data_dir,
            not_adopted,
            library: Mutex::new(None),
        }
    }

    fn with<T>(&self, action: impl FnOnce(&mut Library) -> Result<T>) -> Result<T> {
        if let Some(error) = &self.not_adopted {
            return Err(error.clone());
        }
        // Les écritures sont atomiques : après une panique, on relit le disque.
        let mut guard: MutexGuard<'_, Option<Library>> =
            self.library
                .lock()
                .unwrap_or_else(|poisoned: PoisonError<_>| {
                    let mut guard = poisoned.into_inner();
                    *guard = None;
                    self.library.clear_poison();
                    guard
                });
        let library = match &mut *guard {
            Some(library) => library,
            empty => empty.insert(Library::open(&self.data_dir)?),
        };
        action(library)
    }
}

/// Informations affichées dans les réglages.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    settings: Settings,
    data_dir: PathBuf,
    damaged: Vec<PathBuf>,
    version: String,
}

fn now() -> Millis {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| Millis::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        info,
        navigation,
        list_notes,
        get_note,
        create_note,
        save_text,
        rename_note,
        set_tags,
        set_notebook,
        set_color,
        set_pinned,
        set_archived,
        set_sync_enabled,
        set_link_direction,
        attach,
        folder_rules,
        set_folder_rule,
        tag_box_checked,
        check_tag_box,
        keep_local,
        trash_note,
        restore_note,
        purge_note,
        resolve_conflict,
        history,
        restore_version,
        sync,
        confirm_deletions,
        reject_deletions,
        answer_relocations,
        set_phone_folder,
        set_folder,
        remove_folder,
        set_new_notes_to_phone,
        set_tag_box,
        import_backup,
        closing::closing,
        updates::check_update,
        updates::download_update,
        updates::install_update,
    ]
}

#[tauri::command(async)]
fn info(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo> {
    state.with(|library| {
        Ok(AppInfo {
            settings: library.settings().clone(),
            data_dir: state.data_dir.clone(),
            damaged: library.damaged().to_vec(),
            version: app.package_info().version.to_string(),
        })
    })
}

#[tauri::command(async)]
fn navigation(state: State<'_, AppState>) -> Result<Navigation> {
    state.with(|library| Ok(library.navigation()))
}

#[tauri::command(async)]
fn list_notes(
    state: State<'_, AppState>,
    filter: Filter,
    search: &str,
) -> Result<Vec<NoteSummary>> {
    state.with(|library| Ok(library.list(&filter, search)))
}

#[tauri::command(async)]
fn get_note(state: State<'_, AppState>, id: &str) -> Result<Note> {
    state.with(|library| library.note(id).cloned())
}

#[tauri::command(async)]
fn create_note(state: State<'_, AppState>, title: &str, text: &str) -> Result<NoteId> {
    state.with(|library| library.create_note(title, text, now()))
}

#[tauri::command(async)]
fn save_text(state: State<'_, AppState>, id: &str, text: &str, revision: u64) -> Result<u64> {
    state.with(|library| library.save_text(id, text, revision, now()))
}

#[tauri::command(async)]
fn rename_note(
    state: State<'_, AppState>,
    id: &str,
    title: &str,
    rename_phone_file: bool,
) -> Result<()> {
    state.with(|library| library.rename_note(id, title, rename_phone_file, now()))
}

#[tauri::command(async)]
fn set_tags(state: State<'_, AppState>, id: &str, tags: Vec<String>) -> Result<()> {
    state.with(|library| library.set_tags(id, tags, now()))
}

#[tauri::command(async)]
fn set_notebook(state: State<'_, AppState>, id: &str, notebook: Option<&str>) -> Result<()> {
    state.with(|library| library.set_notebook(id, notebook, now()))
}

#[tauri::command(async)]
fn set_color(state: State<'_, AppState>, id: &str, color: NoteColor) -> Result<()> {
    state.with(|library| library.set_color(id, color, now()))
}

#[tauri::command(async)]
fn set_pinned(state: State<'_, AppState>, id: &str, value: bool) -> Result<()> {
    state.with(|library| library.set_pinned(id, value, now()))
}

#[tauri::command(async)]
fn set_archived(state: State<'_, AppState>, id: &str, value: bool) -> Result<()> {
    state.with(|library| library.set_archived(id, value, now()))
}

#[tauri::command(async)]
fn set_sync_enabled(state: State<'_, AppState>, id: &str, value: bool) -> Result<()> {
    state.with(|library| library.set_sync_enabled(id, value, now()))
}

#[tauri::command(async)]
fn set_link_direction(
    state: State<'_, AppState>,
    id: &str,
    folder: &str,
    direction: Option<Direction>,
) -> Result<()> {
    state.with(|library| library.set_link_direction(id, folder, direction))
}

#[tauri::command(async)]
fn attach(state: State<'_, AppState>, id: &str, folder: &str) -> Result<()> {
    state.with(|library| library.attach(id, folder, now()))
}

#[tauri::command(async)]
fn folder_rules(state: State<'_, AppState>, id: &str) -> Result<Vec<FolderRule>> {
    state.with(|library| library.folder_rules(id))
}

#[tauri::command(async)]
fn set_folder_rule(state: State<'_, AppState>, id: &str, folder: &str, value: bool) -> Result<()> {
    state.with(|library| library.set_folder_rule(id, folder, value, now()))
}

#[tauri::command(async)]
fn tag_box_checked(state: State<'_, AppState>, id: &str) -> Result<Option<bool>> {
    state.with(|library| library.tag_box_checked(id))
}

#[tauri::command(async)]
fn check_tag_box(state: State<'_, AppState>, id: &str, value: bool) -> Result<()> {
    state.with(|library| library.check_tag_box(id, value, now()))
}

#[tauri::command(async)]
fn keep_local(state: State<'_, AppState>, id: &str) -> Result<()> {
    state.with(|library| library.keep_local(id, now()))
}

#[tauri::command(async)]
fn trash_note(state: State<'_, AppState>, id: &str) -> Result<()> {
    state.with(|library| library.trash(id, now()))
}

#[tauri::command(async)]
fn restore_note(state: State<'_, AppState>, id: &str) -> Result<()> {
    state.with(|library| library.restore(id, now()))
}

#[tauri::command(async)]
fn purge_note(state: State<'_, AppState>, id: &str) -> Result<()> {
    state.with(|library| library.purge(id))
}

#[tauri::command(async)]
fn resolve_conflict(
    state: State<'_, AppState>,
    id: &str,
    choice: ConflictChoice,
) -> Result<Option<NoteId>> {
    state.with(|library| library.resolve_conflict(id, choice, now()))
}

#[tauri::command(async)]
fn history(state: State<'_, AppState>, id: &str) -> Result<Vec<HistoryEntry>> {
    state.with(|library| library.history(id))
}

#[tauri::command(async)]
fn restore_version(state: State<'_, AppState>, id: &str, replaced_at: Millis) -> Result<()> {
    state.with(|library| library.restore_version(id, replaced_at, now()))
}

#[tauri::command(async)]
fn sync(state: State<'_, AppState>) -> Result<SyncReport> {
    state.with(|library| library.sync(now()))
}

#[tauri::command(async)]
fn confirm_deletions(state: State<'_, AppState>, folder: &str) -> Result<usize> {
    state.with(|library| library.confirm_deletions(folder, now()))
}

#[tauri::command(async)]
fn reject_deletions(state: State<'_, AppState>, folder: &str) -> Result<usize> {
    state.with(|library| library.reject_deletions(folder))
}

#[tauri::command(async)]
fn answer_relocations(state: State<'_, AppState>, folder: &str, accept: bool) -> Result<()> {
    state.with(|library| library.answer_relocations(folder, accept, now()))
}

#[tauri::command(async)]
fn set_phone_folder(state: State<'_, AppState>, path: PathBuf, direction: Direction) -> Result<()> {
    state.with(|library| library.set_phone_folder(path, direction))
}

#[tauri::command(async)]
fn set_folder(state: State<'_, AppState>, input: FolderInput) -> Result<String> {
    state.with(|library| library.set_folder(input))
}

#[tauri::command(async)]
fn remove_folder(state: State<'_, AppState>, id: &str) -> Result<()> {
    if id == PHONE_FOLDER {
        return Err(Error::FolderNotFound);
    }
    state.with(|library| library.remove_folder(id))
}

#[tauri::command(async)]
fn set_new_notes_to_phone(state: State<'_, AppState>, value: bool) -> Result<()> {
    state.with(|library| library.set_new_notes_to_phone(value))
}

#[tauri::command(async)]
fn set_tag_box(state: State<'_, AppState>, tag: &str, name: &str) -> Result<()> {
    state.with(|library| library.set_tag_box(tag, name))
}

#[tauri::command(async)]
fn import_backup(state: State<'_, AppState>, path: PathBuf) -> Result<ImportReport> {
    state.with(|library| library.import_backup(&path, now()))
}
