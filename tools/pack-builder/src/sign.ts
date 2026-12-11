import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign, verify, type KeyObject } from "node:crypto";

// Raw Ed25519 keys ↔ Node KeyObjects. SPKI DER prefix for a 32-byte Ed25519 public key.
const SPKI_PREFIX = Buffer.from("302a300506032b6570032100", "hex");

export interface CatalogSignature {
  alg: "ed25519";
  keyId: string;
  sig: string;
}

export function rawPublicKey(key: KeyObject): Buffer {
  const pub = key.type === "public" ? key : createPublicKey(key);
  const der = pub.export({ format: "der", type: "spki" });
  return der.subarray(der.length - 32);
}

export function publicKeyFromRaw(raw: Buffer): KeyObject {
  if (raw.length !== 32) throw new Error("Ed25519 public key must be 32 bytes");
  return createPublicKey({ key: Buffer.concat([SPKI_PREFIX, raw]), format: "der", type: "spki" });
}

/** keyId = first 8 bytes of sha256(raw public key), hex (ADR-0006). */
export function keyId(rawPub: Buffer): string {
  return createHash("sha256").update(rawPub).digest("hex").slice(0, 16);
}

export function generateSigningKey(): { privatePem: string; publicRaw: Buffer } {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  return {
    privatePem: privateKey.export({ format: "pem", type: "pkcs8" }).toString(),
    publicRaw: rawPublicKey(publicKey),
  };
}

export function signCatalog(catalogBytes: Buffer, privatePem: string): CatalogSignature {
  const key = createPrivateKey(privatePem);
  const pub = rawPublicKey(key);
  return { alg: "ed25519", keyId: keyId(pub), sig: sign(null, catalogBytes, key).toString("base64") };
}

/** Verifies against a set of trusted raw public keys (selected by keyId). */
export function verifyCatalog(catalogBytes: Buffer, signature: CatalogSignature, trusted: Buffer[]): boolean {
  if (signature.alg !== "ed25519") return false;
  const pub = trusted.find((k) => keyId(k) === signature.keyId);
  if (!pub) return false;
  return verify(null, catalogBytes, publicKeyFromRaw(pub), Buffer.from(signature.sig, "base64"));
}

/** Parses a public key file: base64 of the raw 32 bytes, '#' comment lines ignored. */
export function parsePublicKeyFile(text: string): Buffer {
  const line = text.split("\n").map((l) => l.trim()).find((l) => l && !l.startsWith("#"));
  if (!line) throw new Error("no key in public key file");
  return Buffer.from(line, "base64");
}
