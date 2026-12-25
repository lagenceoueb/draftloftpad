/** Types et appels vers le programme Rust. Les noms suivent `commands.rs`. */
import { invoke } from "@tauri-apps/api/core";

export const PHONE_FOLDER = "telephone";

export type Direction = "both" | "folderToApp" | "appToFolder";

export interface Folder {
  id: string;
  name: string;
  path: string;
  direction: Direction;
  ruleTags: string[];
  ruleNotebooks: string[];
  writeTags: boolean;
  inbox: string;
}

export type FolderInput = Omit<Folder, "id">;

export interface Settings {
  folders: Folder[];
  newNotesToPhone: boolean;
  /** Case montrée dans chaque note : écrit ce tag dans le texte. */
  tagBox: TagBox | null;
}

export interface TagBox {
  tag: string;
  /** Vue d'Obsidian où ces notes apparaissent, vide s'il n'y en a pas. */
  name: string;
}

export interface AppInfo {
  settings: Settings;
  dataDir: string;
  damaged: string[];
  version: string;
}

export interface Placement {
  folder: string;
  path: string;
}

export interface Link extends Placement {
  /** Empreinte du dernier texte commun, absente avant la première écriture. */
  base: string | null;
  direction: Direction | null;
  missingSince: number | null;
  released: boolean;
}

/** Couleurs de Quillpad 1.5.17. */
export type NoteColor =
  | "default"
  | "red"
  | "orange"
  | "yellow"
  | "green"
  | "teal"
  | "cyan"
  | "blue"
  | "purple"
  | "pink"
  | "brown"
  | "gray";

export interface Note {
  id: string;
  title: string;
  text: string;
  revision: number;
  tags: string[];
  notebook: string | null;
  color: NoteColor;
  pinned: boolean;
  archived: boolean;
  modifiedAt: number;
  syncEnabled: boolean;
  phonePending: boolean;
  localOnly: boolean;
  links: Link[];
  conflict: { source: Placement | null; otherText: string } | null;
  trashedAt: number | null;
}

export type Filter =
  | { kind: "all" | "conflicts" | "notSynced" | "archived" | "trash" }
  | { kind: "notebook" | "tag" | "folder"; value: string };

export interface NoteSummary {
  id: string;
  title: string;
  excerpt: string;
  tags: string[];
  notebook: string | null;
  color: NoteColor;
  pinned: boolean;
  modifiedAt: number;
  tasks: [done: number, total: number] | null;
  conflict: boolean;
  onPhone: boolean;
  sync: "synced" | "waiting" | "untitled" | "suspended" | "local" | "unshared";
}

export interface NavCount {
  name: string;
  count: number;
}

export interface Navigation {
  all: number;
  conflicts: number;
  notSynced: number;
  archived: number;
  trash: number;
  notebooks: NavCount[];
  tags: NavCount[];
  folders: NavCount[];
}

export interface HistoryEntry {
  replacedAt: number;
  text: string;
}

export type ConflictChoice = "current" | "other" | "both";

export type Notice =
  | { kind: "folderUnavailable"; folder: string }
  | { kind: "unreadable"; name: string }
  | { kind: "keptAfterDeletion"; title: string; folder: string }
  | { kind: "writeFailed"; title: string; message: string };

/** Règle d'un dossier, vue depuis une note. */
export interface FolderRule {
  folder: string;
  name: string;
  tag: string;
  /** Tag absent, dans le champ « Tags », ou écrit dans le texte. */
  state: "off" | "field" | "text";
}

/** Version plus récente que celle qui est installée. */
export interface AvailableUpdate {
  version: string;
  notes: string;
  /** Faux si l'application ne peut pas l'installer elle-même. */
  installable: boolean;
}

export interface SyncReport {
  created: number;
  received: number;
  sent: number;
  trashed: number;
  conflicts: number;
  suspended: { folder: string; folderName: string; titles: string[] }[];
  /** Notes qu'une règle sortirait du téléphone, en attente d'accord. */
  relocations: { folder: string; folderName: string; titles: string[] }[];
  notices: Notice[];
}

export interface ImportReport {
  created: number;
  completed: number;
  skippedDeleted: number;
  skippedAttachments: number;
  skippedReminders: number;
}

export const api = {
  info: () => invoke<AppInfo>("info"),
  navigation: () => invoke<Navigation>("navigation"),
  listNotes: (filter: Filter, search: string) =>
    invoke<NoteSummary[]>("list_notes", { filter, search }),
  getNote: (id: string) => invoke<Note>("get_note", { id }),
  createNote: (title: string, text: string) => invoke<string>("create_note", { title, text }),
  saveText: (id: string, text: string, revision: number) =>
    invoke<number>("save_text", { id, text, revision }),
  renameNote: (id: string, title: string, renamePhoneFile: boolean) =>
    invoke<null>("rename_note", { id, title, renamePhoneFile }),
  setTags: (id: string, tags: string[]) => invoke<null>("set_tags", { id, tags }),
  setNotebook: (id: string, notebook: string | null) =>
    invoke<null>("set_notebook", { id, notebook }),
  setColor: (id: string, color: NoteColor) => invoke<null>("set_color", { id, color }),
  setPinned: (id: string, value: boolean) => invoke<null>("set_pinned", { id, value }),
  setArchived: (id: string, value: boolean) => invoke<null>("set_archived", { id, value }),
  setSyncEnabled: (id: string, value: boolean) => invoke<null>("set_sync_enabled", { id, value }),
  setLinkDirection: (id: string, folder: string, direction: Direction | null) =>
    invoke<null>("set_link_direction", { id, folder, direction }),
  attach: (id: string, folder: string) => invoke<null>("attach", { id, folder }),
  folderRules: (id: string) => invoke<FolderRule[]>("folder_rules", { id }),
  setFolderRule: (id: string, folder: string, value: boolean) =>
    invoke<null>("set_folder_rule", { id, folder, value }),
  tagBoxChecked: (id: string) => invoke<boolean | null>("tag_box_checked", { id }),
  checkTagBox: (id: string, value: boolean) => invoke<null>("check_tag_box", { id, value }),
  setTagBox: (tag: string, name: string) => invoke<null>("set_tag_box", { tag, name }),
  keepLocal: (id: string) => invoke<null>("keep_local", { id }),
  trash: (id: string) => invoke<null>("trash_note", { id }),
  restore: (id: string) => invoke<null>("restore_note", { id }),
  purge: (id: string) => invoke<null>("purge_note", { id }),
  resolveConflict: (id: string, choice: ConflictChoice) =>
    invoke<string | null>("resolve_conflict", { id, choice }),
  history: (id: string) => invoke<HistoryEntry[]>("history", { id }),
  restoreVersion: (id: string, replacedAt: number) =>
    invoke<null>("restore_version", { id, replacedAt }),
  sync: () => invoke<SyncReport>("sync"),
  confirmDeletions: (folder: string) => invoke<number>("confirm_deletions", { folder }),
  rejectDeletions: (folder: string) => invoke<number>("reject_deletions", { folder }),
  answerRelocations: (folder: string, accept: boolean) =>
    invoke<null>("answer_relocations", { folder, accept }),
  setPhoneFolder: (path: string, direction: Direction) =>
    invoke<null>("set_phone_folder", { path, direction }),
  setFolder: (input: FolderInput) => invoke<string>("set_folder", { input }),
  removeFolder: (id: string) => invoke<null>("remove_folder", { id }),
  setNewNotesToPhone: (value: boolean) => invoke<null>("set_new_notes_to_phone", { value }),
  closing: () => invoke<null>("closing"),
  checkUpdate: () => invoke<AvailableUpdate | null>("check_update"),
  downloadUpdate: (version: string) => invoke<null>("download_update", { version }),
  installUpdate: () => invoke<null>("install_update"),
  importBackup: (path: string) => invoke<ImportReport>("import_backup", { path }),
};
