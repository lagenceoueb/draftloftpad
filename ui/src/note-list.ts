/** Liste des notes de la vue ouverte. */
import type { Filter, Folder, NoteColor, NoteSummary } from "./api";
import { colorPicker } from "./colors";
import { el } from "./dom";
import { crayon, drawing } from "./drawings";
import { formatDate } from "./messages";
import { DRAG_TYPE } from "./navigation";
import { excerptTasks } from "./tasks";

/** Dit quel dossier a été lu : une liste vide vient souvent d’un mauvais choix. */
function noNotesMessage(phone: Folder | undefined): string {
  if (!phone) {
    return "Aucune note pour l’instant. Créez-en une, ou choisissez le dossier de Quillpad dans les réglages.";
  }
  if (phone.direction === "appToFolder") {
    return `Aucune note pour l’instant. Le dossier « ${phone.path} » reçoit vos notes, sans être lu : son sens se change dans les réglages.`;
  }
  return `Aucune note trouvée dans « ${phone.path} ». L’application y lit les fichiers .md et .txt, à la racine et dans un niveau de sous-dossiers. Vérifiez que vos notes s’y trouvent, puis synchronisez.`;
}

function emptyMessage(filter: Filter, search: string, phone: Folder | undefined): string {
  if (search.trim()) return "Aucune note ne contient tous ces mots. Essayez avec moins de mots.";
  switch (filter.kind) {
    case "all":
      return noNotesMessage(phone);
    case "archived":
      return "Aucune note archivée. Archivez une note pour la sortir de la liste sans l’effacer.";
    case "trash":
      return "La corbeille est vide. Les notes effacées ici ou sur le téléphone y arrivent.";
    case "conflicts":
      return "Aucun conflit. Une note modifiée à deux endroits à la fois apparaîtra ici.";
    case "notSynced":
      return "Toutes les notes sont à jour dans vos dossiers.";
    case "folder":
      return "Aucune note dans ce dossier. Ouvrez une note, puis « Synchronisation », pour la déplacer ici.";
    default:
      return "Aucune note ici.";
  }
}

const SYNC_STATES: Record<Exclude<NoteSummary["sync"], "synced">, string> = {
  waiting: "pas encore écrite dans tous ses dossiers",
  untitled: "à titrer pour être synchronisée",
  suspended: "synchronisation suspendue",
  local: "seulement ici",
  unshared: "dans aucun dossier",
};

function details(note: NoteSummary): string {
  return [
    formatDate(note.modifiedAt),
    note.conflict && "deux versions à trancher",
    note.pinned && "épinglée",
    note.tasks && `${note.tasks[0]} sur ${note.tasks[1]} faites`,
    note.sync === "synced" ? note.onPhone && "sur le téléphone" : SYNC_STATES[note.sync],
  ]
    .filter(Boolean)
    .join(" · ");
}

/** Début de la note. Pour une liste, les premières tâches avec leur case. */
function excerpt(note: NoteSummary): HTMLElement | null {
  if (!note.excerpt) return null;
  if (note.tasks === null) return el("span", { className: "excerpt" }, note.excerpt);
  return el(
    "span",
    { className: "excerpt" },
    ...excerptTasks(note.excerpt).map((task) =>
      el(
        "span",
        { className: "task" },
        el("span", { attrs: { "aria-hidden": "true" } }, task.done ? "☑ " : "☐ "),
        task.text,
        " ",
      ),
    ),
  );
}

export function renderNoteList(
  notes: readonly NoteSummary[],
  view: {
    filter: Filter;
    search: string;
    currentId: string | null;
    phone: Folder | undefined;
  },
  open: (id: string) => void,
  setColor: (id: string, color: NoteColor) => void,
): HTMLElement {
  if (notes.length === 0) {
    return el(
      "div",
      { className: "empty" },
      drawing(crayon, 96),
      el("p", {}, emptyMessage(view.filter, view.search, view.phone)),
    );
  }
  return el(
    "ul",
    {},
    ...notes.map((note) => {
      const item = el(
        "button",
        {
          type: "button",
          draggable: view.filter.kind !== "trash",
          attrs: {
            "data-note": note.id,
            "aria-current": note.id === view.currentId ? "true" : null,
          },
          onclick: () => {
            open(note.id);
          },
        },
        el("strong", {}, note.title || "Sans titre"),
        excerpt(note),
        el("span", { className: "details" }, details(note)),
      );
      item.addEventListener("dragstart", (event) => {
        event.dataTransfer?.setData(DRAG_TYPE, note.id);
      });
      const picker =
        view.filter.kind !== "trash" &&
        colorPicker(note.title || "Sans titre", note.color, (color) => {
          setColor(note.id, color);
        });
      return el("li", { attrs: { "data-color": note.color } }, item, picker);
    }),
  );
}
