/** Phrases affichées à l'utilisateur. */
import type { Direction, ImportReport, Notice, SyncReport } from "./api";

export const DIRECTIONS: readonly (readonly [Direction, string])[] = [
  ["both", "Dans les deux sens"],
  ["folderToApp", "Du dossier vers l’application"],
  ["appToFolder", "De l’application vers le dossier"],
];

export function plural(count: number, one: string, many: string): string {
  return `${count} ${count > 1 ? many : one}`;
}

export function formatDate(time: number): string {
  return new Intl.DateTimeFormat("fr", { dateStyle: "medium", timeStyle: "short" }).format(time);
}

interface CoreError {
  code: string;
  path?: string;
  message?: string;
}

function isCoreError(error: unknown): error is CoreError {
  return typeof error === "object" && error !== null && "code" in error;
}

export function errorMessage(error: unknown): string {
  if (!isCoreError(error)) return `L’action a échoué : ${String(error)}`;
  const detail = error.message ?? "";
  switch (error.code) {
    case "io":
      return `Impossible de lire ou d’écrire « ${error.path ?? ""} » : ${detail}. Vérifiez que le disque est branché et que vous avez le droit d’y écrire.`;
    case "invalidSettings":
      return `Le fichier de réglages est illisible (${detail}). Corrigez settings.json dans le dossier de données, ou renommez-le pour repartir de réglages vides.`;
    case "formerData":
      return `Vos notes de draftLoftPad, l’ancien nom de l’application, ne sont pas encore reprises. Elles restent intactes. Fermez draftLoftPad, puis QuillNotePad, et rouvrez QuillNotePad. Détail : ${detail}`;
    case "noteNotFound":
      return "Cette note n’existe plus. Choisissez-en une autre dans la liste.";
    case "folderNotFound":
      return "Ce dossier n’est plus dans les réglages. Ajoutez-le de nouveau pour l’utiliser.";
    case "folderUnavailable":
      return "Ce dossier est introuvable sur le disque. Branchez le disque ou choisissez un autre dossier.";
    case "invalidTag":
      return "Obsidian ne lirait pas ce tag. Gardez des lettres, des chiffres, - ou _, avec au moins une lettre.";
    case "folderReceiveOnly":
      return "Ce dossier va seulement vers l’application. Changez son sens dans les réglages pour y écrire.";
    case "folderOverlap":
      return "Ce dossier est déjà utilisé, ou se trouve dans celui du téléphone. Le sous-dossier des nouveaux fichiers ne peut pas non plus être un dossier déjà suivi. Choisissez-en un autre.";
    case "emptyFolderName":
      return "Donnez un nom au dossier.";
    case "invalidInbox":
      return "Ce sous-dossier ne convient pas. Écrivez un nom comme Inbox ou Notes/Inbox, sans point au début ni caractère interdit par Windows.";
    case "emptyTitle":
      return "Donnez un titre à la note.";
    case "fileChanged":
      return "Le fichier a changé entre-temps, rien n’a été supprimé. Synchronisez, puis recommencez.";
    case "conflictPending":
      return "Cette note existe en deux versions. Choisissez laquelle garder, puis recommencez.";
    case "invalidBackup":
      return `Cette sauvegarde est illisible (${detail}). Exportez-la de nouveau depuis Quillpad et choisissez le fichier .zip.`;
    case "notPublished":
      return "GitHub ne propose aucune version pour cet ordinateur. Réessayez plus tard.";
    case "unreachable":
      return "GitHub ne répond pas. Vérifiez votre connexion, puis recommencez.";
    case "notTrusted":
      return "La signature de ce paquet n’est pas valable. Rien n’a été installé.";
    case "installFailed":
      return `La mise à jour n’a pas pu s’installer : ${detail}. La version actuelle reste en place.`;
    default:
      return `L’action a échoué : ${detail || error.code}`;
  }
}

export function noticeMessage(notice: Notice): string {
  switch (notice.kind) {
    case "folderUnavailable":
      return `Le dossier « ${notice.folder} » est introuvable. Ses notes sont gardées telles quelles.`;
    case "unreadable":
      return `« ${notice.name} » n’est pas un fichier texte lisible. Il n’a pas été modifié.`;
    case "keptAfterDeletion":
      return `« ${notice.title} » a été effacée du dossier « ${notice.folder} », mais vous l’aviez modifiée ici. La note est gardée dans l’application.`;
    case "writeFailed":
      return `« ${notice.title} » n’a pas pu être écrite : ${notice.message}. Nouvel essai à la prochaine synchronisation.`;
  }
}

export function syncMessage(report: SyncReport): string {
  const parts = [
    report.created > 0 && plural(report.created, "note ajoutée", "notes ajoutées"),
    report.received > 0 && plural(report.received, "note reçue", "notes reçues"),
    report.sent > 0 && plural(report.sent, "fichier écrit", "fichiers écrits"),
    report.trashed > 0 && `${plural(report.trashed, "note", "notes")} à la corbeille`,
    report.conflicts > 0 && plural(report.conflicts, "conflit à trancher", "conflits à trancher"),
  ].filter((part) => part !== false);
  return parts.length > 0 ? `Synchronisé : ${parts.join(", ")}.` : "Synchronisé, aucun changement.";
}

export function importMessage(report: ImportReport): string {
  const skipped = [
    report.skippedDeleted > 0 &&
      `${plural(report.skippedDeleted, "note", "notes")} de la corbeille`,
    report.skippedAttachments > 0 &&
      plural(report.skippedAttachments, "pièce jointe", "pièces jointes"),
    report.skippedReminders > 0 && plural(report.skippedReminders, "rappel", "rappels"),
  ].filter((part) => part !== false);
  const done = `${plural(report.created, "note ajoutée", "notes ajoutées")}, ${plural(report.completed, "note complétée", "notes complétées")}.`;
  return skipped.length > 0 ? `${done} Non repris : ${skipped.join(", ")}.` : done;
}
