//! Cœur de draftLoftPad : notes, synchronisation par fichiers et import Quillpad.
//!
//! Cette bibliothèque ne connaît ni Tauri ni l'interface. Elle se teste seule,
//! avec de vrais fichiers dans des dossiers temporaires.

mod error;
mod fsio;
mod import;
mod library;
mod model;
mod names;
mod query;
mod shared;
mod storage;
mod sync;
mod text;

pub use error::{Error, Result};
pub use import::ImportReport;
pub use library::{ConflictChoice, FolderInput, HistoryEntry, Library};
pub use model::{
    Conflict, Direction, Folder, Link, Millis, Note, NoteId, PHONE_FOLDER, Placement, Settings,
};
pub use query::{Filter, NavCount, Navigation, NoteSummary, SyncState};
pub use sync::{Notice, SuspendedDeletion, SyncReport};
