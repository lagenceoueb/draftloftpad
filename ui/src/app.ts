/** Chef d'orchestre : relie les vues, l'éditeur et le programme Rust. */
import { openUrl } from "@tauri-apps/plugin-opener";

import {
  api,
  PHONE_FOLDER,
  type AppInfo,
  type Filter,
  type NavCount,
  type Note,
  type NoteColor,
  type SyncReport,
} from "./api";
import { ask, button, byId, clickFinished, dismissibleTips, el, openDialog } from "./dom";
import { enveloppe, prise } from "./drawings";
import { Editor } from "./editor";
import { errorMessage, formatDate, noticeMessage, plural, syncMessage } from "./messages";
import { renderNavigation } from "./navigation";
import { openLicences } from "./licences";
import { renderNoteList } from "./note-list";
import { openSettings } from "./settings";
import { openUpdate } from "./update";

const SAVE_DELAY = 800;
const SYNC_INTERVAL = 60_000;
const VIEW_KEY = "affichage";

const QUILLNOTE = "https://github.com/msoultanidis/quillnote";
const QUILLPAD = "https://github.com/quillpad/quillpad";

export class App {
  private filter: Filter = { kind: "all" };
  private filterLabel = "Toutes les notes";
  private search = "";
  private currentId: string | null = null;
  /** En grille, comme dans Quillpad, la note ouverte prend la place des autres. */
  private grid = localStorage.getItem(VIEW_KEY) !== "liste";
  private info: AppInfo | null = null;
  private knownTags: string[] = [];
  private saveTimer: number | undefined;
  /** Les appels passent un par un : une saisie n'en double pas une autre. */
  private queue: Promise<unknown> = Promise.resolve();
  /** Dernière note ouverte : le clavier y revient en sortant. */
  private lastId: string | null = null;
  private readonly editor = new Editor(byId("editor"), this.editorActions());

  async start(): Promise<void> {
    this.bindControls();
    await this.run(async () => {
      this.info = await api.info();
      await this.refresh();
      if (this.info.settings.folders.length === 0) this.status("Aucun dossier choisi.");
    });
    await this.sync(false);
    window.setInterval(() => {
      if (document.visibilityState === "visible") void this.sync(false);
    }, SYNC_INTERVAL);
    window.addEventListener("focus", () => void this.sync(false));
  }

  /** Enregistre tout ce qui est en cours de saisie, avant de quitter. */
  async close(): Promise<void> {
    await this.run(() => this.saveAll());
  }

  private async saveAll(): Promise<void> {
    await this.flush();
    const title = this.editor.pendingTitle();
    if (this.editor.note && title !== null) {
      await api.renameNote(this.editor.note.id, title, false);
    }
  }

  private bindControls(): void {
    const onClick = (id: string, action: () => void) => {
      byId(id).addEventListener("click", action);
    };
    dismissibleTips(document.body);
    onClick("new-note", () => void this.create(""));
    onClick("new-list", () => void this.create("- [ ] "));
    onClick("sync", () => void this.sync(true));
    onClick("settings", () => {
      this.openSettings();
    });
    onClick("licences", () => void openLicences());
    onClick("update", () => {
      if (this.info) openUpdate(this.info.version, () => this.saveAll());
    });
    for (const [id, url] of [
      ["quillnote", QUILLNOTE],
      ["quillpad", QUILLPAD],
    ] as const) {
      byId(id).addEventListener("click", (event) => {
        event.preventDefault();
        void openUrl(url);
      });
    }
    onClick("view", () => {
      this.grid = !this.grid;
      localStorage.setItem(VIEW_KEY, this.grid ? "grille" : "liste");
      this.applyView();
    });
    const search = byId("search") as HTMLInputElement;
    search.addEventListener("input", () => {
      this.search = search.value;
      void this.run(async () => {
        await this.leaveNote();
        await this.refreshList();
      });
    });
    const shortcuts = new Map([
      ["n", () => void this.create("")],
      [
        "f",
        () => {
          search.focus();
        },
      ],
      ["s", () => void this.sync(true)],
    ]);
    document.addEventListener("keydown", (event) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      if (document.querySelector("dialog[open]")) return;
      const action = shortcuts.get(event.key.toLowerCase());
      if (!action) return;
      event.preventDefault();
      action();
    });
  }

  /** Affiche un message. Une erreur se passe de personnage, le vide aussi. */
  private status(message: string, failed = false): void {
    byId("status").textContent = message;
    const image = byId("status-drawing") as HTMLImageElement;
    image.hidden = failed || message === "";
    image.src = this.info?.settings.folders.length === 0 ? prise : enveloppe;
  }

  /** Exécute une action à son tour et affiche son erreur éventuelle. */
  private run(action: () => Promise<void>): Promise<void> {
    const result = this.queue.then(action).catch((error: unknown) => {
      this.status(errorMessage(error), true);
    });
    this.queue = result;
    return result;
  }

  /** Agit sur la note ouverte, puis rafraîchit l'affichage. */
  private onNote(action: (note: Note) => Promise<unknown>, done = ""): void {
    const id = this.currentId;
    void this.run(async () => {
      await this.flush();
      const { note } = this.editor;
      if (!note) return;
      if (note.id !== id) return;
      await action(note);
      await this.refresh();
      this.status(done);
    });
  }

  private async flush(): Promise<void> {
    window.clearTimeout(this.saveTimer);
    const pending = this.editor.takePending();
    if (!pending) return;
    try {
      const revision = await api.saveText(pending.id, pending.text, pending.revision);
      this.editor.saved(pending.id, revision);
    } catch (error) {
      this.editor.failed(pending.id, pending.text);
      throw error;
    }
  }

  private async refresh(): Promise<void> {
    const nav = await api.navigation();
    this.knownTags = nav.tags.map(({ name }) => name);
    await clickFinished();
    const menu = byId("navigation");
    const inMenu = menu.contains(document.activeElement);
    menu.replaceChildren(
      ...renderNavigation(nav, this.info?.settings.folders ?? [], this.filter, {
        open: (filter, label) => {
          this.filter = filter;
          this.filterLabel = label;
          void this.run(async () => {
            await this.leaveNote();
            await this.refresh();
          });
        },
        drop: (id, target) => {
          this.drop(id, target);
        },
      }),
    );
    if (inMenu) menu.querySelector<HTMLElement>("[aria-current]")?.focus();
    await this.refreshList();
    await this.refreshNote(nav.notebooks);
  }

  private async refreshList(): Promise<void> {
    const notes = await api.listNotes(this.filter, this.search);
    await clickFinished();
    byId("notes-title").textContent = `${this.filterLabel} (${notes.length})`;
    // Sans note à atteindre, la zone elle-même prend le focus pour défiler au clavier.
    if (notes.length === 0) byId("notes").tabIndex = 0;
    else byId("notes").removeAttribute("tabindex");
    const list = byId("notes-list");
    const active = document.activeElement;
    const row = active && list.contains(active) ? active.closest("li") : null;
    const focused = row?.querySelector("[data-note]")?.getAttribute("data-note");
    const onPicker = Boolean(active?.closest(".picker"));
    list.replaceChildren(
      renderNoteList(
        notes,
        {
          filter: this.filter,
          search: this.search,
          currentId: this.currentId,
          phone: this.info?.settings.folders.find(({ id }) => id === PHONE_FOLDER),
        },
        (id) => {
          this.open(id);
        },
        (id, color) => {
          void this.run(async () => {
            await this.flush();
            await api.setColor(id, color);
            await this.refresh();
            this.status("Couleur enregistrée.");
          });
        },
      ),
    );
    if (!focused) return;
    const card = this.card(focused);
    const toggle = onPicker
      ? card?.parentElement?.querySelector<HTMLElement>("button.picker-toggle")
      : null;
    (toggle ?? card)?.focus();
  }

  private async refreshNote(notebooks: NavCount[]): Promise<void> {
    const id = this.currentId;
    const note = id === null ? null : await api.getNote(id);
    const rules = id === null ? [] : await api.folderRules(id);
    const checked = id === null ? null : await api.tagBoxChecked(id);
    const tagBox = this.info?.settings.tagBox;
    await clickFinished();
    this.editor.show(note, {
      folders: this.info?.settings.folders ?? [],
      notebooks: notebooks.map(({ name }) => name),
      rules,
      tagBox: tagBox && checked !== null ? { ...tagBox, checked } : null,
    });
    document.title = note ? `${note.title || "Sans titre"} | QuillNotePad` : "QuillNotePad";
    this.applyView();
  }

  /** Montre la grille ou la note, ou les deux côte à côte en liste. */
  private applyView(): void {
    const notes = byId("notes");
    const editor = byId("editor");
    const open = this.editor.note !== null;
    const focusLost = (part: HTMLElement) =>
      part.contains(document.activeElement) || document.activeElement === document.body;
    byId("content").dataset.view = this.grid ? "grid" : "list";
    byId("view").textContent = this.grid ? "Afficher en liste" : "Afficher en grille";
    const opening = this.grid && open && !notes.hidden && focusLost(notes);
    const closing = !open && notes.hidden && focusLost(editor);
    notes.hidden = this.grid && open;
    editor.hidden = this.grid && !open;
    if (opening) editor.focus();
    if (closing) {
      const card = this.lastId === null ? null : this.card(this.lastId);
      (card ?? byId("notes-title")).focus();
    }
    if (this.currentId !== null) this.lastId = this.currentId;
  }

  private card(id: string): HTMLElement | null {
    return byId("notes-list").querySelector<HTMLElement>(`[data-note="${CSS.escape(id)}"]`);
  }

  /** En grille, changer de vue ou chercher referme la note ouverte. */
  private async leaveNote(): Promise<void> {
    if (!this.grid || this.currentId === null) return;
    await this.flush();
    this.currentId = null;
    this.editor.show(null, { folders: [], notebooks: [], rules: [], tagBox: null });
    this.applyView();
    document.title = "QuillNotePad";
  }

  private open(id: string): void {
    void this.run(async () => {
      await this.flush();
      this.currentId = id;
      await this.refresh();
    });
  }

  private create(text: string): Promise<void> {
    return this.run(async () => {
      await this.flush();
      const id = await api.createNote("", text);
      const { filter } = this;
      if (filter.kind === "notebook") await api.setNotebook(id, filter.value);
      else if (filter.kind === "tag") await api.setTags(id, [filter.value]);
      else {
        this.filter = { kind: "all" };
        this.filterLabel = "Toutes les notes";
      }
      this.currentId = id;
      await this.refresh();
      this.editor.focusTitle();
      this.status("Note créée.");
    });
  }

  private drop(id: string, target: { kind: "notebook" | "folder"; value: string }): void {
    if (target.kind === "folder") {
      void this.move(id, target.value);
      return;
    }
    void this.run(async () => {
      await this.flush();
      await api.setNotebook(id, target.value);
      await this.refresh();
      this.status("Note rangée.");
    });
  }

  /** Une note a un seul fichier : la mettre dans un dossier l'enlève de l'autre. */
  private async move(id: string, folder: string): Promise<void> {
    const read: Note[] = [];
    await this.run(async () => {
      await this.flush();
      read.push(await api.getNote(id));
    });
    const [note] = read;
    const placed = note?.links.filter(({ released }) => !released) ?? [];
    if (!note || placed.some((link) => link.folder === folder)) return;
    if (placed.some((link) => link.folder === PHONE_FOLDER)) {
      const answer = await ask(
        `Déplacer « ${note.title || "Sans titre"} » hors du téléphone ?`,
        "Son fichier quitte le dossier du téléphone, où Quillpad mettra la note à la corbeille.",
        [["move", "Déplacer la note"]],
      );
      if (answer === null) return;
    }
    await this.run(async () => {
      await api.attach(id, folder);
      const report = await api.sync();
      await this.refresh();
      this.showReport(report);
      this.status("Note déplacée.");
    });
  }

  // ---- Synchronisation ---------------------------------------------------

  private async sync(announce: boolean): Promise<void> {
    await this.run(async () => {
      await this.flush();
      if (this.info?.settings.folders.length === 0) {
        if (announce) {
          this.status(
            "Aucun dossier à synchroniser. Choisissez celui de Quillpad dans les réglages.",
          );
        }
        return;
      }
      const report = await api.sync();
      await this.refresh();
      this.showReport(report);
      const changed =
        report.created + report.received + report.sent + report.trashed + report.conflicts > 0;
      if (announce || changed) this.status(syncMessage(report));
    });
  }

  private showReport(report: SyncReport): void {
    const answer =
      <T>(action: () => Promise<T>, done: (result: T) => string) =>
      () => {
        void this.run(async () => {
          const result = await action();
          this.showReport({ ...(await api.sync()) });
          await this.refresh();
          this.status(done(result));
        });
      };
    byId("notices").replaceChildren(
      ...report.suspended.map(({ folder, folderName, titles }) =>
        el(
          "section",
          { className: "notice", attrs: { role: "alert" } },
          el(
            "p",
            {},
            `${plural(titles.length, "fichier a disparu", "fichiers ont disparu")} d’un coup du dossier « ${folderName} ». Aucune note n’est effacée sans votre accord.`,
          ),
          el(
            "details",
            {},
            el("summary", {}, "Voir les notes"),
            el("ul", {}, ...titles.map((title) => el("li", {}, title || "Sans titre"))),
          ),
          el(
            "div",
            { className: "actions" },
            button(
              "Garder les notes et réécrire les fichiers",
              answer(
                () => api.rejectDeletions(folder),
                (count) => `${plural(count, "fichier réécrit", "fichiers réécrits")}.`,
              ),
            ),
            button(
              "Mettre les notes à la corbeille",
              answer(
                () => api.confirmDeletions(folder),
                (count) => `${plural(count, "note", "notes")} à la corbeille.`,
              ),
            ),
          ),
        ),
      ),
      ...report.relocations.map(({ folder, folderName, titles }) =>
        el(
          "section",
          { className: "notice", attrs: { role: "alert" } },
          el(
            "p",
            {},
            `${plural(titles.length, "note du téléphone suit", "notes du téléphone suivent")} la règle du dossier « ${folderName} ». Si vous acceptez, leur fichier ira dans ce dossier et Quillpad les mettra à la corbeille du téléphone. Les suivantes partiront sans nouvelle question.`,
          ),
          el(
            "details",
            {},
            el("summary", {}, "Voir les notes"),
            el("ul", {}, ...titles.map((title) => el("li", {}, title || "Sans titre"))),
          ),
          el(
            "div",
            { className: "actions" },
            button(
              `Déplacer vers « ${folderName} »`,
              answer(
                () => api.answerRelocations(folder, true),
                () => `Notes déplacées vers « ${folderName} ».`,
              ),
            ),
            button(
              "Laisser ces notes sur le téléphone",
              answer(
                () => api.answerRelocations(folder, false),
                () => "Notes laissées sur le téléphone.",
              ),
            ),
          ),
        ),
      ),
      ...report.notices.map((notice) => el("p", { className: "notice" }, noticeMessage(notice))),
    );
  }

  // ---- Note ouverte ------------------------------------------------------

  private editorActions() {
    return {
      back: () => {
        void this.run(async () => {
          await this.leaveNote();
          await this.refresh();
        });
      },
      edited: () => {
        window.clearTimeout(this.saveTimer);
        this.saveTimer = window.setTimeout(() => {
          void this.run(async () => {
            await this.flush();
            await this.refreshList();
          });
        }, SAVE_DELAY);
      },
      rename: (title: string) => {
        void this.rename(title);
      },
      setTags: (tags: string[]) => {
        this.onNote((note) => api.setTags(note.id, tags), "Tags enregistrés.");
      },
      setFolderRule: (folder: string, on: boolean) => {
        this.onNote(
          async (note) => {
            try {
              await api.setFolderRule(note.id, folder, on);
            } catch (error) {
              // La case revient à ce que dit la note.
              this.editor.invalidateRules();
              await this.refresh();
              throw error;
            }
            this.showReport(await api.sync());
          },
          on ? "Tag ajouté." : "Tag retiré.",
        );
      },
      checkTagBox: (on: boolean) => {
        this.onNote(
          async (note) => {
            try {
              await api.checkTagBox(note.id, on);
            } catch (error) {
              // La case revient à ce que dit le texte.
              this.editor.invalidateRules();
              await this.refresh();
              throw error;
            }
          },
          on ? "Tag écrit dans la note." : "Tag retiré de la note.",
        );
      },
      setNotebook: (notebook: string | null) => {
        this.onNote(
          (note) => api.setNotebook(note.id, notebook),
          notebook ? `Note rangée dans « ${notebook} ».` : "Note sortie du carnet.",
        );
      },
      setColor: (color: NoteColor) => {
        this.onNote((note) => api.setColor(note.id, color), "Couleur enregistrée.");
      },
      togglePinned: () => {
        this.onNote((note) => api.setPinned(note.id, !note.pinned));
      },
      toggleArchived: () => {
        this.onNote((note) => api.setArchived(note.id, !note.archived));
      },
      trash: () => {
        this.onNote(async (note) => {
          await api.trash(note.id);
          this.currentId = null;
        }, "Note mise à la corbeille. Ses fichiers seront supprimés à la prochaine synchronisation.");
      },
      restore: () => {
        this.onNote(async (note) => {
          await api.restore(note.id);
          // Tout de suite : suspendue avant l'envoi, la note resterait sans fichier.
          this.showReport(await api.sync());
        }, "Note restaurée.");
      },
      purge: () => {
        void this.purge();
      },
      showHistory: () => {
        this.onNote((note) => this.showHistory(note));
      },
      resolve: (choice: "current" | "other" | "both") => {
        this.onNote((note) => api.resolveConflict(note.id, choice), "Choix enregistré.");
      },
      setSyncEnabled: (value: boolean) => {
        this.onNote((note) => api.setSyncEnabled(note.id, value));
      },
      setDirection: (folder: string, direction: "both" | "folderToApp" | "appToFolder" | null) => {
        this.onNote((note) => api.setLinkDirection(note.id, folder, direction));
      },
      attach: (folder: string) => {
        if (this.currentId !== null) void this.move(this.currentId, folder);
      },
      keepLocal: () => {
        void this.keepLocal();
      },
    };
  }

  private async rename(title: string): Promise<void> {
    const { note } = this.editor;
    if (!note) return;
    let renamePhoneFile = false;
    const onPhone = note.links.some((link) => link.folder === PHONE_FOLDER && !link.released);
    if (onPhone && note.syncEnabled) {
      const answer = await ask(
        "Renommer aussi le fichier du téléphone ?",
        "Quillpad y verrait une nouvelle note, sans ses tags, son carnet ni ses rappels, et mettrait l’ancienne à la corbeille.",
        [
          ["here", "Renommer ici seulement"],
          ["everywhere", "Renommer partout"],
        ],
      );
      if (answer === null) {
        const input = byId("note-title") as HTMLInputElement;
        input.value = note.title;
        return;
      }
      renamePhoneFile = answer === "everywhere";
    }
    await this.run(async () => {
      await this.flush();
      await api.renameNote(note.id, title, renamePhoneFile);
      await this.refresh();
    });
  }

  private async keepLocal(): Promise<void> {
    const { note } = this.editor;
    if (!note) return;
    const files = note.links.filter((link) => !link.released);
    if (files.length > 0) {
      const names = files.map(({ folder, path }) => {
        const name = this.info?.settings.folders.find(({ id }) => id === folder)?.name ?? folder;
        return `« ${path} » (${folder === PHONE_FOLDER ? "Téléphone" : name})`;
      });
      const onPhone = files.some(({ folder }) => folder === PHONE_FOLDER);
      const answer = await ask(
        `Garder « ${note.title || "Sans titre"} » seulement dans QuillNotePad ?`,
        `La note reste ici. Seront supprimés : ${names.join(", ")}.${onPhone ? " Quillpad mettra sa note à la corbeille du téléphone." : ""} Vos autres ordinateurs la mettront à leur corbeille.`,
        [["keep", files.length > 1 ? "Supprimer les fichiers" : "Supprimer le fichier"]],
      );
      if (answer === null) return;
    }
    this.onNote((current) => api.keepLocal(current.id), "Note gardée seulement dans QuillNotePad.");
  }

  private async purge(): Promise<void> {
    const { note } = this.editor;
    if (!note) return;
    const title = note.title || "Sans titre";
    const answer = await ask(
      `Supprimer « ${title} » ?`,
      "Cette action est définitive : la note et ses anciennes versions seront effacées de cet ordinateur.",
      [["delete", "Supprimer la note"]],
    );
    if (answer === null) return;
    this.onNote(async () => {
      await api.purge(note.id);
      this.currentId = null;
    }, "Note supprimée.");
  }

  private async showHistory(note: Note): Promise<void> {
    const entries = await api.history(note.id);
    const dialog = openDialog(
      "Anciennes versions",
      el(
        "p",
        {},
        entries.length > 0
          ? "Textes remplacés depuis un fichier ou lors d’un choix entre deux versions, 20 au plus."
          : "Aucune ancienne version. L’application en garde une quand un fichier remplace votre texte.",
      ),
      ...entries.map((entry) =>
        el(
          "details",
          {},
          el("summary", {}, `Remplacée le ${formatDate(entry.replacedAt)}`),
          el("pre", {}, entry.text),
          button("Reprendre cette version", () => {
            dialog.close();
            this.onNote(
              (current) => api.restoreVersion(current.id, entry.replacedAt),
              "Version reprise.",
            );
          }),
        ),
      ),
      button("Fermer", () => {
        dialog.close();
      }),
    );
  }

  private openSettings(): void {
    if (!this.info) return;
    openSettings(this.info, {
      setPhoneFolder: async (path, direction) => {
        await api.setPhoneFolder(path, direction);
      },
      setFolder: async (input) => {
        await api.setFolder(input);
      },
      removeFolder: async (id) => {
        await api.removeFolder(id);
      },
      setNewNotesToPhone: async (value) => {
        await api.setNewNotesToPhone(value);
      },
      setTagBox: async (tag, name) => {
        await api.setTagBox(tag, name);
      },
      importBackup: (path) => api.importBackup(path),
      knownTags: () => this.knownTags,
      reload: async () => {
        const info = await api.info();
        this.info = info;
        void this.sync(true);
        return info;
      },
    });
  }
}
