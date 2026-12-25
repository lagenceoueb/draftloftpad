//! Fermeture de la fenêtre, même quand la page ne répond plus.
//!
//! La page enregistre la saisie, puis détruit la fenêtre. Si elle s'est
//! arrêtée, rien ne détruirait la fenêtre : le programme resterait ouvert, et
//! l'instance unique bloquerait le lancement suivant.

#![allow(clippy::needless_pass_by_value)] // Tauri impose de recevoir des valeurs.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use tauri::{Manager as _, State, Window, WindowEvent};

/// Temps laissé à la page pour dire qu'elle s'occupe de la fermeture.
const ANSWER_DELAY: Duration = Duration::from_secs(5);

/// La page a-t-elle répondu à la demande de fermeture ?
#[derive(Default)]
pub struct Closing(AtomicBool);

/// La page prend la fermeture en charge, aussi longue soit-elle.
#[tauri::command]
pub fn closing(state: State<'_, Closing>) {
    state.0.store(true, Ordering::Release);
}

/// Détruit la fenêtre si la page n'a rien répondu.
pub fn watch(window: &Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::CloseRequested { .. }) {
        return;
    }
    window.state::<Closing>().0.store(false, Ordering::Release);
    let window = window.clone();
    thread::spawn(move || {
        thread::sleep(ANSWER_DELAY);
        if !window.state::<Closing>().0.load(Ordering::Acquire) {
            let _ = window.destroy();
        }
    });
}
