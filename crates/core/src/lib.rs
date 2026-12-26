//! Cœur de QuillNotePad : notes, synchronisation par fichiers et import Quillpad.
//!
//! Cette bibliothèque ne connaît ni Tauri ni l'interface. Elle se teste seule,
//! avec de vrais fichiers dans des dossiers temporaires.

mod error;
mod former;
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
pub use former::{AppDirs, FORMER_IDENTIFIER, adopt_former_dirs};
pub use import::ImportReport;
pub use library::{ConflictChoice, FolderInput, FolderRule, HistoryEntry, Library, RuleState};
pub use model::{
    AppliedRule, Conflict, Departure, Direction, Folder, Link, Millis, Note, NoteColor, NoteId,
    PHONE_FOLDER, Placement, Settings, TagBox,
};
pub use query::{Filter, NavCount, Navigation, NoteSummary, SyncState};
pub use sync::{Notice, Relocation, SuspendedDeletion, SyncReport};
