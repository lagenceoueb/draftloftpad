/** Création d'éléments HTML sans `innerHTML` : un texte reste du texte. */

type Child = Node | string | null | false;
type Props<T> = Partial<Omit<T, "dataset" | "style" | "children">> & {
  attrs?: Record<string, string | null>;
};

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props<HTMLElementTagNameMap[K]> = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  const { attrs, ...rest } = props;
  Object.assign(node, rest);
  for (const [name, value] of Object.entries(attrs ?? {})) {
    if (value !== null) node.setAttribute(name, value);
  }
  node.append(...children.filter((child) => child !== null && child !== false));
  return node;
}

export function button(label: string, onClick: () => void, className = ""): HTMLButtonElement {
  return el("button", { type: "button", className, onclick: onClick }, label);
}

/** Champ précédé de son étiquette. */
export function field(
  label: string,
  control: HTMLInputElement | HTMLSelectElement,
  hint?: string,
): HTMLElement {
  const hintId = `${control.id}-hint`;
  if (hint) control.setAttribute("aria-describedby", hintId);
  return el(
    "div",
    { className: "field" },
    el("label", { htmlFor: control.id }, label),
    control,
    hint ? el("p", { id: hintId, className: "hint" }, hint) : null,
  );
}

export function checkbox(
  id: string,
  label: string,
  checked: boolean,
  onChange?: (checked: boolean) => void,
): HTMLElement {
  const input = el("input", { type: "checkbox", id, checked });
  if (onChange) {
    input.addEventListener("change", () => {
      onChange(input.checked);
    });
  }
  return el("div", { className: "check" }, input, el("label", { htmlFor: id }, label));
}

export function select<T extends string>(
  id: string,
  options: readonly (readonly [value: T, label: string])[],
  value: T,
): HTMLSelectElement {
  const node = el(
    "select",
    { id },
    ...options.map(([key, label]) => el("option", { value: key }, label)),
  );
  node.value = value;
  return node;
}

export function byId(id: string): HTMLElement {
  const node = document.getElementById(id);
  if (!node) throw new Error(`Élément #${id} absent de index.html`);
  return node;
}

/** Tags saisis dans un champ, séparés par des virgules. */
export function splitLabels(value: string): string[] {
  return value
    .split(",")
    .map((label) => label.trim())
    .filter(Boolean);
}

/** Ouvre une boîte de dialogue, détruite à sa fermeture. */
export function openDialog(title: string, ...content: Child[]): HTMLDialogElement {
  const dialog = el(
    "dialog",
    { attrs: { "aria-labelledby": "dialog-title" } },
    el("h2", { id: "dialog-title" }, title),
    ...content,
  );
  dialog.addEventListener("close", () => {
    dialog.remove();
  });
  document.body.append(dialog);
  dialog.showModal();
  return dialog;
}

/** Propose des actions et renvoie celle qui est choisie, ou `null`. */
export function ask<T extends string>(
  title: string,
  text: string,
  choices: readonly (readonly [value: T, label: string])[],
): Promise<T | null> {
  return new Promise((resolve) => {
    let answer: T | null = null;
    const actions = el("div", { className: "actions" });
    const dialog = openDialog(title, el("p", {}, text), actions);
    for (const [value, label] of choices) {
      actions.append(
        button(label, () => {
          answer = value;
          dialog.close();
        }),
      );
    }
    actions.append(
      button("Annuler", () => {
        dialog.close();
      }),
    );
    dialog.addEventListener("close", () => {
      resolve(answer);
    });
  });
}

/** Échap ferme le nom d'un picto, sans quitter le bouton. Il revient au passage suivant. */
export function dismissibleTips(root: HTMLElement): void {
  const pictos = [...root.querySelectorAll<HTMLElement>(".picto")];
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    for (const picto of pictos) picto.classList.add("tip-closed");
  });
  for (const picto of pictos) {
    for (const type of ["pointerenter", "focus"]) {
      picto.addEventListener(type, () => {
        picto.classList.remove("tip-closed");
      });
    }
  }
}

let pointerReleased: Promise<void> = Promise.resolve();

document.addEventListener(
  "pointerdown",
  () => {
    pointerReleased = new Promise((resolve) => {
      const release = () => {
        // Le clic suit le relâchement : on le laisse passer d'abord.
        window.setTimeout(resolve);
      };
      document.addEventListener("pointerup", release, { once: true, capture: true });
      document.addEventListener("pointercancel", release, { once: true, capture: true });
    });
  },
  { capture: true },
);

/**
 * Attend la fin du clic en cours. Quitter un champ l'enregistre et redessine
 * la page : sans cette attente, le bouton visé disparaîtrait sous le pointeur.
 */
export function clickFinished(): Promise<void> {
  return pointerReleased;
}
