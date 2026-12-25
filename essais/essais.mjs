/**
 * Essais de draftLoftPad dans sa vraie fenêtre, avec de fausses notes.
 * Usage : node essais.mjs <programme> <dossier des résultats> [pilote natif]
 */
import { spawn, execSync } from "node:child_process";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import { createRequire } from "node:module";

const [app, out, native] = process.argv.slice(2);
const only = process.env.SEULEMENT?.split(",");
fs.mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail = "") => {
  results.push({ name, ok, detail });
  console.log(`${ok ? "OK   " : "ECHEC"} ${name}${detail === "" ? "" : ` | ${detail}`}`);
};
const info = (name, detail) => console.log(`INFO  ${name} | ${detail}`);

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
let base = "";
async function wd(method, url, body) {
  const r = await fetch(`http://127.0.0.1:4444${url}`, {
    method,
    // Un pilote qui ne répond plus fait échouer l'essai, pas toute la batterie.
    signal: AbortSignal.timeout(60_000),
    ...(body && { body: JSON.stringify(body), headers: { "content-type": "application/json" } }),
  });
  const { value } = await r.json();
  if (!r.ok) throw new Error(`${value?.error} : ${String(value?.message).slice(0, 300)}`);
  return value;
}
const js = (script, ...args) => wd("POST", `${base}/execute/sync`, { script, args });
async function wait(what, test, ms = 8000) {
  const end = Date.now() + ms;
  let last;
  for (;;) {
    try {
      last = await test();
      if (last) return last;
    } catch (e) {
      last = e.message;
    }
    if (Date.now() > end) throw new Error(`attente : ${what} (${last})`);
    await sleep(100);
  }
}
const find = async (xpath) =>
  (await wd("POST", `${base}/element`, { using: "xpath", value: xpath }))[ELEMENT];
const click = (xpath) =>
  wait(`clic ${xpath}`, async () => {
    await wd("POST", `${base}/element/${await find(xpath)}/click`, {});
    return true;
  });
const btn = (label, root = "") => `${root}//button[normalize-space()="${label}"]`;
async function type(id, text) {
  if (text === "") return;
  await wait(`saisie #${id}`, async () => {
    const e = await find(`//*[@id="${id}"]`);
    await js(`document.getElementById(arguments[0]).scrollIntoView({block:"center"})`, id);
    await wd("POST", `${base}/element/${e}/clear`, {});
    await wd("POST", `${base}/element/${e}/value`, { text });
    return true;
  });
  // Quitter le champ, comme avec Tab.
  await js(`document.activeElement.blur()`);
  await sleep(150);
}
/** Ajoute une ligne à la fin du texte, au clavier. */
async function append(text) {
  const e = await find(`//*[@id="note-text"]`);
  await js(`const t=document.getElementById("note-text");t.focus();t.setSelectionRange(t.value.length,t.value.length)`);
  // Un saut de ligne se tape avec la touche Entrée.
  await wd("POST", `${base}/element/${e}/value`, { text: text.replaceAll("\n", "\uE007") });
  await sleep(1100);
}
const status = () => js(`return document.getElementById("status").textContent`);
async function sync() {
  await js(`document.getElementById("status").textContent=""`);
  await click(btn("Synchroniser"));
  return wait("synchronisation", async () => {
    const s = await status();
    return s.startsWith("Synchronisé") && s;
  });
}
const nav = (label) => click(`//nav//button[span[@class="label"]="${label}"]`);
const navCount = (label) =>
  js(
    `const b=[...document.querySelectorAll("nav button")].find(b=>b.querySelector(".label").textContent===arguments[0]);return b?Number(b.querySelector(".count").textContent):0`,
    label,
  );
const list = () =>
  js(`return [...document.querySelectorAll("#notes-list li")].map(l=>l.querySelector("strong").textContent+" | "+l.querySelector(".details").textContent)`);
async function open(title) {
  await click(`//*[@id="notes-list"]//button[strong="${title}"]`);
  await wait(`note ${title}`, () => js(`return document.getElementById("note-title")?.value===arguments[0]`, title));
}
const openSync = () =>
  js(`const d=document.querySelector('[data-region="sync"] details');if(d)d.open=true;d?.scrollIntoView()`);
const syncState = () => js(`return document.querySelector('[data-region="sync"] summary')?.textContent??""`);
async function toggleSync(value) {
  await openSync();
  await click(`//input[@id="note-sync"]`);
  await wait("case", () => js(`return document.getElementById("note-sync").checked===arguments[0]`, value));
  await sleep(300);
}
async function create(title, text) {
  await click(btn("Créer une note"));
  await wait("nouvelle note", () => js(`return document.getElementById("note-title")?.value===""`));
  await type("note-title", title);
  await sleep(200);
  await append(text);
}
async function shot(name) {
  fs.writeFileSync(path.join(out, `${name}.png`), Buffer.from(await wd("GET", `${base}/screenshot`), "base64"));
}
const axeSource = process.env.AXE ? fs.readFileSync(process.env.AXE, "utf8") : null;
async function axe(name) {
  if (!axeSource) return;
  await js(axeSource);
  const v = await wd("POST", `${base}/execute/async`, {
    script: `const done=arguments[0];axe.run().then(r=>done(r.violations.map(v=>v.id+" ("+v.nodes.length+") "+v.nodes[0].target)))`,
    args: [],
  });
  check(`Accessibilité (axe), ${name}`, v.length === 0, v.join("; "));
}

const read = (...p) => {
  const f = path.join(...p);
  return fs.existsSync(f) ? fs.readFileSync(f, "utf8") : null;
};
const write = (text, ...p) => {
  const f = path.join(...p);
  fs.mkdirSync(path.dirname(f), { recursive: true });
  fs.writeFileSync(f, text);
};
const visible = (dir) => fs.readdirSync(dir).filter((n) => !n.startsWith(".")).sort();

let driver;
let program;
/** Affichage en liste : la liste reste visible à côté de la note ouverte. */
async function session(root) {
  await launch(root);
  await js(`localStorage.setItem("affichage","liste");location.reload()`);
  await sleep(1000);
  await wait("rechargement", () => js(`return document.querySelectorAll("nav button").length>0`), 20000);
}
async function launch(root) {
  if (process.platform === "win32") {
    // WebView2 garde son propre dossier : le pilote ne trouve pas la fenêtre
    // s'il lance l'application. On la lance, puis il s'y attache.
    driver = spawn(native, ["--port=4444"], { stdio: "ignore" });
    program = spawn(path.resolve(app), [], {
      stdio: "ignore",
      env: {
        ...process.env,
        DRAFTLOFTPAD_DATA: path.join(root, "donnees"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9222",
      },
    });
    const version = await wait("fenêtre", async () => (await fetch("http://127.0.0.1:9222/json/version")).json(), 30000);
    info("Moteur", version.Browser);
    const s = await wait("pilote", () => wd("POST", "/session", {
      capabilities: { alwaysMatch: { browserName: "webview2", "ms:edgeOptions": { debuggerAddress: "127.0.0.1:9222" } } },
    }), 20000);
    base = `/session/${s.sessionId}`;
    await wait("ouverture", () => js(`return document.querySelectorAll("nav button").length>0`), 20000);
    return;
  }
  driver = spawn("tauri-driver", native ? ["--native-driver", native] : [], {
    env: { ...process.env, DRAFTLOFTPAD_DATA: path.join(root, "donnees") },
    stdio: "ignore",
  });
  await sleep(2500);
  const s = await wd("POST", "/session", {
    capabilities: { alwaysMatch: { "tauri:options": { application: path.resolve(app) } } },
  });
  base = `/session/${s.sessionId}`;
  await wait("ouverture", () => js(`return document.querySelectorAll("nav button").length>0`), 20000);
}
async function quit() {
  try {
    await wd("DELETE", base);
  } catch {}
  program?.kill();
  driver.kill();
  await sleep(1500);
  if (process.platform === "win32") {
    for (const p of ["draftloftpad", "msedgedriver", "tauri-driver"]) {
      try {
        execSync(`taskkill /F /T /IM ${p}.exe`, { stdio: "ignore" });
      } catch {}
    }
    await sleep(1000);
  }
}
/** Redimensionne la fenêtre, ou à défaut la surface de la page (WebView2). */
async function resize(width, height) {
  if (process.platform !== "win32") return wd("POST", `${base}/window/rect`, { width, height });
  return wd("POST", `${base}/ms/cdp/execute`, {
    cmd: "Emulation.setDeviceMetricsOverride",
    params: { width, height, deviceScaleFactor: 1.5, mobile: false },
  });
}
/** La fenêtre de choix du système ne se pilote pas : la page reçoit le chemin. */
async function answerPicker(folder) {
  await js(
    `window.__fetch??=window.fetch;const chosen=arguments[0];
     window.fetch=(url,options)=>decodeURIComponent(String(url)).includes("plugin:dialog|open")
       ?Promise.resolve(new Response(JSON.stringify(chosen),{headers:{"content-type":"application/json","tauri-response":"ok"}}))
       :window.__fetch(url,options)`,
    folder,
  );
}
const dialogStatus = () => js(`return document.querySelector("dialog .status").textContent`);
async function setPhone(dir) {
  await click(btn("Réglages"));
  await answerPicker(dir);
  await click(`//dialog//button[starts-with(normalize-space(),"Choisir le dossier du téléphone") or starts-with(normalize-space(),"Changer le dossier du téléphone")]`);
  await wait("dossier du téléphone", async () => (await dialogStatus()) === "Dossier enregistré.");
  await click(btn("Fermer", "//dialog"));
}
async function addFolder(name, dir, { tags = "", inbox = "" }) {
  await click(btn("Réglages"));
  await answerPicker(dir);
  const n = (await js(`return document.querySelectorAll("form.folder").length`)) - 1;
  await type(`folder-${n}-name`, name);
  await click(`//form[h4="Nouveau dossier"]//button[starts-with(normalize-space(),"Choisir un autre dossier")]`);
  await type(`folder-${n}-inbox`, inbox);
  await type(`folder-${n}-tags`, tags);
  await click(`//form[h4="Nouveau dossier"]//button[@type="submit"]`);
  const s = await wait("dossier ajouté", async () => (await dialogStatus()).startsWith("Dossier enregistré") && dialogStatus());
  await click(btn("Fermer", "//dialog"));
  return s;
}

async function scenario(name, run) {
  if (only && !only.includes(name)) return;
  console.log(`\n== ${name}`);
  const root = fs.mkdtempSync(path.join(os.tmpdir(), `essai-${name}-`));
  const phone = path.join(root, "Quillpad");
  fs.mkdirSync(phone);
  try {
    await session(root);
    await run(root, phone);
  } catch (e) {
    check(`${name} : déroulement`, false, e.message);
    try {
      await shot(`echec-${name}`);
    } catch {}
  } finally {
    await quit();
  }
}

await scenario("accueil", async (root, phone) => {
  await shot("accueil-sans-dossier");
  await setPhone(phone);
  await axe("accueil");
  for (const [w, h] of [[1200, 800], [1200, 560], [800, 533], [900, 420], [360, 600]]) {
    await resize(w, h);
    await sleep(500);
    const r = await js(`const s=document.querySelector(".scene"),b=document.querySelector(".status-bar").getBoundingClientRect(),p=document.querySelector(".welcome p");
      const imgs=[...s.querySelectorAll("img")].filter(i=>i.getClientRects().length&&i.getBoundingClientRect().height>1).map(i=>i.getBoundingClientRect());
      return {w:innerWidth,h:innerHeight,images:imgs.length,bas:Math.round(Math.max(0,...imgs.map(i=>i.bottom))),barre:Math.round(b.top),large:document.documentElement.scrollWidth-innerWidth,defile:document.documentElement.scrollHeight-innerHeight,phrase:Math.round(p.getBoundingClientRect().bottom)}`);
    const cut = r.images > 0 && r.bas > r.barre && r.defile <= 0;
    check(`Accueil ${w} x ${h}`, !cut && r.large <= 0, JSON.stringify(r));
    await shot(`accueil-${w}x${h}`);
  }
});

await scenario("restauration", async (root, phone) => {
  const text = "« Le phare s'allume à la tombée du jour. »\nLe gardien monte l'escalier";
  const names = ["Phare", "Quai", "Digue"];
  for (const n of names) write(`${text} ${n}`, phone, `${n}.txt.txt`);
  for (let i = 1; i <= 12; i++) write(`Note ${i}`, phone, `Voisine ${i}.md`);
  await setPhone(phone);
  await sync();
  check("Lecture : les fichiers du téléphone arrivent", (await navCount("Toutes les notes")) === 15);
  for (const n of names) fs.rmSync(path.join(phone, `${n}.txt.txt`));
  await sync();
  check("Effacement du fichier : rien avant 2 minutes", (await navCount("Corbeille")) === 0);
  await sleep(125_000);
  await sync();
  check("Effacement du fichier : notes en corbeille après le délai", (await navCount("Corbeille")) === 3);

  // Ordre 1 : restaurer, synchroniser, suspendre.
  await nav("Corbeille");
  await open("Phare.txt");
  await click(btn("Restaurer"));
  await wait("restaurée", () => js(`return !!document.getElementById("note-sync")`));
  await sync();
  await toggleSync(false);
  check("Restaurer, synchroniser, suspendre : fichier présent", read(phone, "Phare.txt.md") !== null, visible(phone).filter((n) => !n.startsWith("Voisine")).join(", "));
  info("État affiché", await syncState());

  // Ordre 2 : restaurer puis suspendre, sans synchroniser.
  await open("Quai.txt");
  await click(btn("Restaurer"));
  await wait("restaurée", () => js(`return !!document.getElementById("note-sync")`));
  await toggleSync(false);
  await sync();
  check("Restaurer, suspendre, sans synchroniser : fichier présent", read(phone, "Quai.txt.md") !== null, visible(phone).filter((n) => !n.startsWith("Voisine")).join(", "));
  info("État affiché", await syncState());
  await shot("suspendue");
  await nav("Toutes les notes");
  await open("Quai.txt");
  await toggleSync(true);
  await sync();
  check("Reprise de la synchronisation : fichier présent", read(phone, "Quai.txt.md") !== null);

  // Ordre 3 : trois clics rapprochés, sans attendre l'affichage.
  await nav("Corbeille");
  await open("Digue.txt");
  await js(`const b=t=>[...document.querySelectorAll("button")].find(b=>b.textContent.trim()===t);b("Restaurer").click();b("Synchroniser").click();
    const i=setInterval(()=>{const c=document.getElementById("note-sync");if(c){clearInterval(i);c.click()}},1)`);
  await sleep(2500);
  check("Clics rapprochés : fichier présent", read(phone, "Digue.txt.md") !== null, await syncState());
  check("Restauration : textes intacts", names.every((n) => read(phone, `${n}.txt.md`) === `${text} ${n}`));
});

await scenario("corbeille", async (root, phone) => {
  write("Une ligne", phone, "Phare.txt.txt");
  await setPhone(phone);
  await sync();
  await open("Phare.txt");
  await click(btn("Mettre à la corbeille"));
  await wait("corbeille", async () => (await navCount("Corbeille")) === 1);
  await sync();
  check("Corbeille dans l'application : fichier supprimé", visible(phone).length === 0, visible(phone).join());
  await nav("Corbeille");
  await open("Phare.txt");
  await click(btn("Restaurer"));
  await wait("restaurée", async () => (await navCount("Corbeille")) === 0);
  await sync();
  check("Restaurer : fichier de retour", read(phone, "Phare.txt.md") === "Une ligne", visible(phone).join());
  await nav("Toutes les notes");
  await open("Phare.txt");
  await click(btn("Mettre à la corbeille"));
  await wait("corbeille", async () => (await navCount("Corbeille")) === 1);
  await sync();
  await nav("Corbeille");
  await open("Phare.txt");
  await click(btn("Supprimer définitivement..."));
  await shot("suppression-definitive");
  await click(btn("Supprimer la note", "//dialog"));
  await wait("supprimée", async () => (await navCount("Corbeille")) === 0);
  await sync();
  check("Suppression définitive : ni note ni fichier", (await navCount("Toutes les notes")) === 0 && visible(phone).length === 0);
});

await scenario("conflit", async (root, phone) => {
  for (const n of ["Deux", "Ici", "Fichier"]) write("Texte commun\n", phone, `${n}.txt.md`);
  await setPhone(phone);
  await sync();
  for (const n of ["Deux", "Ici", "Fichier"]) {
    await open(`${n}.txt`);
    await toggleSync(false);
    await append("Version ordinateur");
    write("Texte commun\nVersion téléphone\n", phone, `${n}.txt.md`);
    await sync();
    check(`Conflit « ${n} » : rien ne bouge pendant la suspension`, read(phone, `${n}.txt.md`).includes("Version téléphone") && (await navCount("À trancher")) === 0);
    await toggleSync(true);
    const message = await sync();
    check(`Conflit « ${n} » : annoncé`, (await js(`return document.getElementById("conflict-title")?.textContent`)) === "Cette note existe en deux versions", message);
    if (n === "Deux") {
      await js(`document.getElementById("conflict-title").scrollIntoView()`);
      await shot("conflit");
      await axe("conflit");
    }
    const label = { Deux: "Garder les deux", Ici: "Garder la version de l’application", Fichier: "Garder l’autre version" }[n];
    await click(btn(label));
    await wait("choix", async () => (await navCount("À trancher")) === 0);
    await sync();
  }
  check("Garder l'application : fichier réécrit", read(phone, "Ici.txt.md") === "Texte commun\nVersion ordinateur", JSON.stringify(read(phone, "Ici.txt.md")));
  await open("Fichier.txt");
  check("Garder l'autre : la note prend le texte du fichier", (await js(`return document.getElementById("note-text").value`)).includes("Version téléphone"));
  await click(btn("Anciennes versions..."));
  const old = await wait("anciennes versions", () => js(`return document.querySelector("dialog pre")?.textContent`));
  check("Garder l'autre : le texte écarté est dans les anciennes versions", old.includes("Version ordinateur"));
  await click(btn("Fermer", "//dialog"));
  await sleep(31_000);
  await sync();
  check("Garder les deux : premier fichier", read(phone, "Deux.txt.md")?.includes("Version ordinateur") === true);
  const second = visible(phone).find((n) => n.startsWith("Deux.txt (autre version)"));
  check("Garder les deux : second fichier", second !== undefined && read(phone, second).includes("Version téléphone"), visible(phone).join(", "));
  info("Notes", (await list()).join(" / "));
});

await scenario("locale", async (root, phone) => {
  await setPhone(phone);
  await create("Brouillon", "Première ligne");
  await sync();
  check("Nouvelle note : pas de fichier avant 30 secondes", read(phone, "Brouillon.md") === null);
  await sleep(31_000);
  await sync();
  check("Nouvelle note : fichier écrit après la pause", read(phone, "Brouillon.md") === "Première ligne");
  await openSync();
  await click(btn("Garder seulement dans draftLoftPad"));
  await shot("garder-ici");
  await click(btn("Supprimer le fichier", "//dialog"));
  await wait("fichier supprimé", () => read(phone, "Brouillon.md") === null);
  // Le fichier part avant que la liste soit redessinée.
  const kept = await wait("liste à jour", async () => (await list())[0]?.includes("seulement ici") && list());
  check("Garder ici : fichier supprimé, note présente", true, kept.join());
  await append("\nDeuxième ligne");
  await sync();
  await sleep(31_000);
  await sync();
  check("Garder ici : aucune écriture ensuite", visible(phone).length === 0);
  await openSync();
  await click(btn("Déplacer"));
  await wait("déplacée", () => read(phone, "Brouillon.md") !== null);
  check("Déplacer : fichier complet", read(phone, "Brouillon.md") === "Première ligne\nDeuxième ligne", JSON.stringify(read(phone, "Brouillon.md")));
  info("État affiché", await syncState());
});

await scenario("tags", async (root, phone) => {
  const sparks = path.join(root, "Atelier", "Étincelles");
  const tech = path.join(root, "Note Tech");
  fs.mkdirSync(sparks, { recursive: true });
  fs.mkdirSync(path.join(tech, "Projets"), { recursive: true });
  write("Ancienne note du coffre", tech, "Projets", "Ancienne.md");
  await setPhone(phone);
  info("Réponse au dossier Étincelles", await addFolder("Étincelles", sparks, { tags: "ecriture" }));
  info("Réponse au dossier Note Tech", await addFolder("Note Tech", tech, { tags: "tech", inbox: "Inbox" }));
  await create("Idée", "Un phare sans mer #ecriture");
  await create("Courses", "Du pain");
  await create("Serveur", "Purger le cache #tech");
  write("Une île #Écriture", phone, "Du téléphone.md");
  await sleep(31_000);
  await sync();
  check("#ecriture : dans Étincelles", visible(sparks).includes("Idée.md"), visible(sparks).join(", "));
  check("#ecriture : pas dans Quillpad", !visible(phone).includes("Idée.md"), visible(phone).join(", "));
  check("Sans tag : dans Quillpad", read(phone, "Courses.md") === "Du pain");
  check("Sans tag : pas dans Étincelles", !visible(sparks).includes("Courses.md"));
  check("Première fois : la note reste sur le téléphone, une question est posée", visible(phone).includes("Du téléphone.md") && !visible(sparks).includes("Du téléphone.md"));
  await shot("accord");
  await axe("accord");
  await click(btn("Déplacer vers « Étincelles »", '//*[@id="notices"]'));
  await wait("départ du téléphone", () => !visible(phone).includes("Du téléphone.md"));
  check("Après accord : un seul fichier, dans Étincelles", read(sparks, "Du téléphone.md") === "Une île #Écriture");
  await sync();
  check("Après accord : la question ne revient pas", (await js(`return document.getElementById("notices").textContent`)) === "");
  write("Une île #Écriture\nVue du téléphone", phone, "Du téléphone.md");
  await sync();
  await wait("fichier revenu réuni", () => !visible(phone).includes("Du téléphone.md"));
  check("Fichier recréé par le téléphone : texte repris, pas de seconde note", read(sparks, "Du téléphone.md").includes("Vue du téléphone") && (await list()).filter((n) => n.startsWith("Du téléphone")).length === 1, (await list()).join(" / "));
  write("Une île", sparks, "Du téléphone.md");
  await sync();
  await sleep(31_000);
  await sync();
  check("Tag retiré : retour dans Quillpad", read(phone, "Du téléphone.md") === "Une île" && read(sparks, "Du téléphone.md") === null);
  check("Inbox : créé et rempli", read(tech, "Inbox", "Serveur.md") === "Purger le cache #tech");
  check("Coffre entier : anciennes notes ni importées ni modifiées", read(tech, "Projets", "Ancienne.md") === "Ancienne note du coffre" && !(await list()).some((n) => n.startsWith("Ancienne")));
  fs.renameSync(path.join(tech, "Inbox", "Serveur.md"), path.join(tech, "Projets", "Serveur.md"));
  await sync();
  await open("Serveur");
  await append("\nPuis redémarrer");
  await sync();
  check("Fichier trié hors d'Inbox : suivi à sa nouvelle place", read(tech, "Projets", "Serveur.md") === "Purger le cache #tech\nPuis redémarrer" && read(tech, "Inbox", "Serveur.md") === null);
  write("Un phare sans mer #ecriture\nVu dans Obsidian", sparks, "Idée.md");
  await sync();
  await open("Idée");
  check("Changement fait dans Obsidian : reçu", (await js(`return document.getElementById("note-text").value`)).includes("Vu dans Obsidian"));
  await shot("tags");
  await axe("note ouverte");
  await click(btn("Réglages"));
  await sleep(300);
  await axe("réglages");
  await shot("reglages");
  await click(btn("Fermer", "//dialog"));
});

await scenario("apparence", async (root) => {
  const windows = process.platform === "win32";
  const dark = () => js(`return matchMedia("(prefers-color-scheme: dark)").matches`);
  const back = () => js(`return getComputedStyle(document.body).backgroundColor`);
  const native_ = async () => (/\((\d+)/.exec(await back())[1] > 128 ? "light" : "dark");
  /** Couleur de la barre de titre, demandée à Windows (attribut 20 de DWM). */
  const bar = () => {
    if (!windows) return "sans objet";
    const ps = `Add-Type -Name D -Namespace W -MemberDefinition '[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int s);'; $v=0; $h=(Get-Process draftloftpad | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1).MainWindowHandle; [void][W.D]::DwmGetWindowAttribute($h,20,[ref]$v,4); $v`;
    return execSync("pwsh -NoProfile -EncodedCommand " + Buffer.from(ps, "utf16le").toString("base64")).toString().trim() === "0" ? "light" : "dark";
  };
  const set = async (value) => {
    await click(btn("Réglages"));
    await js(`const s=document.getElementById("theme");s.value=arguments[0];s.dispatchEvent(new Event("change",{bubbles:true}))`, value);
    await click(btn("Fermer", "//dialog"));
    await sleep(700);
  };
  const system = { theme: await native_(), dark: await dark(), back: await back(), bar: bar() };
  info("Thème du système", JSON.stringify(system));
  const allowed = await wd("POST", `${base}/execute/async`, {
    script: `const done=arguments[0];window.__TAURI_INTERNALS__.invoke("plugin:window|set_theme",{label:"main",value:null}).then(()=>done("accepté"),e=>done("refusé : "+e))`,
    args: [],
  });
  check("Changer le thème de la fenêtre : droit accordé", allowed === "accepté", allowed);
  for (const theme of ["dark", "light"]) {
    await set(theme);
    const got = await native_();
    check(`Thème ${theme} : la fenêtre suit`, got === theme && (!windows || bar() === theme), `${got}, barre ${bar()}, fond ${await back()}`);
    await axe(`thème ${theme}`);
    await shot(`theme-${theme}`);
  }
  const other = system.theme === "dark" ? "light" : "dark";
  await set(other);
  if (windows) {
    await quit();
    await launch(root);
  } else {
    await js(`location.reload()`);
    await sleep(1500);
  }
  await wait("réouverture", () => js(`return document.querySelectorAll("nav button").length>0`), 20000);
  await sleep(500);
  check(`Thème gardé ${windows ? "après réouverture" : "après rechargement"}`, (await native_()) === other, `${await native_()}, barre ${bar()}`);
  await set("auto");
  check("Automatique : retour au thème du système", (await native_()) === system.theme && (await back()) === system.back && bar() === system.bar, `${await native_()}, barre ${bar()}, fond ${await back()}`);
  await click(btn("Licence GPL v3"));
  const text = await wait("licence", () => js(`return document.querySelector("dialog pre.licence")?.textContent`));
  check("Licence : texte complet, sans connexion", text.length > 30000 && text.includes("GNU GENERAL PUBLIC LICENSE"), `${text.length} signes`);
  await axe("licences");
  await shot("licence");
  await click(btn("Fermer", "//dialog"));
});

await scenario("grille", async (root, phone) => {
  const sparks = path.join(root, "Étincelles");
  fs.mkdirSync(sparks);
  for (let i = 1; i <= 8; i++) write(`Texte ${i}\nSuite de la note ${i}`, phone, `Note ${i}.md`);
  await setPhone(phone);
  info("Dossier Étincelles", await addFolder("Étincelles", sparks, { tags: "ecriture" }));
  await sync();
  await js(`localStorage.setItem("affichage","grille");location.reload()`);
  await sleep(1000);
  await wait("grille", async () => (await list()).length === 8);
  const columns = await js(`return new Set([...document.querySelectorAll("#notes-list li")].map(l=>Math.round(l.getBoundingClientRect().left))).size`);
  check("Grille : plusieurs colonnes", columns > 1, String(columns));
  await axe("grille");
  await shot("grille");
  await open("Note 1");
  await shot("grille-note");
  await axe("note en grille");
  await click(btn("Changer la couleur...", "//main"));
  await click(`//dialog//label[@for="color-teal"]`);
  await axe("couleurs");
  await click(btn("Fermer", "//dialog"));
  const before = read(phone, "Note 1.md");
  await sync();
  check("Couleur : fichier intact", read(phone, "Note 1.md") === before);
  await click(btn("Retour aux notes"));
  check("Couleur : gardée dans la grille", await wait("couleur", () => js(`return [...document.querySelectorAll("#notes-list button")].find(b=>b.querySelector("strong").textContent==="Note 1")?.dataset.color==="teal"`)));

  // La case, sur une note du téléphone : question la première fois.
  const box = `//input[starts-with(@id,"send-")]`;
  await open("Note 2");
  await click(box);
  await wait("question", () => js(`return document.getElementById("notices").textContent.includes("Étincelles")`));
  check("Case : rien ne bouge avant l'accord", visible(phone).includes("Note 2.md") && visible(sparks).length === 0);
  await click(btn("Déplacer vers « Étincelles »", '//*[@id="notices"]'));
  await wait("déplacement", () => visible(sparks).includes("Note 2.md") && !visible(phone).includes("Note 2.md"));
  check("Case cochée : un seul fichier, dans Étincelles", true);
  await sleep(500);
  await shot("grille-case");
  await click(box);
  await wait("retour", () => visible(phone).includes("Note 2.md") && !visible(sparks).includes("Note 2.md"));
  check("Case décochée : retour dans Quillpad", true);
  await sleep(500);
  await click(box);
  await wait("second départ", () => visible(sparks).includes("Note 2.md") && !visible(phone).includes("Note 2.md"));
  check("Case cochée de nouveau : départ sans question", (await js(`return document.getElementById("notices").textContent`)) === "");
  const all = [...visible(phone), ...visible(sparks)];
  check("Aucun doublon : 8 notes, 8 fichiers", all.length === 8 && new Set(all).size === 8, all.join(", "));
});

await scenario("nonsync", async (root, phone) => {
  write("A", phone, "À jour.md");
  write("S", phone, "Suspendue.md");
  write("L", phone, "Locale.md");
  await setPhone(phone);
  await sync();
  check("Tout est à jour : pas de rubrique", (await navCount("Non synchronisées")) === 0);
  await open("Suspendue");
  await toggleSync(false);
  await open("Locale");
  await openSync();
  await click(btn("Garder seulement dans draftLoftPad"));
  await click(btn("Supprimer le fichier", "//dialog"));
  await wait("locale", () => read(phone, "Locale.md") === null);
  await click(btn("Créer une note"));
  await sleep(500);
  await create("En attente", "Bientôt");
  await sync();
  await nav("Non synchronisées");
  await sleep(500);
  const rows = await list();
  for (const [title, label] of [["Sans titre", "à titrer"], ["Suspendue", "synchronisation suspendue"], ["Locale", "seulement ici"], ["En attente", "pas encore écrite"]]) {
    check(`Non synchronisées : ${title}`, rows.some((r) => r.startsWith(title) && r.includes(label)));
  }
  check("Non synchronisées : pas la note à jour", !rows.some((r) => r.startsWith("À jour")), rows.join(" / "));
  await shot("non-synchronisees");
  await axe("non synchronisées");
});

await scenario("case", async (root, phone) => {
  write("Un gardien", phone, "Phare.md");
  await setPhone(phone);
  await click(btn("Réglages"));
  await type("tag-box-tag", "#ecriture");
  await type("tag-box-name", "Étincelles");
  await click(btn("Enregistrer la case"));
  await wait("case enregistrée", async () => (await dialogStatus()) === "Case enregistrée.");
  await axe("réglages, case");
  await shot("case-1-reglages");
  await click(btn("Fermer", "//dialog"));
  await sync();
  await open("Phare");
  const label = await js(`return document.querySelector("label[for=tag-box]")?.textContent??document.getElementById("tag-box").labels[0].textContent`);
  check("Libellé de la case", label.includes("Afficher dans Étincelles (#ecriture)"), label);
  await click(`//input[@id="tag-box"]`);
  await wait("tag dans le texte", () => js(`return document.getElementById("note-text").value.endsWith("#ecriture")`));
  await shot("case-2-cochee");
  await axe("note, case cochée");
  await wait("fichier", async () => { await sync(); return read(phone, "Phare.md") === "Un gardien\n\n#ecriture"; }, 60000);
  check("Tag écrit dans le fichier, sans le déplacer", visible(phone).join() === "Phare.md", read(phone, "Phare.md"));
  await click(`//input[@id="tag-box"]`);
  await wait("retour", async () => { await sync(); return read(phone, "Phare.md") === "Un gardien"; }, 60000);
  check("Tag retiré du fichier", visible(phone).join() === "Phare.md");
});

/** Mise à jour : un serveur local tient lieu de GitHub, avec une clé jetable. */
if (process.env.MAJ) await scenario("maj", async (root) => {
  const { createServer } = await import("node:http");
  const dir = process.env.MAJ;
  const name = fs.readdirSync(dir).find((n) => !n.endsWith(".sig"));
  const file = fs.readFileSync(path.join(dir, name));
  const signature = read(dir, `${name}.sig`);
  const key = process.platform === "win32" ? "windows-x86_64" : "linux-x86_64";
  let answer = null;
  let damaged = false;
  let requests = [];
  const server = createServer((req, res) => {
    requests.push(`${req.method} ${req.url} ${JSON.stringify(req.headers)}`);
    if (req.url === "/paquet") {
      const body = Buffer.from(file);
      if (damaged) body[body.length - 1] ^= 1;
      return void res.end(body);
    }
    if (!answer) return void res.writeHead(404).end();
    res.setHeader("content-type", "application/json");
    res.end(JSON.stringify(answer));
  }).listen(8123, "127.0.0.1");
  const offer = (version) => ({ version, notes: "- Première nouveauté\n- Deuxième nouveauté", platforms: { [key]: { url: "http://127.0.0.1:8123/paquet", signature } } });
  const state = () => js(`return document.querySelector("dialog [role=status]").textContent`);
  const search = async (expected) => {
    await click(btn("Mise à jour"));
    await click(btn("Rechercher une mise à jour"));
    return wait(expected, async () => (await state()).includes(expected) && state(), 30000);
  };
  const credits = await js(`return document.querySelector("footer.credits").textContent.replace(/\\s+/g," ")`);
  check("Quillpad cité en bas de la fenêtre", credits.includes("Inspiré de Quillpad"), credits);
  await sleep(2000);
  check("Aucune requête sans clic", requests.length === 0);
  await click(btn("Mise à jour"));
  await shot("maj-1-ouverture");
  await axe("mise à jour");
  await click(btn("Fermer", "//dialog"));
  info("Rien de publié", await search("aucune version"));
  await click(btn("Fermer", "//dialog"));
  answer = offer("0.2.0");
  info("Même version", await search("dernière version"));
  await click(btn("Fermer", "//dialog"));
  info("Requête", requests.at(-1));
  await create("Avant la mise à jour", "Première ligne");
  answer = offer("0.2.1");
  await search("0.2.1 est disponible");
  await shot("maj-2-disponible");
  await axe("version disponible");
  if (process.platform !== "win32") {
    check("Linux : ouvre la page de téléchargement", await js(`return [...document.querySelectorAll("dialog button")].some(b=>b.textContent==="Ouvrir la page de téléchargement")`));
    server.close();
    return;
  }
  damaged = true;
  await click(btn("Installer la version 0.2.1"));
  info("Paquet modifié", await wait("refus", async () => (await state()).includes("signature") && state(), 60000));
  check("Paquet modifié refusé", true);
  await click(btn("Fermer", "//dialog"));
  answer = offer("0.2.2");
  damaged = false;
  await search("0.2.2 est disponible");
  await click(btn("Installer la version 0.2.2"));
  info("Numéro annoncé différent du numéro signé", await wait("refus", async () => (await state()).includes("signature") && state(), 60000));
  check("Numéro falsifié refusé", true);
  await click(btn("Fermer", "//dialog"));
  answer = offer("0.2.1");
  const e = await find(`//*[@id="note-text"]`);
  await js(`const t=document.getElementById("note-text");t.focus();t.setSelectionRange(t.value.length,t.value.length)`);
  await wd("POST", `${base}/element/${e}/value`, { text: "\uE007Tapé juste avant" });
  await search("0.2.1 est disponible");
  await click(btn("Installer la version 0.2.1"));
  const ps = (c) => execSync(`powershell -NoProfile -Command "${c}"`, { encoding: "utf8" }).trim();
  const old = program.pid;
  const fresh = await wait("installation", () => {
    const v = ps(`(Get-Item '${path.resolve(app)}').VersionInfo.ProductVersion`);
    const pids = ps(`(Get-Process draftloftpad -ErrorAction SilentlyContinue).Id`).split(/\s+/).filter(Boolean);
    return v.startsWith("0.2.1") && pids.length && !pids.includes(String(old)) && `${v}, processus ${old} puis ${pids}`;
  }, 120000);
  check("Installée puis relancée seule", true, fresh);
  await sleep(4000);
  await quit();
  await session(root);
  await click(btn("Mise à jour"));
  const text = await js(`return document.querySelector("dialog").textContent`);
  check("Nouvelle version en place", text.includes("Version installée : 0.2.1"), text.slice(0, 60));
  await click(btn("Fermer", "//dialog"));
  await open("Avant la mise à jour");
  const kept = await js(`return document.getElementById("note-text").value`);
  check("Saisie en cours gardée", kept === "Première ligne\nTapé juste avant", JSON.stringify(kept));
  server.close();
});

fs.writeFileSync(path.join(out, "resultats.json"), JSON.stringify({ systeme: `${os.type()} ${os.release()}`, results }, null, 1));
const failed = results.filter((r) => !r.ok);
console.log(`\n${results.length - failed.length} réussis, ${failed.length} en échec`);
process.exitCode = failed.length ? 1 : 0;
