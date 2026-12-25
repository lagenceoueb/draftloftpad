/** Couleurs de fond d'une note : celles de Quillpad, dans le même ordre. */
import palette from "../pictos/couleur.svg";
import type { NoteColor } from "./api";
import { button, el, openDialog } from "./dom";
import { drawing } from "./drawings";

const COLORS: readonly (readonly [NoteColor, string])[] = [
  ["default", "Par défaut"],
  ["red", "Rouge"],
  ["orange", "Orange"],
  ["yellow", "Jaune"],
  ["green", "Vert"],
  ["teal", "Sarcelle"],
  ["cyan", "Cyan"],
  ["blue", "Bleu"],
  ["purple", "Violet"],
  ["pink", "Rose"],
  ["brown", "Brun"],
  ["gray", "Gris"],
];

/** Propose les couleurs. Le choix s'applique aussitôt, la fenêtre reste ouverte. */
export function chooseColor(current: NoteColor, choose: (color: NoteColor) => void): void {
  const choices = COLORS.map(([color, label]) => {
    const input = el("input", {
      id: `color-${color}`,
      type: "radio",
      name: "note-color",
      value: color,
      checked: color === current,
    });
    input.addEventListener("change", () => {
      choose(color);
    });
    return el(
      "label",
      { className: "swatch", htmlFor: input.id, attrs: { "data-color": color } },
      input,
      label,
    );
  });
  const dialog = openDialog(
    "Couleur de la note",
    el(
      "fieldset",
      { className: "swatches" },
      el("legend", { className: "visually-hidden" }, "Couleur de fond"),
      ...choices,
    ),
    el(
      "p",
      { className: "hint" },
      "La couleur est partagée entre vos ordinateurs. Quillpad ne la voit pas sur le téléphone.",
    ),
    button("Fermer", () => {
      dialog.close();
    }),
  );
}

/**
 * Bouton posé sur une note de la liste : il ouvre les douze couleurs sur place.
 * Échap, un clic ailleurs ou un choix les referme.
 */
export function colorPicker(
  title: string,
  current: NoteColor,
  choose: (color: NoteColor) => void,
): HTMLElement {
  const root = el("div", { className: "picker" });
  const toggle = el(
    "button",
    {
      type: "button",
      className: "picker-toggle",
      title: "Changer la couleur",
      attrs: { "aria-expanded": "false" },
    },
    drawing(palette, 20),
    el("span", { className: "visually-hidden" }, `Couleur de « ${title} »`),
  );
  let panel: HTMLElement | null = null;

  const leave = (target: EventTarget | null) => {
    if (target instanceof Node && !root.contains(target)) close();
  };
  const outside = (event: Event) => {
    leave(event.target);
  };
  const close = () => {
    panel?.remove();
    panel = null;
    toggle.setAttribute("aria-expanded", "false");
    document.removeEventListener("pointerdown", outside);
  };
  const open = () => {
    // Le nom s'écrit aussi en toutes lettres : la teinte seule ne suffit pas à tout le monde.
    const name = el("p", { attrs: { "aria-hidden": "true" } });
    const choices = COLORS.map(([color, label]) => {
      const choice = el(
        "button",
        {
          type: "button",
          attrs: { "data-color": color, "aria-pressed": String(color === current) },
          onclick: () => {
            toggle.focus();
            close();
            if (color !== current) choose(color);
          },
        },
        el("span", { className: "visually-hidden" }, label),
      );
      for (const type of ["pointerenter", "focus"]) {
        choice.addEventListener(type, () => {
          name.textContent = label;
        });
      }
      return choice;
    });
    panel = el(
      "div",
      { className: "picker-panel", attrs: { role: "group", "aria-label": "Couleur de fond" } },
      ...choices,
      name,
    );
    root.append(panel);
    toggle.setAttribute("aria-expanded", "true");
    document.addEventListener("pointerdown", outside);
    choices.find((choice) => choice.getAttribute("aria-pressed") === "true")?.focus();
  };

  toggle.addEventListener("click", () => {
    if (panel) close();
    else open();
  });
  root.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !panel) return;
    event.stopPropagation();
    toggle.focus();
    close();
  });
  root.addEventListener("focusout", (event) => {
    leave(event.relatedTarget);
  });
  root.prepend(toggle);
  return root;
}
