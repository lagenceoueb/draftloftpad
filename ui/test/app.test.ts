// @vitest-environment-options { "url": "http://localhost" }
import { readFileSync } from "node:fs";

import axe from "axe-core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { beforeEach, expect, it, vi } from "vitest";

import type { Note, SyncReport } from "../src/api";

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

function answer(command: string, args: unknown): unknown {
  calls.push({ command, args });
  switch (command) {
    case "info":
      return {
        settings: {
          folders: [
            { ...folder, id: "telephone", name: "Quillpad", path: "/q" },
            { ...folder, id: "romans", name: "Romans", path: "/r" },
          ],
          newNotesToPhone: true,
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
      return ++current.revision;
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
  calls = [];
  current = structuredClone(note);
  syncReport = report;
  empty = false;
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
  mockIPC(answer);
  const { App } = await import("../src/app");
  await new App().start();
  click("Le phare");
  await vi.waitFor(() => {
    expect(document.querySelector("#note-text")).not.toBeNull();
  });
});

it("ouvre une note dans une page accessible", async () => {
  expect(document.title).toBe("Le phare | draftLoftPad");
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
  click("Garder seulement dans draftLoftPad");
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
  expect(document.querySelector("h1")?.textContent.trim()).toBe("draftLoftPad");
});
