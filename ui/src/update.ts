/** Recherche et installation d'une nouvelle version, seulement sur demande. */
import { openUrl } from "@tauri-apps/plugin-opener";

import { api } from "./api";
import { button, el, openDialog } from "./dom";
import { errorMessage } from "./messages";

const DOWNLOADS = "https://github.com/lagenceoueb/quillnotepad/releases/latest";

/** `save` enregistre la saisie en cours. L'installation ferme l'application. */
export function openUpdate(version: string, save: () => Promise<void>): void {
  const status = el("p", { attrs: { role: "status" } });
  const notes = el("div");
  const actions = el("div", { className: "actions" });
  let installing = false;
  const close = button("Fermer", () => {
    dialog.close();
  });

  const attempt = async (step: () => Promise<void>): Promise<void> => {
    try {
      await step();
    } catch (error) {
      installing = false;
      close.disabled = false;
      status.textContent = errorMessage(error);
    }
  };

  const install = async (next: string): Promise<void> => {
    installing = true;
    close.disabled = true;
    actions.replaceChildren(close);
    status.textContent = `Téléchargement de la version ${next}...`;
    await api.downloadUpdate(next);
    status.textContent = "Enregistrement de vos notes...";
    await save();
    status.textContent = `Installation de la version ${next}. QuillNotePad va se fermer, puis se rouvrir.`;
    await api.installUpdate();
  };

  const search = async (): Promise<void> => {
    const update = await api.checkUpdate();
    if (!update) {
      status.textContent = "Vous avez la dernière version.";
      return;
    }
    status.textContent = `La version ${update.version} est disponible.`;
    if (update.notes) {
      notes.replaceChildren(
        el("h3", {}, "Nouveautés"),
        el("p", { className: "release-notes" }, update.notes),
      );
    }
    actions.prepend(
      update.installable
        ? button(
            `Installer la version ${update.version}`,
            () => void attempt(() => install(update.version)),
            "primary",
          )
        : button("Ouvrir la page de téléchargement", () => void openUrl(DOWNLOADS), "primary"),
    );
  };

  const start = button(
    "Rechercher une mise à jour",
    () => {
      start.remove();
      status.textContent = "Recherche en cours...";
      // Le bouton disparaît : le focus reste dans la fenêtre.
      close.focus();
      void attempt(search);
    },
    "primary",
  );
  actions.append(start, close);

  const dialog = openDialog(
    "Mise à jour",
    el("p", {}, `Version installée : ${version}.`),
    el(
      "p",
      { className: "hint" },
      "La recherche interroge GitHub, qui voit votre adresse IP. Vos notes ne sont pas envoyées.",
    ),
    status,
    notes,
    actions,
  );
  dialog.addEventListener("cancel", (event) => {
    if (installing) event.preventDefault();
  });
}
