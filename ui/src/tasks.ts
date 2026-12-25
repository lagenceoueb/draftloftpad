/** Listes de tâches, au même format que Quillpad : `- [x] texte`. */

export interface Task {
  text: string;
  done: boolean;
}

const TASK = /^\s*[-+*]\s*\[([ xX])\](.*)$/;

/** Renvoie les tâches, ou `null` si une ligne n'en est pas une. */
export function parseTasks(text: string): Task[] | null {
  const tasks: Task[] = [];
  for (const line of text.split("\n")) {
    if (!line.trim()) continue;
    const match = TASK.exec(line);
    if (!match) return null;
    tasks.push({ text: (match[2] ?? "").trim(), done: match[1] !== " " });
  }
  return tasks.length > 0 ? tasks : null;
}

export function formatTasks(tasks: readonly Task[]): string {
  return tasks.map((task) => `- [${task.done ? "x" : " "}] ${task.text.trim()}`).join("\n");
}

/** Tâches d'un extrait, dont les lignes peuvent être réunies en une seule. */
export function excerptTasks(excerpt: string): Task[] {
  return excerpt
    .split(/(?:^|\s)[-+*]\s*(?=\[[ xX]\])/)
    .map((part) => ({ text: part.slice(3).trim(), done: /^\[[xX]/.test(part) }))
    .filter(({ text }) => text !== "");
}
