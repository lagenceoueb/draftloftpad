// @vitest-environment node
import { readFileSync } from "node:fs";

import { expect, it } from "vitest";

import { currentVersion, isSignedBy, releaseNotes } from "../../scripts/version";

const sources = {
  packageJson: readFileSync("package.json", "utf8"),
  cargoToml: readFileSync("Cargo.toml", "utf8"),
  changelog: readFileSync("CHANGELOG.md", "utf8"),
};

it("donne le même numéro partout et décrit la version dans le journal", () => {
  const version = currentVersion(sources);
  expect(releaseNotes(sources.changelog, version)).not.toBe("");
  expect(() => currentVersion({ ...sources, packageJson: '{"version":"9.9.9"}' })).toThrow("9.9.9");
  expect(() => releaseNotes(sources.changelog, "9.9.9")).toThrow("9.9.9");
});

it("reconnaît un paquet signé avec la clé de l’application", () => {
  // Clé fabriquée pour ce test, sans autre usage.
  const pubkey =
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDEzNTJBNEI2N0IxMDQxNzQKUldSMFFSQjd0cVJTRTk2VkJHZ09NTnY4b0ZhQi9aYy9Ud1Vnbjc4SjVNcThGS0tvWXpqNWtGK2oK";
  const signature =
    "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSMFFSQjd0cVJTRTJiSGVWMDJrRTMvbHQxNjVjaE5ENDk4Q0dkWitaRi9PcnVhZ2J6Slg3OWl1QjZuRWNMSmVMWnRMMktYT0pxWmxqOGpqS1FjaENtd21TWVQ5NXYxOFFzPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MjE2MDgwCWZpbGU6cAl2ZXJzaW9uOjAuMC4wClpqOFFRSWZNWFhxN280NDluSGtUeUE3YzE2MDhEcFVNb0VmcFpRcWRNR0tvdHM0K1VHaEluM01KSjBFcVJOQWxGTDVzbzNKbE1WalJKcVVudWJLbkJRPT0K";
  const file = Buffer.from("paquet");
  expect(isSignedBy(pubkey, signature, file)).toBe(true);
  expect(isSignedBy(pubkey, signature, Buffer.from("autre"))).toBe(false);
});
