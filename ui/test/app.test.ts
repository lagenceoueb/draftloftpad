// @vitest-environment-options { "url": "http://localhost" }
import { readFileSync } from "node:fs";

import axe from "axe-core";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { beforeEach, expect, it, vi } from "vitest";

import type { AvailableUpdate, FolderRule, Note, SyncReport } from "../src/api";

const note: Note = {
  id: "a",
  title: "Le phare",
  text: "Un gardien",
  revision: 1,
  tags: ["roman"],
  notebook: "Nouvelles",
  color: "default",
  pinned: false,
  archived: false,
  modifiedAt: 1_800_000_000_000,
  syncEnabled: true,
  phonePending: false,
  localOnly: false,
  links: [
    {
      base: "empreinte",
      folder: "telephone",
      path: "Le phare.md",
      direction: null,
      missingSince: null,
      released: false,
    },
  ],
  conflict: null,
  trashedAt: null,
};

const report: SyncReport = {
  created: 0,
  received: 0,
  sent: 0,
  trashed: 0,
  conflicts: 0,
  suspended: [],
  relocations: [],
  notices: [],
};

const folder = {
  direction: "both",
  ruleTags: [],
  ruleNotebooks: [],
  writeTags: false,
  inbox: "",
};

let calls: { command: string; args: unknown }[] = [];
let current: Note;
let syncReport: SyncReport;
let empty: boolean;
let ruleFails: boolean;
let saveFails: boolean;
let tagBox: { tag: string; name: string } | null;
let update: AvailableUpdate | null;
let ruleState: FolderRule["state"];

function answer(command: string, args: unknown): unknown {
  calls.push({ command, args });
  switch (command) {
    case "info":
      return {
        settings: {
          folders: [
            { ...folder, id: "telephone", name: "Quillpad", path: "/q" },
            { ...folder, id: "romans", name: "Romans", path: "/r", ruleTags: ["ecriture"] },
          ],
          newNotesToPhone: true,
          tagBox,
        },
        dataDir: "/d",
        damaged: [],
        version: "0.1.0",
      };
    case "navigation":
      return {
        all: 1,
        conflicts: 0,
        notSynced: 1,
        archived: 0,
        trash: 0,
        notebooks: [{ name: "Nouvelles", count: 1 }],
        tags: [{ name: "roman", count: 1 }],
        folders: [{ name: "telephone", count: 1 }],
      };
    case "list_notes":
      if (empty) return [];
      return [
        {
          ...current,
          excerpt: current.text,
          tasks: null,
          conflict: false,
          onPhone: true,
          sync: "waiting",
        },
      ];
    case "get_note":
      return structuredClone(current);
    case "save_text":
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- le cœur renvoie un objet
      if (saveFails) throw { code: "storage" };
      return ++current.revision;
    case "set_folder_rule":
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- le cœur renvoie un objet
      if (ruleFails) throw { code: "folderUnavailable" };
      return null;
    case "tag_box_checked":
      return tagBox && current.text.includes("#ecriture");
    case "check_tag_box":
      current.text += "\n\n#ecriture";
      current.revision++;
      return null;
    case "folder_rules":
      return [{ folder: "romans", name: "Romans", tag: "ecriture", state: ruleState }];
    case "check_update":
      return update;
    case "sync":
      return syncReport;
    default:
      return null;
  }
}

function click(label: string): void {
  const target = [...document.querySelectorAll("button")].find((b) =>
    b.textContent.includes(label),
  );
  if (!target) throw new Error(`Bouton « ${label} » introuvable`);
  target.click();
}

function sent(command: string): unknown[] {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

async function expectAccessible(): Promise<void> {
  // jsdom ne calcule pas les couleurs : le contraste se mesure à part.
  const result = await axe.run(document, { rules: { "color-contrast": { enabled: false } } });
  expect(result.violations.map(({ id, nodes }) => [id, nodes.map((n) => n.html)])).toEqual([]);
}

beforeEach(async () => {
  localStorage.clear();
  calls = [];
  current = structuredClone(note);
  syncReport = report;
  empty = false;
  ruleFails = false;
  saveFails = false;
  tagBox = { tag: "ecriture", name: "Étincelles" };
  update = null;
  ruleState = "off";
  const page = new DOMParser().parseFromString(readFileSync("ui/index.html", "utf8"), "text/html");
  document.documentElement.lang = page.documentElement.lang;
  document.body.innerHTML = page.body.innerHTML;
  // jsdom connaît <dialog>, mais pas toujours son ouverture modale.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
  mockWindows("main");
  mockIPC(answer);
  const { App } = await import("../src/app");
  await new App().start();
  click("Le phare");
  await vi.waitFor(() => {
    expect(document.querySelector("#note-text")).not.toBeNull();
  });
});

it("ouvre une note dans une page accessible", async () => {
  expect(document.title).toBe("Le phare | QuillNotePad");
  await expectAccessible();
});

it("enregistre le texte avant de synchroniser", async () => {
  const area = document.querySelector<HTMLTextAreaElement>("#note-text");
  if (!area) throw new Error("éditeur absent");
  area.value = "Deux gardiens";
  area.dispatchEvent(new Event("input"));
  calls = [];
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(sent("sync")).toHaveLength(1);
  });
  expect(sent("save_text")).toEqual([{ id: "a", text: "Deux gardiens", revision: 1 }]);
  expect(calls[0]?.command).toBe("save_text");
});

it("demande avant de renommer le fichier du téléphone", async () => {
  const title = document.querySelector<HTMLInputElement>("#note-title");
  if (!title) throw new Error("titre absent");
  title.value = "La jetée";
  title.dispatchEvent(new Event("change"));
  await expectAccessible();
  click("Renommer ici seulement");
  await vi.waitFor(() => {
    expect(sent("rename_note")).toEqual([{ id: "a", title: "La jetée", renamePhoneFile: false }]);
  });
});

it("dit quel dossier a été lu quand il ne contient aucune note", async () => {
  empty = true;
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(document.querySelector("#notes-list")?.textContent).toContain(
      "Aucune note trouvée dans « /q »",
    );
  });
  await expectAccessible();
});

it("prévient avant de garder une note seulement ici", async () => {
  click("Garder seulement dans QuillNotePad");
  expect(document.querySelector("dialog")?.textContent).toContain("« Le phare.md » (Téléphone)");
  expect(sent("keep_local")).toEqual([]);
  await expectAccessible();
  click("Supprimer le fichier");
  await vi.waitFor(() => {
    expect(sent("keep_local")).toEqual([{ id: "a" }]);
  });
});

it("réécrit les fichiers dès la sortie de la corbeille", async () => {
  current.trashedAt = 1;
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(document.querySelector("#note-sync")).toBeNull();
  });
  calls = [];
  click("Restaurer");
  await vi.waitFor(() => {
    expect(sent("sync")).toHaveLength(1);
  });
  expect(calls[0]?.command).toBe("restore_note");
});

it("dit si une note suspendue a des fichiers", async () => {
  const state = () => document.querySelector('[data-region="sync"] summary')?.textContent;
  current.syncEnabled = false;
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(state()).toContain("ne touche plus à ses fichiers");
  });
  current.links = current.links.map((link) => ({ ...link, base: null }));
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(state()).toContain("Aucun fichier n’est encore écrit");
  });
});

it("présente les deux versions d'un conflit", async () => {
  current.conflict = { source: { folder: "telephone", path: "Le phare.md" }, otherText: "Trois" };
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(document.querySelector("#conflict-title")).not.toBeNull();
  });
  await expectAccessible();
  click("Garder les deux");
  await vi.waitFor(() => {
    expect(sent("resolve_conflict")).toEqual([{ id: "a", choice: "both" }]);
  });
});

it("n'efface rien sans accord quand beaucoup de fichiers manquent", async () => {
  syncReport = {
    ...report,
    suspended: [{ folder: "telephone", folderName: "Quillpad", titles: ["A", "B", "C"] }],
  };
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(document.querySelector("[role=alert]")?.textContent).toContain("3 fichiers ont disparu");
  });
  await expectAccessible();
  expect(sent("confirm_deletions")).toEqual([]);
});

it("demande l'accord avant de sortir des notes du téléphone", async () => {
  syncReport = {
    ...report,
    relocations: [{ folder: "romans", folderName: "Romans", titles: ["A", "B"] }],
  };
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(document.querySelector("[role=alert]")?.textContent).toContain("2 notes du téléphone");
  });
  await expectAccessible();
  expect(sent("answer_relocations")).toEqual([]);
  click("Laisser ces notes sur le téléphone");
  await vi.waitFor(() => {
    expect(sent("answer_relocations")).toEqual([{ folder: "romans", accept: false }]);
  });
});

it("montre les notes que les dossiers n'ont pas encore", async () => {
  expect(document.querySelector("#notes-list")?.textContent).toContain("pas encore écrite");
  click("Non synchronisées 1");
  await vi.waitFor(() => {
    expect(sent("list_notes")).toContainEqual({ filter: { kind: "notSynced" }, search: "" });
  });
  await expectAccessible();
});

it("ouvre des réglages accessibles", async () => {
  click("Réglages");
  expect(document.querySelector("dialog")?.textContent).toContain("Autres dossiers");
  await expectAccessible();
});

it("nomme le dossier concerné sur chaque bouton de choix", () => {
  click("Réglages");
  const labels = [...document.querySelectorAll("dialog button")]
    .map(({ textContent }) => textContent)
    .filter((label) => label.includes("dossier"));
  expect(labels).toEqual([
    "Changer le dossier du téléphone...",
    "Changer le dossier « Romans »...",
    "Choisir un autre dossier...",
  ]);
});

it("propose les tags connus dans la règle d'un dossier", () => {
  click("Réglages");
  const input = document.querySelector<HTMLInputElement>("#folder-1-tags");
  if (!input) throw new Error("champ absent");
  const options = () => [...(input.list?.options ?? [])].map(({ value }) => value);
  input.dispatchEvent(new Event("focus"));
  expect(options()).toEqual(["roman"]);
  input.value = "essai, ";
  input.dispatchEvent(new Event("input"));
  expect(options()).toEqual(["essai, roman"]);
});

it("illustre le menu sans rien ajouter à lire", () => {
  const images = [...document.querySelectorAll<HTMLImageElement>("img")];
  expect(images.length).toBeGreaterThan(5);
  expect(images.filter((image) => image.getAttribute("alt") !== "")).toEqual([]);
  expect(document.querySelector("h1")?.textContent.trim()).toBe("QuillNotePad");
});

const isHidden = (selector: string) => document.querySelector<HTMLElement>(selector)?.hidden;

it("remplace la grille par la note, puis y revient sur la même carte", async () => {
  expect([isHidden("#notes"), isHidden("#editor")]).toEqual([true, false]);
  expect(document.activeElement?.id).toBe("editor");
  click("Retour aux notes");
  await vi.waitFor(() => {
    expect([isHidden("#notes"), isHidden("#editor")]).toEqual([false, true]);
  });
  expect(document.activeElement?.getAttribute("data-note")).toBe("a");
  await expectAccessible();
});

it("garde le choix de la liste, avec la note à côté", async () => {
  click("Afficher en liste");
  expect(localStorage.getItem("affichage")).toBe("liste");
  expect([isHidden("#notes"), isHidden("#editor")]).toEqual([false, false]);
  await expectAccessible();
});

it("enregistre la saisie avant de revenir à la grille", async () => {
  const area = document.querySelector<HTMLTextAreaElement>("#note-text");
  if (!area) throw new Error("éditeur absent");
  area.value = "Trois gardiens";
  area.dispatchEvent(new Event("input"));
  click("Retour aux notes");
  await vi.waitFor(() => {
    expect(isHidden("#editor")).toBe(true);
  });
  expect(sent("save_text")).toEqual([{ id: "a", text: "Trois gardiens", revision: 1 }]);
});

it("change la couleur de la note", async () => {
  click("Changer la couleur");
  await expectAccessible();
  document.querySelector<HTMLInputElement>("#color-teal")?.click();
  current.color = "teal";
  await vi.waitFor(() => {
    expect(document.querySelector<HTMLElement>("#editor")?.dataset.color).toBe("teal");
  });
  expect(sent("set_color")).toEqual([{ id: "a", color: "teal" }]);
});

it("change la couleur depuis la liste, sans ouvrir la note", async () => {
  click("Retour aux notes");
  await vi.waitFor(() => {
    expect(isHidden("#editor")).toBe(true);
  });
  const picker = () => document.querySelector<HTMLElement>("#notes-list .picker-toggle");
  picker()?.click();
  expect(picker()?.getAttribute("aria-expanded")).toBe("true");
  expect(document.activeElement?.getAttribute("data-color")).toBe("default");
  await expectAccessible();
  document
    .querySelector(".picker-panel button")
    ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  expect(document.querySelector(".picker-panel")).toBeNull();
  expect(document.activeElement).toBe(picker());

  picker()?.click();
  document.querySelector<HTMLElement>('.picker-panel [data-color="teal"]')?.click();
  current.color = "teal";
  await vi.waitFor(() => {
    expect(document.querySelector<HTMLElement>("#notes-list li")?.dataset.color).toBe("teal");
  });
  expect(sent("set_color")).toEqual([{ id: "a", color: "teal" }]);
  expect(document.activeElement).toBe(picker());
});

it("envoie la note vers un dossier avec une case à cocher", async () => {
  const box = () => document.querySelector<HTMLInputElement>("#send-romans");
  expect(box()?.labels?.[0]?.textContent).toBe("Envoyer vers Romans (#ecriture)");
  expect(box()?.checked).toBe(false);
  calls = [];
  box()?.click();
  await vi.waitFor(() => {
    expect(sent("sync")).toHaveLength(1);
  });
  expect(sent("set_folder_rule")).toEqual([{ id: "a", folder: "romans", value: true }]);

  // Le tag est aussi dans le texte : la case ne peut plus l'enlever seule.
  ruleState = "text";
  click("Synchroniser");
  await vi.waitFor(() => {
    expect(box()?.disabled).toBe(true);
  });
  expect(box()?.checked).toBe(true);
  await expectAccessible();
});

it("nomme les pictos et ferme leur nom avec Échap", () => {
  const picto = document.querySelector<HTMLElement>("#new-note");
  expect(picto?.textContent.trim()).toBe("Créer une note");
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
  expect(picto?.classList.contains("tip-closed")).toBe(true);
  picto?.focus();
  expect(picto?.classList.contains("tip-closed")).toBe(false);
});

it("demande avant de sortir une note du téléphone", async () => {
  click("Déplacer");
  await vi.waitFor(() => {
    expect(document.querySelector("dialog")?.textContent).toContain("hors du téléphone");
  });
  expect(sent("attach")).toEqual([]);
  await expectAccessible();
  click("Déplacer la note");
  await vi.waitFor(() => {
    expect(sent("attach")).toEqual([{ id: "a", folder: "romans" }]);
  });
});

it("décoche la case si la note n'a pas pu être rangée", async () => {
  ruleFails = true;
  document.querySelector<HTMLInputElement>("#send-romans")?.click();
  await vi.waitFor(() => {
    expect(document.querySelector("#status")?.textContent).toContain("introuvable");
  });
  expect(document.querySelector<HTMLInputElement>("#send-romans")?.checked).toBe(false);
});

it("garde le thème choisi dans les réglages", async () => {
  click("Réglages");
  const theme = document.querySelector<HTMLSelectElement>("#theme");
  if (!theme) throw new Error("réglage absent");
  expect(theme.value).toBe("auto");
  theme.value = "dark";
  theme.dispatchEvent(new Event("change"));
  expect(document.documentElement.dataset.theme).toBe("dark");
  await expectAccessible();
  const { currentTheme } = await import("../src/theme");
  expect(currentTheme()).toBe("dark");
});

it("donne l'auteur et le texte de la licence sans connexion", async () => {
  expect(document.querySelector("footer")?.textContent).toMatch(/2026.*Oueb[^]*Jm Silone/);
  click("Licence GPL v3");
  await vi.waitFor(() => {
    expect(document.querySelector("dialog pre")?.textContent).toContain(
      "GNU GENERAL PUBLIC LICENSE",
    );
  });
  await expectAccessible();
});

function type(text: string): void {
  const area = document.querySelector<HTMLTextAreaElement>("#note-text");
  if (!area) throw new Error("éditeur absent");
  area.value = text;
  area.dispatchEvent(new Event("input"));
}

function dialogText(): string {
  return document.querySelector("dialog")?.textContent ?? "";
}

it("rend hommage à Quillnote et à Quillpad, et ouvre leurs dépôts", () => {
  expect(document.querySelector("footer")?.textContent.replace(/\s+/g, " ")).toContain(
    "Hommage à Quillnote, de Michael Soultanidis, et à Quillpad, qui l’a repris. Projet indépendant.",
  );
  document.querySelector<HTMLAnchorElement>("#quillnote")?.click();
  document.querySelector<HTMLAnchorElement>("#quillpad")?.click();
  expect(sent("plugin:opener|open_url")).toMatchObject([
    { url: "https://github.com/msoultanidis/quillnote" },
    { url: "https://github.com/quillpad/quillpad" },
  ]);
});

it("ne cherche une mise à jour qu’au clic", async () => {
  click("Mise à jour");
  expect(dialogText()).toContain("Version installée : 0.1.0.");
  await expectAccessible();
  expect(sent("check_update")).toEqual([]);
  click("Rechercher une mise à jour");
  await vi.waitFor(() => {
    expect(dialogText()).toContain("Vous avez la dernière version.");
  });
  expect(sent("download_update")).toEqual([]);
});

it("enregistre la saisie avant d’installer la version acceptée", async () => {
  update = { version: "0.3.0", notes: "Un correctif", installable: true };
  type("Deux gardiens");
  click("Mise à jour");
  click("Rechercher une mise à jour");
  await vi.waitFor(() => {
    expect(dialogText()).toContain("Un correctif");
  });
  await expectAccessible();
  expect(sent("download_update")).toEqual([]);
  click("Installer la version 0.3.0");
  await vi.waitFor(() => {
    expect(sent("install_update")).toHaveLength(1);
  });
  expect(sent("download_update")).toEqual([{ version: "0.3.0" }]);
  const order = calls.map((call) => call.command);
  expect(order.indexOf("save_text")).toBeLessThan(order.indexOf("install_update"));
});

it("n’installe rien si la saisie ne s’enregistre pas", async () => {
  update = { version: "0.3.0", notes: "", installable: true };
  saveFails = true;
  type("Deux gardiens");
  click("Mise à jour");
  click("Rechercher une mise à jour");
  await vi.waitFor(() => {
    click("Installer la version 0.3.0");
  });
  await vi.waitFor(() => {
    expect(dialogText()).toContain("L’action a échoué");
  });
  expect(sent("install_update")).toEqual([]);
});

it("ouvre la page de téléchargement quand l’application ne sait pas installer", async () => {
  update = { version: "0.3.0", notes: "", installable: false };
  click("Mise à jour");
  click("Rechercher une mise à jour");
  await vi.waitFor(() => {
    click("Ouvrir la page de téléchargement");
  });
  expect(sent("plugin:opener|open_url")).toMatchObject([
    { url: "https://github.com/lagenceoueb/quillnotepad/releases/latest" },
  ]);
  expect(sent("download_update")).toEqual([]);
});

it("écrit le tag dans la note en cochant la case, sans la déplacer", async () => {
  const box = document.querySelector<HTMLInputElement>("#tag-box");
  expect(box?.labels?.[0]?.textContent).toContain("Afficher dans Étincelles (#ecriture)");
  expect(box?.checked).toBe(false);
  type("Deux gardiens");
  box?.click();
  await vi.waitFor(() => {
    expect(document.querySelector<HTMLTextAreaElement>("#note-text")?.value).toContain("#ecriture");
  });
  expect(sent("check_tag_box")).toEqual([{ id: "a", value: true }]);
  // La saisie en cours part d'abord.
  const order = calls.map((call) => call.command);
  expect(order.indexOf("save_text")).toBeLessThan(order.indexOf("check_tag_box"));
  expect(document.querySelector<HTMLInputElement>("#tag-box")?.checked).toBe(true);
  expect(sent("set_folder_rule")).toEqual([]);
  await expectAccessible();
});

it("règle le tag et le nom de la case", async () => {
  click("Réglages");
  const field = document.querySelector<HTMLInputElement>("#tag-box-tag");
  expect(field?.value).toBe("ecriture");
  if (field) field.value = "";
  await expectAccessible();
  click("Enregistrer la case");
  await vi.waitFor(() => {
    expect(sent("set_tag_box")).toEqual([{ tag: "", name: "Étincelles" }]);
  });
});
