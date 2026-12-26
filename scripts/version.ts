/**
 * Prépare la publication d'une version.
 *
 *   node scripts/version.ts verifier           contrôle les numéros et la clé publique
 *   node scripts/version.ts decrire <dossier>  écrit notes.md et latest.json
 *
 * `latest.json` est le fichier que l'application lit quand on cherche une mise
 * à jour : une adresse et une signature par système.
 */
import { createHash, createPublicKey, verify } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { argv } from "node:process";

const RELEASES = "https://github.com/lagenceoueb/quillnotepad/releases/download";

/** Fin du nom de chaque paquet, et systèmes qu'il met à jour. */
const PACKAGES = [
  ["-setup.exe", ["windows-x86_64"]],
  [".app.tar.gz", ["darwin-x86_64", "darwin-aarch64"]],
  [".deb", ["linux-x86_64"]],
] as const;

/** En-tête DER d'une clé publique Ed25519. */
const ED25519_DER = Buffer.from("302a300506032b6570032100", "hex");

export interface Sources {
  packageJson: string;
  cargoToml: string;
  changelog: string;
}

/** Numéro commun aux deux programmes. Refuse des numéros différents. */
export function currentVersion({ packageJson, cargoToml }: Sources): string {
  const { version } = JSON.parse(packageJson) as { version: string };
  const cargo = /^version = "(.+)"$/m.exec(cargoToml)?.[1];
  if (cargo !== version) {
    throw new Error(`package.json annonce ${version}, Cargo.toml ${cargo ?? "aucune version"}.`);
  }
  return version;
}

/** Texte du journal pour une version. */
export function releaseNotes(changelog: string, version: string): string {
  const section = changelog.split(/^## /m).find((part) => part.split(/\s/, 1)[0] === version);
  const notes = section?.slice(section.indexOf("\n")).trim();
  if (!notes) throw new Error(`CHANGELOG.md ne décrit pas la version ${version}.`);
  return notes;
}

/**
 * La signature vient-elle de la clé inscrite dans l'application ? Sinon, les
 * applications déjà installées refuseraient la mise à jour.
 */
export function isSignedBy(pubkey: string, signature: string, file: Buffer): boolean {
  // Format minisign, encodé en base64 par Tauri : un commentaire, puis les
  // données (algorithme sur 2 octets, numéro de clé sur 8, contenu).
  const payload = (text: string): Buffer =>
    Buffer.from(Buffer.from(text, "base64").toString().split("\n")[1] ?? "", "base64");
  const key = payload(pubkey);
  const signed = payload(signature);
  if (!key.subarray(2, 10).equals(signed.subarray(2, 10))) return false;
  return verify(
    null,
    createHash("blake2b512").update(file).digest(),
    createPublicKey({
      key: Buffer.concat([ED25519_DER, key.subarray(10)]),
      format: "der",
      type: "spki",
    }),
    signed.subarray(10),
  );
}

function read(path: string): string {
  return readFileSync(path, "utf8");
}

function publicKey(): string {
  const config = JSON.parse(read("src-tauri/tauri.conf.json")) as {
    plugins: { updater: { pubkey: string } };
  };
  const { pubkey } = config.plugins.updater;
  if (!pubkey) throw new Error("La clé publique manque dans src-tauri/tauri.conf.json.");
  return pubkey;
}

function describe(folder: string, version: string, notes: string): void {
  const names = readdirSync(folder);
  const platforms = Object.fromEntries(
    PACKAGES.flatMap(([suffix, systems]) => {
      const name = names.find((candidate) => candidate.endsWith(suffix));
      if (!name) throw new Error(`Aucun fichier *${suffix} dans ${folder}.`);
      const signature = read(join(folder, `${name}.sig`));
      if (!isSignedBy(publicKey(), signature, readFileSync(join(folder, name)))) {
        throw new Error(`${name} n'est pas signé avec la clé de l'application.`);
      }
      const url = `${RELEASES}/v${version}/${name}`;
      return systems.map((system) => [system, { url, signature }]);
    }),
  );
  const latest = { version, notes, pub_date: new Date().toISOString(), platforms };
  writeFileSync(join(folder, "latest.json"), `${JSON.stringify(latest, null, 2)}\n`);
  writeFileSync(join(folder, "notes.md"), `${notes}\n`);
}

if (import.meta.main) {
  const sources: Sources = {
    packageJson: read("package.json"),
    cargoToml: read("Cargo.toml"),
    changelog: read("CHANGELOG.md"),
  };
  const version = currentVersion(sources);
  const notes = releaseNotes(sources.changelog, version);
  const [, , action, folder] = argv;
  if (action === "verifier") {
    publicKey();
    console.log(version);
  } else if (action === "decrire" && folder) {
    describe(folder, version, notes);
  } else {
    throw new Error("Action attendue : verifier, ou decrire <dossier>.");
  }
}
