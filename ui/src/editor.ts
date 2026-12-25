/** Éditeur : titre, texte ou liste de tâches, rangement et synchronisation. */
import { openUrl } from "@tauri-apps/plugin-opener";

import { PHONE_FOLDER, type ConflictChoice, type Direction, type Folder, type Note } from "./api";
import { button, checkbox, el, field, select, splitLabels } from "./dom";
import { crayon, drawing, machine, plume } from "./drawings";
import { renderMarkdown } from "./markdown";
import { DIRECTIONS, formatDate } from "./messages";
import { formatTasks, parseTasks, type Task } from "./tasks";

export interface EditorActions {
  /** Le texte a changé : à enregistrer bientôt. */
  edited: () => void;
  rename: (title: string) => void;
  setTags: (tags: string[]) => void;
  setNotebook: (notebook: string | null) => void;
  togglePinned: () => void;
  toggleArchived: () => void;
  trash: () => void;
  restore: () => void;
  purge: () => void;
  showHistory: () => void;
  resolve: (choice: ConflictChoice) => void;
  setSyncEnabled: (enabled: boolean) => void;
  setDirection: (folder: string, direction: Direction | null) => void;
  attach: (folder: string) => void;
  detach: (folder: string) => void;
  moveFromPhone: (folder: string) => void;
  keepLocal: () => void;
}

export interface EditorContext {
  folders: readonly Folder[];
  notebooks: readonly string[];
}

export class Editor {
  note: Note | null = null;
  private pendingText: string | null = null;
  private preview = false;
  private asText = false;
  private readonly keys = new Map<string, string>();

  constructor(
    private readonly root: HTMLElement,
    private readonly actions: EditorActions,
  ) {}

  /** Texte saisi et pas encore enregistré. */
  takePending(): { id: string; text: string; revision: number } | null {
    if (this.note === null || this.pendingText === null) return null;
    const pending = {
      id: this.note.id,
      text: this.pendingText,
      revision: this.note.revision,
    };
    this.note.text = this.pendingText;
    this.pendingText = null;
    return pending;
  }

  /** L'enregistrement a abouti : l'affichage reste tel quel. */
  saved(id: string, revision: number): void {
    if (this.note?.id !== id) return;
    this.note.revision = revision;
    this.keys.set("body", this.bodyKey(this.note));
  }

  /** L'enregistrement a échoué : le texte sera présenté de nouveau. */
  failed(id: string, text: string): void {
    if (this.note?.id === id) this.pendingText ??= text;
  }

  /** Titre affiché, s'il n'a pas encore été validé. */
  pendingTitle(): string | null {
    const input = this.root.querySelector<HTMLInputElement>("#note-title");
    const title = input?.value.trim();
    return title !== undefined && title !== this.note?.title ? title : null;
  }

  focusTitle(): void {
    this.root.querySelector<HTMLInputElement>("#note-title")?.focus();
  }

  show(note: Note | null, context: EditorContext): void {
    if (note?.id !== this.note?.id) {
      this.pendingText = null;
      this.preview = false;
      this.asText = false;
      this.keys.clear();
      this.root.replaceChildren();
    } else if (note && this.note && this.pendingText !== null) {
      // Une frappe a eu lieu pendant l'appel. L'ancien numéro de version est
      // gardé : si le texte a aussi changé ailleurs, le cœur verra le conflit.
      note = { ...note, text: this.note.text, revision: this.note.revision };
    }
    this.note = note;
    if (!note) {
      this.root.replaceChildren(
        el(
          "div",
          { className: "welcome" },
          el("div", { className: "scene" }, drawing(machine, 220), drawing(crayon, 130)),
          el("p", {}, "Choisissez une note dans la liste, ou créez-en une."),
        ),
      );
      this.keys.clear();
      return;
    }
    if (this.root.querySelector("[data-region]") === null) this.root.replaceChildren();
    const readOnly = note.trashedAt !== null;
    this.region("conflict", [note.conflict, note.text], () => this.conflict(note));
    this.region("head", [note.title, note.pinned, note.archived, readOnly], () => this.head(note));
    this.region("body", this.bodyKey(note), () => this.body(note));
    this.region("meta", [note.tags, note.notebook, context.notebooks, readOnly], () =>
      readOnly ? [] : this.meta(note, context),
    );
    this.region(
      "sync",
      [
        note.links,
        note.syncEnabled,
        note.phonePending,
        note.localOnly,
        !note.title,
        context.folders,
        readOnly,
      ],
      () => (readOnly ? [] : this.sync(note, context.folders)),
    );
  }

  /** Reconstruit une partie seulement si ses données ont changé. */
  private region(name: string, key: unknown, build: () => HTMLElement[]): void {
    const serialized = typeof key === "string" ? key : JSON.stringify(key);
    let node = this.root.querySelector<HTMLElement>(`[data-region="${name}"]`);
    if (node && this.keys.get(name) === serialized) return;
    this.keys.set(name, serialized);
    if (!node) {
      node = el("div", { attrs: { "data-region": name } });
      this.root.append(node);
    }
    const active = document.activeElement;
    const hadFocus = active !== null && node.contains(active);
    const focusedId = hadFocus ? active.id : "";
    const wasOpen = node.querySelector("details")?.open ?? false;
    node.replaceChildren(...build());
    const panel = node.querySelector("details");
    if (panel) panel.open = wasOpen;
    if (focusedId) document.getElementById(focusedId)?.focus();
    // Le bouton utilisé a disparu : le clavier repart du début de la note.
    if (hadFocus && document.activeElement === document.body) this.root.focus();
  }

  private bodyKey(note: Note): string {
    return JSON.stringify([note.revision, note.trashedAt, this.preview, this.asText]);
  }

  private redrawBody(focusId?: string): void {
    const { note } = this;
    if (!note) return;
    if (this.pendingText !== null) note.text = this.pendingText;
    this.region("body", this.bodyKey(note), () => this.body(note));
    if (focusId) document.getElementById(focusId)?.focus();
  }

  private edit(text: string): void {
    this.pendingText = text;
    this.actions.edited();
  }

  private head(note: Note): HTMLElement[] {
    const title = el("input", {
      id: "note-title",
      type: "text",
      value: note.title,
      maxLength: 200,
      autocomplete: "off",
      disabled: note.trashedAt !== null,
    });
    title.addEventListener("change", () => {
      this.actions.rename(title.value);
    });
    const { actions } = this;
    const buttons =
      note.trashedAt !== null
        ? [
            button("Restaurer", actions.restore, "primary"),
            button("Supprimer définitivement...", actions.purge),
          ]
        : [
            button(note.pinned ? "Désépingler" : "Épingler", actions.togglePinned),
            button(note.archived ? "Désarchiver" : "Archiver", actions.toggleArchived),
            button("Anciennes versions...", actions.showHistory),
            button("Mettre à la corbeille", actions.trash),
          ];
    return [
      el("h2", { className: "visually-hidden" }, note.title || "Sans titre"),
      el("div", { className: "note-head" }, field("Titre", title), drawing(plume, 88)),
      el("div", { className: "actions" }, ...buttons),
      note.trashedAt !== null
        ? el(
            "p",
            { className: "notice" },
            `À la corbeille depuis le ${formatDate(note.trashedAt)}.`,
          )
        : el("span", { hidden: true }),
    ];
  }

  private conflict(note: Note): HTMLElement[] {
    if (!note.conflict) return [];
    const { source, otherText } = note.conflict;
    const origin = source ? `du fichier « ${source.path} »` : "de votre saisie";
    return [
      el(
        "section",
        { className: "notice conflict", attrs: { "aria-labelledby": "conflict-title" } },
        el("h3", { id: "conflict-title" }, "Cette note existe en deux versions"),
        el(
          "p",
          {},
          "Elle a changé à deux endroits à la fois. Rien n’est écrasé tant que vous n’avez pas choisi.",
        ),
        el(
          "div",
          { className: "versions" },
          el("div", {}, el("h4", {}, "Version de l’application"), el("pre", {}, note.text)),
          el("div", {}, el("h4", {}, `Version ${origin}`), el("pre", {}, otherText)),
        ),
        el(
          "div",
          { className: "actions" },
          button("Garder la version de l’application", () => {
            this.actions.resolve("current");
          }),
          button("Garder l’autre version", () => {
            this.actions.resolve("other");
          }),
          button("Garder les deux", () => {
            this.actions.resolve("both");
          }),
        ),
      ),
    ];
  }

  private body(note: Note): HTMLElement[] {
    if (this.preview || note.trashedAt !== null) {
      const content = el(
        "div",
        { className: "preview", tabIndex: 0, attrs: { role: "region", "aria-label": "Aperçu" } },
        renderMarkdown(note.text),
      );
      content.addEventListener("click", (event) => {
        const link = event.target instanceof Element ? event.target.closest("a") : null;
        if (!link) return;
        // Un lien s'ouvre dans le navigateur, jamais dans l'application.
        event.preventDefault();
        if (/^(https?|mailto):/.test(link.href)) void openUrl(link.href);
      });
      return note.trashedAt !== null
        ? [content]
        : [this.modeButton("Modifier le texte", "preview", false), content];
    }

    const tasks = this.asText ? null : parseTasks(note.text);
    if (tasks)
      return [this.modeButton("Modifier comme du texte", "asText", true), this.tasks(tasks)];

    const area = el("textarea", { id: "note-text", value: note.text, spellcheck: true });
    area.addEventListener("input", () => {
      this.edit(area.value);
    });
    return [
      el(
        "div",
        { className: "actions" },
        this.modeButton("Afficher l’aperçu", "preview", true),
        this.asText && parseTasks(note.text)
          ? this.modeButton("Afficher les cases à cocher", "asText", false)
          : null,
      ),
      el("label", { htmlFor: "note-text" }, "Texte (Markdown)"),
      area,
    ];
  }

  private modeButton(label: string, mode: "preview" | "asText", value: boolean): HTMLElement {
    const node = button(label, () => {
      this[mode] = value;
      this.redrawBody(value || mode === "asText" ? "mode-switch" : "note-text");
    });
    node.id = "mode-switch";
    return node;
  }

  private tasks(tasks: Task[]): HTMLElement {
    const redraw = (focusIndex: number) => {
      const { note } = this;
      if (!note) return;
      const text = formatTasks(tasks);
      this.edit(text);
      note.text = text;
      list.replaceChildren(...rows());
      document.getElementById(`task-${focusIndex}`)?.focus();
    };
    const row = (task: Task, index: number): HTMLLIElement => {
      const done = el("input", {
        type: "checkbox",
        checked: task.done,
        attrs: { "aria-label": `Tâche ${index + 1} faite` },
      });
      done.addEventListener("change", () => {
        task.done = done.checked;
        this.edit(formatTasks(tasks));
      });
      const text = el("input", {
        id: `task-${index}`,
        type: "text",
        value: task.text,
        autocomplete: "off",
        attrs: { "aria-label": `Tâche ${index + 1}` },
      });
      text.addEventListener("input", () => {
        task.text = text.value;
        this.edit(formatTasks(tasks));
      });
      text.addEventListener("keydown", (event) => {
        if (event.key !== "Enter" || event.isComposing) return;
        event.preventDefault();
        tasks.splice(index + 1, 0, { text: "", done: false });
        redraw(index + 1);
      });
      const remove = button("Retirer", () => {
        tasks.splice(index, 1);
        // Une liste vide deviendrait un texte vide : on garde une ligne.
        if (tasks.length === 0) tasks.push({ text: "", done: false });
        redraw(Math.max(0, index - 1));
      });
      remove.setAttribute("aria-label", `Retirer la tâche ${index + 1}`);
      return el("li", {}, done, text, remove);
    };
    const rows = () => tasks.map(row);
    const list = el("ul", { className: "tasks" }, ...rows());
    return el(
      "div",
      {},
      list,
      button("Ajouter une tâche", () => {
        tasks.push({ text: "", done: false });
        redraw(tasks.length - 1);
      }),
    );
  }

  private meta(note: Note, context: EditorContext): HTMLElement[] {
    const notebook = el("input", {
      id: "note-notebook",
      type: "text",
      value: note.notebook ?? "",
      autocomplete: "off",
      attrs: { list: "notebook-names" },
    });
    notebook.addEventListener("change", () => {
      this.actions.setNotebook(notebook.value.trim() || null);
    });
    const tags = el("input", {
      id: "note-tags",
      type: "text",
      value: note.tags.join(", "),
      autocomplete: "off",
    });
    tags.addEventListener("change", () => {
      this.actions.setTags(splitLabels(tags.value));
    });
    return [
      el(
        "div",
        { className: "fields" },
        field("Carnet", notebook, "Un nouveau nom crée le carnet."),
        field(
          "Tags",
          tags,
          "Séparez-les par des virgules. Un #tag écrit dans le texte compte aussi.",
        ),
      ),
      el(
        "datalist",
        { id: "notebook-names" },
        ...context.notebooks.map((name) => el("option", { value: name })),
      ),
    ];
  }

  private sync(note: Note, folders: readonly Folder[]): HTMLElement[] {
    const links = note.links.filter((link) => !link.released);
    const nameOf = (id: string) =>
      id === PHONE_FOLDER ? "Téléphone" : (folders.find((f) => f.id === id)?.name ?? id);
    const onPhone = links.some((link) => link.folder === PHONE_FOLDER);
    const vaults = folders.filter((folder) => folder.id !== PHONE_FOLDER);
    const free = folders.filter((folder) => !links.some((link) => link.folder === folder.id));

    const rows = links.map((link) => {
      const name = nameOf(link.folder);
      const direction = select<Direction | "default">(
        `direction-${link.folder}`,
        [["default", "Comme le dossier"], ...DIRECTIONS],
        link.direction ?? "default",
      );
      direction.addEventListener("change", () => {
        const value = DIRECTIONS.find(([key]) => key === direction.value)?.[0] ?? null;
        this.actions.setDirection(link.folder, value);
      });
      const detach = button("Détacher", () => {
        this.actions.detach(link.folder);
      });
      detach.setAttribute("aria-label", `Détacher de ${name}`);
      return el(
        "li",
        {},
        field(`${name} : ${link.path}`, direction),
        link.folder === PHONE_FOLDER ? null : detach,
      );
    });

    const chooser = (
      id: string,
      label: string,
      hint: string,
      targets: readonly Folder[],
      action: string,
      run: (folder: string) => void,
    ): HTMLElement | null => {
      if (targets.length === 0) return null;
      const list = select(
        id,
        targets.map((folder) => [folder.id, nameOf(folder.id)] as const),
        targets[0]?.id ?? "",
      );
      return el(
        "div",
        { className: "chooser" },
        field(label, list, hint),
        button(action, () => {
          run(list.value);
        }),
      );
    };

    let state = "Cette note reste sur cet ordinateur.";
    if (note.localOnly) state = "Gardée seulement dans draftLoftPad.";
    else if (!note.syncEnabled) {
      state = links.some((link) => link.base !== null)
        ? "Synchronisation suspendue. draftLoftPad ne touche plus à ses fichiers."
        : "Synchronisation suspendue. Aucun fichier n’est encore écrit.";
    } else if (links.length > 0)
      state = `Liée à : ${links.map((l) => nameOf(l.folder)).join(", ")}.`;
    else if (note.phonePending && folders.some((folder) => folder.id === PHONE_FOLDER)) {
      state = note.title
        ? "Partira à la prochaine synchronisation, vers le dossier prévu pour ses tags ou son carnet, sinon vers le téléphone."
        : "Donnez-lui un titre pour la synchroniser.";
    }

    return [
      el(
        "details",
        {},
        el("summary", {}, `Synchronisation. ${state}`),
        note.localOnly
          ? null
          : checkbox(
              "note-sync",
              "Synchroniser cette note",
              note.syncEnabled,
              this.actions.setSyncEnabled,
            ),
        rows.length > 0 ? el("ul", { className: "links" }, ...rows) : null,
        chooser(
          "attach-to",
          "Rattacher à",
          "Une copie liée y sera tenue à jour.",
          free,
          "Rattacher",
          this.actions.attach,
        ),
        onPhone
          ? chooser(
              "move-to",
              "Déplacer hors du téléphone, vers",
              "Le fichier quitte le téléphone, où Quillpad met la note à la corbeille.",
              vaults,
              "Déplacer",
              this.actions.moveFromPhone,
            )
          : null,
        note.localOnly
          ? el(
              "p",
              {},
              "Elle n’est écrite dans aucun dossier partagé. Rattachez-la à un dossier pour la partager.",
            )
          : button("Garder seulement dans draftLoftPad", this.actions.keepLocal),
      ),
    ];
  }
}
