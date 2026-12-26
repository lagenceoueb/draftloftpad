import { describe, expect, it } from "vitest";

import { splitLabels } from "../src/dom";
import { renderMarkdown } from "../src/markdown";
import { errorMessage, importMessage, syncMessage } from "../src/messages";
import { unknownTags } from "../src/settings";
import { excerptTasks, formatTasks, parseTasks } from "../src/tasks";

function html(markdown: string): string {
  const node = document.createElement("div");
  node.append(renderMarkdown(markdown));
  return node.innerHTML;
}

describe("listes de tâches", () => {
  it("garde le format de Quillpad", () => {
    const text = "- [x] Carnets\n- [ ] Encre";
    expect(parseTasks(text)).toEqual([
      { text: "Carnets", done: true },
      { text: "Encre", done: false },
    ]);
    expect(formatTasks(parseTasks(text) ?? [])).toBe(text);
  });

  it("ne prend pas un texte mêlé pour une liste", () => {
    expect(parseTasks("- [ ] une\ndu texte")).toBeNull();
    expect(parseTasks("")).toBeNull();
  });

  it("reconnaît une liste neuve", () => {
    expect(parseTasks("- [ ] ")).toEqual([{ text: "", done: false }]);
  });
});

describe("aperçu Markdown", () => {
  it("affiche le HTML sans l'exécuter", () => {
    expect(html("<img src=x onerror=alert(1)>")).toContain("&lt;img");
  });

  it("refuse les liens piégés et les images distantes", () => {
    expect(html("[x](javascript:alert(1))")).not.toContain("<a");
    expect(html("![x](https://example.org/a.png)")).not.toContain("<img");
  });

  it("décale les titres sous celui de la note", () => {
    expect(html("# Un\n\n##### Cinq")).toBe("<h3>Un</h3>\n<h6>Cinq</h6>\n");
  });
});

describe("messages", () => {
  const nothing = {
    created: 0,
    received: 0,
    sent: 0,
    trashed: 0,
    conflicts: 0,
    suspended: [],
    relocations: [],
    notices: [],
  };

  it("accorde les nombres", () => {
    expect(syncMessage(nothing)).toBe("Synchronisé, aucun changement.");
    expect(syncMessage({ ...nothing, received: 2, sent: 1 })).toBe(
      "Synchronisé : 2 notes reçues, 1 fichier écrit.",
    );
  });

  it("dit ce que l'import laisse de côté", () => {
    const report = {
      created: 1,
      completed: 2,
      skippedDeleted: 0,
      skippedAttachments: 1,
      skippedReminders: 0,
    };
    expect(importMessage(report)).toBe(
      "1 note ajoutée, 2 notes complétées. Non repris : 1 pièce jointe.",
    );
  });

  it("explique une erreur et sa sortie", () => {
    expect(errorMessage({ code: "folderUnavailable" })).toContain("Branchez le disque");
    expect(errorMessage(new Error("panne"))).toContain("panne");
    expect(errorMessage({ code: "formerData", message: "occupé" })).toContain(
      "Fermez draftLoftPad",
    );
  });
});

it("sépare les tags saisis", () => {
  expect(splitLabels(" roman, , mer ")).toEqual(["roman", "mer"]);
});

it("signale un tag de règle qu'aucune note ne porte", () => {
  const known = ["Étincelle/mer", "roman"];
  expect(unknownTags(["#etincelle", "Roman"], known)).toEqual([]);
  expect(unknownTags(["etincel"], known)).toEqual(["etincel"]);
});

describe("cartes de la grille", () => {
  it("retrouve les tâches d'un extrait réuni sur une ligne", () => {
    expect(excerptTasks("- [x] Encre - noire - [ ] Papier")).toEqual([
      { text: "Encre - noire", done: true },
      { text: "Papier", done: false },
    ]);
  });
});
