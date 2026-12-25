import { getCurrentWindow } from "@tauri-apps/api/window";

import { api } from "./api";
import { App } from "./app";
import { applyTheme, currentTheme } from "./theme";

applyTheme(currentTheme());

const app = new App();

void getCurrentWindow().onCloseRequested(async () => {
  await api.closing();
  await app.close();
});
void app.start();
