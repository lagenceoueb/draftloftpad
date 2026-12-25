/** Licences du code et des dessins, lisibles sans connexion. */
import { button, el, openDialog } from "./dom";

export async function openLicences(): Promise<void> {
  // Chargé à la demande : le texte pèse plus que le reste de la fenêtre.
  const { default: gpl } = await import("../../LICENSE?raw");
  // Le bouton passe avant le texte : il reçoit le focus, et la lecture commence en haut.
  const dialog = openDialog(
    "Licences",
    el(
      "p",
      {},
      "Dessins : Jm Silone, sous licence Creative Commons BY-SA 4.0. Texte de cette licence : creativecommons.org/licenses/by-sa/4.0/deed.fr",
    ),
    el(
      "p",
      {},
      "Code : L’Agence Oueb, sous licence GNU GPL, version 3 ou ultérieure. Le texte officiel, en anglais, est ci-dessous.",
    ),
    button("Fermer", () => {
      dialog.close();
    }),
    el("pre", { className: "licence", lang: "en" }, gpl),
  );
}
