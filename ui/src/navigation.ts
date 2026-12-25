/** Menu : vues, carnets, tags et dossiers. */
import { PHONE_FOLDER, type Filter, type Folder, type NavCount, type Navigation } from "./api";
import { el } from "./dom";
import { drawing, drawingFor } from "./drawings";

export interface NavigationActions {
  open: (filter: Filter, label: string) => void;
  /** Une note a été déposée sur un carnet ou un dossier. */
  drop: (noteId: string, target: { kind: "notebook" | "folder"; value: string }) => void;
}

export const DRAG_TYPE = "application/x-draftloftpad-note";

function sameFilter(a: Filter, b: Filter): boolean {
  return a.kind === b.kind && ("value" in a ? a.value : "") === ("value" in b ? b.value : "");
}

export function renderNavigation(
  nav: Navigation,
  folders: readonly Folder[],
  current: Filter,
  actions: NavigationActions,
): HTMLElement[] {
  const item = (filter: Filter, label: string, count: number): HTMLLIElement => {
    const link = el(
      "button",
      {
        type: "button",
        attrs: { "aria-current": sameFilter(filter, current) ? "true" : null },
        onclick: () => {
          actions.open(filter, label);
        },
      },
      drawing(drawingFor(filter), 44),
      el("span", { className: "label" }, label),
      " ",
      el("span", { className: "count" }, String(count)),
    );
    if (filter.kind === "notebook" || filter.kind === "folder") {
      const { kind, value } = filter;
      link.addEventListener("dragover", (event) => {
        if (!event.dataTransfer?.types.includes(DRAG_TYPE)) return;
        event.preventDefault();
        link.classList.add("drop-target");
      });
      link.addEventListener("dragleave", () => {
        link.classList.remove("drop-target");
      });
      link.addEventListener("drop", (event) => {
        event.preventDefault();
        link.classList.remove("drop-target");
        const id = event.dataTransfer?.getData(DRAG_TYPE);
        if (id) actions.drop(id, { kind, value });
      });
    }
    return el("li", {}, link);
  };

  const group = (title: string, items: HTMLLIElement[]): HTMLElement[] =>
    items.length > 0 ? [el("h2", {}, title), el("ul", {}, ...items)] : [];
  const labels = (kind: "notebook" | "tag", counts: NavCount[]) =>
    counts.map(({ name, count }) => item({ kind, value: name }, name, count));

  return [
    el(
      "ul",
      {},
      item({ kind: "all" }, "Toutes les notes", nav.all),
      nav.conflicts > 0 && item({ kind: "conflicts" }, "À trancher", nav.conflicts),
      nav.notSynced > 0 && item({ kind: "notSynced" }, "Non synchronisées", nav.notSynced),
      item({ kind: "archived" }, "Archives", nav.archived),
      item({ kind: "trash" }, "Corbeille", nav.trash),
    ),
    ...group("Carnets", labels("notebook", nav.notebooks)),
    ...group("Tags", labels("tag", nav.tags)),
    ...group(
      "Dossiers",
      nav.folders.map(({ name, count }) => {
        const folder = folders.find(({ id }) => id === name);
        const label = name === PHONE_FOLDER ? "Téléphone" : (folder?.name ?? name);
        return item({ kind: "folder", value: name }, label, count);
      }),
    ),
  ];
}
