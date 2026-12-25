//! Application de bureau draftLoftPad.
//!
//! Ce programme ouvre la fenêtre et relaie les demandes de l'interface au
//! cœur (`draftloftpad-core`). Aucune règle métier ne se trouve ici.

// Sous Windows, n'ouvre pas de console derrière la fenêtre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod closing;
mod commands;
mod updates;

use std::path::PathBuf;
use std::process::ExitCode;

use tauri::Manager as _;

use commands::AppState;

/// Variable qui déplace le dossier de données, par exemple sur une clé USB.
const DATA_DIR_VARIABLE: &str = "DRAFTLOFTPAD_DATA";

fn main() -> ExitCode {
    let result = tauri::Builder::default()
        // Deux instances écriraient dans les mêmes fichiers.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::PendingUpdate::default())
        .manage(closing::Closing::default())
        .on_window_event(closing::watch)
        .setup(|app| {
            let data_dir = match std::env::var_os(DATA_DIR_VARIABLE) {
                Some(path) => std::path::absolute(PathBuf::from(path))?,
                None => app.path().app_data_dir()?,
            };
            app.manage(AppState::new(data_dir));
            Ok(())
        })
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!());
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("draftLoftPad n'a pas pu démarrer : {error}");
            ExitCode::FAILURE
        }
    }
}
