/** Réglages : dossiers, import et raccourcis. */
import { open } from "@tauri-apps/plugin-dialog";

import {
  PHONE_FOLDER,
  type AppInfo,
  type Direction,
  type Folder,
  type FolderInput,
  type ImportReport,
} from "./api";
import { button, checkbox, el, field, openDialog, select, splitLabels } from "./dom";
import { DIRECTIONS, errorMessage, importMessage } from "./messages";
import { chooseTheme, currentTheme, THEMES } from "./theme";

export interface SettingsActions {
  setPhoneFolder: (path: string, direction: Direction) => Promise<void>;
  setFolder: (input: FolderInput) => Promise<void>;
  removeFolder: (id: string) => Promise<void>;
  setNewNotesToPhone: (value: boolean) => Promise<void>;
  setTagBox: (tag: string, name: string) => Promise<void>;
  importBackup: (path: string) => Promise<ImportReport>;
  /** Tags déjà portés par une note, à proposer dans les règles. */
  knownTags: () => readonly string[];
  /** Relit les réglages après un changement. */
  reload: () => Promise<AppInfo>;
}

const pickFolder = (title: string) => open({ directory: true, title });

function directionValue(control: HTMLSelectElement): Direction {
  return DIRECTIONS.find(([key]) => key === control.value)?.[0] ?? "both";
}

const fold = (tag: string) =>
  tag
    .normalize("NFD")
    .replace(/^#|\p{M}/gu, "")
    .toLowerCase();

/** Tags d’une règle qu’aucune note ne porte : souvent une faute de frappe. */
export function unknownTags(rule: readonly string[], known: readonly string[]): string[] {
  const names = known.map(fold);
  return rule.filter((tag) => {
    const wanted = fold(tag);
    return !names.some((name) => name === wanted || name.startsWith(`${wanted}/`));
  });
}

export function openSettings(initial: AppInfo, actions: SettingsActions): void {
  const content = el("div", {});
  const message = el("p", { className: "status", attrs: { role: "status" } });
  const dialog = openDialog("Réglages", content, message);

  /** Lance une action, affiche son résultat et redessine les réglages. */
  const run = async (action: () => Promise<string>): Promise<void> => {
    try {
      const result = await action();
      draw(await actions.reload());
      message.textContent = result;
    } catch (error) {
      message.textContent = errorMessage(error);
    }
  };

  const phone = (info: AppInfo): HTMLElement => {
    const folder = info.settings.folders.find(({ id }) => id === PHONE_FOLDER);
    const direction = select("phone-direction", DIRECTIONS, folder?.direction ?? "both");
    direction.addEventListener("change", () => {
      if (!folder) return;
      void run(async () => {
        await actions.setPhoneFolder(folder.path, directionValue(direction));
        return "Sens enregistré.";
      });
    });
    return el(
      "section",
      {},
      el("h3", {}, "Téléphone"),
      el(
        "p",
        {},
        folder
          ? `Dossier : ${folder.path}`
          : "Choisissez le dossier où Quillpad écrit ses notes, tel qu’il arrive sur cet ordinateur.",
      ),
      button(
        folder ? "Changer le dossier du téléphone..." : "Choisir le dossier du téléphone...",
        () => {
          void run(async () => {
            const path = await pickFolder("Dossier des notes Quillpad");
            if (!path) return "";
            await actions.setPhoneFolder(path, directionValue(direction));
            return "Dossier enregistré.";
          });
        },
      ),
      folder ? field("Sens", direction) : null,
      checkbox(
        "new-notes-to-phone",
        "Envoyer les nouvelles notes vers le téléphone",
        info.settings.newNotesToPhone,
        (value) => {
          void run(async () => {
            await actions.setNewNotesToPhone(value);
            return "Choix enregistré.";
          });
        },
      ),
    );
  };

  const tagBoxForm = ({ settings: { tagBox } }: AppInfo): HTMLElement => {
    const tag = el("input", {
      id: "tag-box-tag",
      type: "text",
      value: tagBox?.tag ?? "",
      autocomplete: "off",
    });
    const name = el("input", {
      id: "tag-box-name",
      type: "text",
      value: tagBox?.name ?? "",
      autocomplete: "off",
    });
    const form = el(
      "form",
      {},
      el("h3", {}, "Case à cocher dans les notes"),
      el(
        "p",
        {},
        "Cochée, elle écrit un tag dans le texte de la note. Une base d’Obsidian peut alors l’afficher. Le fichier ne change pas de dossier et reste sur le téléphone.",
      ),
      field("Tag à écrire", tag, "Par exemple : ecriture. Laissez vide pour retirer la case."),
      field("Nom de la base dans Obsidian", name, "Il sert de libellé à la case."),
      el("button", { type: "submit", className: "primary" }, "Enregistrer la case"),
    );
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      void run(async () => {
        await actions.setTagBox(tag.value, name.value);
        return tag.value.trim() ? "Case enregistrée." : "Case retirée.";
      });
    });
    return form;
  };

  const folderForm = (folder: Folder | null, index: number): HTMLElement => {
    const id = (name: string) => `folder-${index}-${name}`;
    let path = folder?.path ?? "";
    const pathText = el("p", {}, path ? `Dossier : ${path}` : "Aucun dossier choisi.");
    const name = el("input", {
      id: id("name"),
      type: "text",
      required: true,
      value: folder?.name ?? "",
      readOnly: folder !== null,
      autocomplete: "off",
    });
    const direction = select(id("direction"), DIRECTIONS, folder?.direction ?? "both");
    const tags = el("input", {
      id: id("tags"),
      type: "text",
      value: folder?.ruleTags.join(", ") ?? "",
      autocomplete: "off",
      attrs: { list: id("known-tags") },
    });
    const suggestions = el("datalist", { id: id("known-tags") });
    const suggest = (): void => {
      // Une suggestion remplace tout le champ : elle reprend les tags déjà saisis.
      const typed = splitLabels(tags.value.slice(0, tags.value.lastIndexOf(",") + 1));
      suggestions.replaceChildren(
        ...actions
          .knownTags()
          .filter((tag) => !typed.includes(tag))
          .map((tag) => el("option", { value: [...typed, tag].join(", ") })),
      );
    };
    tags.addEventListener("focus", suggest);
    tags.addEventListener("input", suggest);
    const notebooks = el("input", {
      id: id("notebooks"),
      type: "text",
      value: folder?.ruleNotebooks.join(", ") ?? "",
      autocomplete: "off",
    });
    const inbox = el("input", {
      id: id("inbox"),
      type: "text",
      value: folder?.inbox ?? "",
      autocomplete: "off",
    });
    const writeTags = checkbox(
      id("write-tags"),
      "Écrire les tags en tête de fichier, pour Obsidian",
      folder?.writeTags ?? false,
    );
    const form = el(
      "form",
      { className: "folder" },
      el("h4", {}, folder?.name ?? "Nouveau dossier"),
      field(
        "Nom",
        name,
        folder
          ? "Le nom relie vos ordinateurs : il ne change plus."
          : "Donnez-lui le même nom sur tous vos ordinateurs.",
      ),
      pathText,
      button(
        folder ? `Changer le dossier « ${folder.name} »...` : "Choisir un autre dossier...",
        () => {
          void pickFolder("Dossier à suivre").then((picked) => {
            if (!picked) return;
            path = picked;
            pathText.textContent = `Dossier : ${picked}`;
          });
        },
      ),
      field("Sens", direction),
      field(
        "Sous-dossier des nouveaux fichiers",
        inbox,
        "Par exemple Inbox. Laissez vide pour les créer à la racine.",
      ),
      field(
        "Ranger ici les notes portant ces tags",
        tags,
        "Dans le champ Tags ou écrits #tag dans le texte. Séparez-les par des virgules.",
      ),
      suggestions,
      field("Ranger ici les notes de ces carnets", notebooks, "Séparez-les par des virgules."),
      writeTags,
      el(
        "div",
        { className: "actions" },
        el("button", { type: "submit", className: "primary" }, folder ? "Enregistrer" : "Ajouter"),
        folder &&
          button("Retirer des réglages", () => {
            void run(async () => {
              await actions.removeFolder(folder.id);
              return `« ${folder.name} » retiré. Ses fichiers sont restés en place.`;
            });
          }),
      ),
    );
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      if (!path) {
        message.textContent = "Choisissez d’abord le dossier sur le disque.";
        return;
      }
      void run(async () => {
        await actions.setFolder({
          name: name.value,
          path,
          direction: directionValue(direction),
          ruleTags: splitLabels(tags.value),
          ruleNotebooks: splitLabels(notebooks.value),
          inbox: inbox.value,
          writeTags: writeTags.querySelector("input")?.checked ?? false,
        });
        const unknown = unknownTags(splitLabels(tags.value), actions.knownTags());
        return unknown.length > 0
          ? `Dossier enregistré. Aucune note ne porte encore : ${unknown.join(", ")}. Vérifiez l’orthographe.`
          : "Dossier enregistré.";
      });
    });
    return form;
  };

  const draw = (info: AppInfo): void => {
    const folders = info.settings.folders.filter(({ id }) => id !== PHONE_FOLDER);
    const theme = select("theme", THEMES, currentTheme());
    theme.addEventListener("change", () => {
      chooseTheme(THEMES.find(([key]) => key === theme.value)?.[0] ?? "auto");
    });
    content.replaceChildren(
      el("section", {}, el("h3", {}, "Apparence"), field("Thème", theme)),
      phone(info),
      tagBoxForm(info),
      el(
        "section",
        {},
        el("h3", {}, "Autres dossiers"),
        el(
          "p",
          {},
          "Un dossier d’Obsidian ou d’ailleurs, où ranger certaines notes à la place du téléphone. Les fichiers qui s’y trouvent déjà ne sont ni importés ni modifiés : pour voir des notes existantes, choisissez leur dossier dans la partie « Téléphone ».",
        ),
        ...folders.map(folderForm),
        folderForm(null, folders.length),
      ),
      el(
        "section",
        {},
        el("h3", {}, "Sauvegarde Quillpad"),
        el(
          "p",
          {},
          "Elle apporte vos carnets et vos tags, absents des fichiers synchronisés. Synchronisez d’abord, pour que les notes déjà présentes soient complétées.",
        ),
        button("Importer une sauvegarde...", () => {
          void run(async () => {
            const path = await open({
              title: "Sauvegarde Quillpad",
              filters: [{ name: "Sauvegarde Quillpad", extensions: ["zip"] }],
            });
            return path ? importMessage(await actions.importBackup(path)) : "";
          });
        }),
      ),
      el(
        "section",
        {},
        el("h3", {}, "Raccourcis clavier"),
        el("p", {}, "Ctrl (ou Cmd) + N crée une note, + F cherche, + S enregistre et synchronise."),
      ),
      el(
        "section",
        {},
        el("h3", {}, "À propos"),
        el("p", {}, `QuillNotePad ${info.version}, logiciel libre sous licence GPL v3.`),
        el(
          "p",
          {},
          "Son nom rend hommage à Quillnote, l’application Android de Michael Soultanidis, et à Quillpad, qui l’a reprise. Compatible avec Quillpad. Projet indépendant, sans lien avec leurs auteurs.",
        ),
        el("p", {}, `Dossier de données : ${info.dataDir}`),
        info.damaged.length > 0
          ? el(
              "p",
              { className: "notice" },
              `Fiches illisibles, mises de côté : ${info.damaged.join(", ")}`,
            )
          : null,
      ),
      button("Fermer", () => {
        dialog.close();
      }),
    );
  };
  draw(initial);
}
