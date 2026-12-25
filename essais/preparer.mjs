// Réglages d'essai : port du pilote, clé jetable et serveur local.
import { readFileSync, writeFileSync } from "node:fs";
const conf = JSON.parse(readFileSync("essais/conf.json", "utf8"));
conf.plugins = { updater: { pubkey: readFileSync("cle/k.pub", "utf8").trim(), dangerousInsecureTransportProtocol: true, endpoints: ["http://127.0.0.1:8123/latest.json"] } };
writeFileSync("essais/ancien.json", JSON.stringify(conf));
writeFileSync("essais/nouveau.json", JSON.stringify({ ...conf, version: "0.2.1" }));
