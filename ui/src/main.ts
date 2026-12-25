import { getCurrentWindow } from "@tauri-apps/api/window";

import { App } from "./app";
import { applyTheme, currentTheme } from "./theme";

applyTheme(currentTheme());

const app = new App();

void getCurrentWindow().onCloseRequested(() => app.close());
void app.start();
