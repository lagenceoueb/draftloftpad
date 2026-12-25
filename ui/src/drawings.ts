/** Personnages de l'interface. Tous décoratifs : le texte voisin dit déjà tout. */
import ampoule from "../drawings/ampoule.svg";
import balance from "../drawings/balance.svg";
import bouteille from "../drawings/bouteille-mer.svg";
import carnet from "../drawings/carnet.svg";
import crayon from "../drawings/crayon.svg";
import dossier from "../drawings/dossier.svg";
import enveloppe from "../drawings/enveloppe.svg";
import livre from "../drawings/livre.svg";
import machine from "../drawings/machine-ecrire.svg";
import plume from "../drawings/plume.svg";
import prise from "../drawings/prise.svg";
import smartphone from "../drawings/smartphone.svg";
import { PHONE_FOLDER, type Filter } from "./api";
import { el } from "./dom";

export { crayon, enveloppe, machine, plume, prise };

/** Image à l'alternative vide : un lecteur d'écran l'ignore. */
export function drawing(src: string, size: number): HTMLImageElement {
  return el("img", {
    className: "drawing",
    src,
    alt: "",
    width: size,
    height: size,
    draggable: false,
  });
}

/** Personnage d'une rubrique du menu. */
export function drawingFor(filter: Filter): string {
  switch (filter.kind) {
    case "all":
      return carnet;
    case "conflicts":
      return balance;
    case "notSynced":
      return prise;
    case "archived":
      return dossier;
    case "trash":
      return bouteille;
    case "notebook":
      return livre;
    case "tag":
      return plume;
    case "folder":
      return filter.value === PHONE_FOLDER ? smartphone : ampoule;
  }
}
