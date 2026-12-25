/** Thème choisi : celui du système, clair ou sombre. */
import { getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "auto" | "light" | "dark";

export const THEMES: readonly (readonly [Theme, string])[] = [
  ["auto", "Automatique, comme le système"],
  ["light", "Clair"],
  ["dark", "Sombre"],
];

const KEY = "theme";

export function currentTheme(): Theme {
  const stored = localStorage.getItem(KEY);
  return THEMES.find(([theme]) => theme === stored)?.[0] ?? "auto";
}

/** Les couleurs suivent `color-scheme`, la barre de titre suit la fenêtre. */
export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  getCurrentWindow()
    .setTheme(theme === "auto" ? null : theme)
    .catch(() => {
      // Barre de titre inchangée : la page, elle, a déjà pris le thème.
    });
}

export function chooseTheme(theme: Theme): void {
  localStorage.setItem(KEY, theme);
  applyTheme(theme);
}
