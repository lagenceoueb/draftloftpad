import { getCurrentWindow } from "@tauri-apps/api/window";

import { App } from "./app";

const app = new App();

void getCurrentWindow().onCloseRequested(() => app.close());
void app.start();
