// Évalue une expression dans la page de l'application, par le port de débogage.
const attente = Date.now() + 30000; let page;
while (!page) {
  try { page = (await (await fetch("http://127.0.0.1:9222/json")).json()).find((p) => p.type === "page" && p.url.includes("tauri")); } catch { /* pas encore prête */ }
  if (!page) { if (Date.now() > attente) { console.log("PAGE ABSENTE"); process.exit(1); } await new Promise((r) => setTimeout(r, 500)); }
}
const s = new WebSocket(page.webSocketDebuggerUrl);
s.onopen = () => s.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: process.argv[2], returnByValue: true } }));
s.onmessage = (m) => { console.log(String(JSON.parse(m.data).result?.result?.value)); process.exit(0); };
