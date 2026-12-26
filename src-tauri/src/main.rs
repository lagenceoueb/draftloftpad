//! Application de bureau QuillNotePad.
//!
//! Ce programme ouvre la fenêtre et relaie les demandes de l'interface au
//! cœur (`quillnotepad-core`). Aucune règle métier ne se trouve ici.

// Sous Windows, n'ouvre pas de console derrière la fenêtre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod closing;
mod commands;
mod updates;

use std::path::PathBuf;
use std::process::ExitCode;

use quillnotepad_core::{AppDirs, FORMER_IDENTIFIER, adopt_former_dirs};
use tauri::plugin::TauriPlugin;
use tauri::{Manager as _, Wry};

use commands::AppState;

/// Variable qui déplace le dossier de données, par exemple sur une clé USB.
const DATA_DIR_VARIABLE: &str = "QUILLNOTEPAD_DATA";

/// Choisit le dossier de données et reprend celui de l'ancien nom.
///
/// C'est un module, car Tauri prépare les modules avant la fenêtre, et la
/// fonction `setup` après elle. Or la fenêtre crée des dossiers.
fn open_data_dir() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("donnees")
        .setup(|app, _| {
            if let Some(path) = std::env::var_os(DATA_DIR_VARIABLE) {
                let data_dir = std::path::absolute(PathBuf::from(path))?;
                app.manage(AppState::new(data_dir, None));
                return Ok(());
            }
            let data = app.path().app_data_dir()?;
            let web = app.path().app_local_data_dir()?;
            let adopted = adopt_former_dirs(
                AppDirs {
                    data: &data.with_file_name(FORMER_IDENTIFIER),
                    web: &web.with_file_name(FORMER_IDENTIFIER),
                },
                AppDirs {
                    data: &data,
                    web: &web,
                },
            );
            app.manage(AppState::new(data, adopted.err()));
            Ok(())
        })
        .build()
}

fn main() -> ExitCode {
    let result = tauri::Builder::default()
        // Deux instances écriraient dans les mêmes fichiers.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(open_data_dir())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::PendingUpdate::default())
        .manage(closing::Closing::default())
        .on_window_event(closing::watch)
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!());
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("QuillNotePad n'a pas pu démarrer : {error}");
            ExitCode::FAILURE
        }
    }
}
