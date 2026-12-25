/** Couleurs de fond d'une note : celles de Quillpad, dans le même ordre. */
import type { NoteColor } from "./api";
import { button, el, openDialog } from "./dom";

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
