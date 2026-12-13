#!/usr/bin/env node
// Ed25519 signing of server release files (ADR-0011): SHA256SUMS → SHA256SUMS.sig, verified by `blopctl self-verify`.
//   node tools/release_sign.mjs keygen              → prints SECRET (base64 seed, for the BLOPCTL_SIGNING_KEY secret) and PUBLIC
//   node tools/release_sign.mjs sign <file>         → <file>.sig (base64 signature); key from env BLOPCTL_SIGNING_KEY
//   node tools/release_sign.mjs pubkey              → public key (base64 raw, BLOPCTL_RELEASE_PUBKEY) of env BLOPCTL_SIGNING_KEY
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const PKCS8_PREFIX = Buffer.from("302e020100300506032b657004220420", "hex");
const die = (m) => { console.error(m); process.exit(1); };

function keyFromEnv() {
  const seed = Buffer.from((process.env.BLOPCTL_SIGNING_KEY ?? "").trim(), "base64");
  if (seed.length !== 32) die("BLOPCTL_SIGNING_KEY: base64 of a 32-byte Ed25519 seed expected");
  return createPrivateKey({ key: Buffer.concat([PKCS8_PREFIX, seed]), format: "der", type: "pkcs8" });
}
const publicRaw = (priv) => createPublicKey(priv).export({ format: "der", type: "spki" }).subarray(-32).toString("base64");

const [cmd, file] = process.argv.slice(2);
if (cmd === "keygen") {
  const { privateKey } = generateKeyPairSync("ed25519");
  const seed = privateKey.export({ format: "der", type: "pkcs8" }).subarray(-32).toString("base64");
  console.log(`SECRET ${seed}\nPUBLIC ${publicRaw(privateKey)}`);
} else if (cmd === "sign" && file) {
  writeFileSync(`${file}.sig`, sign(null, readFileSync(file), keyFromEnv()).toString("base64") + "\n");
} else if (cmd === "pubkey") {
  console.log(publicRaw(keyFromEnv()));
} else {
  die("usage: release_sign.mjs keygen | sign <file> | pubkey");
}
