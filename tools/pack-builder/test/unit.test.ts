import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { forgeFromPromos, forgeShort, forgeSupported, neoforgePrefix } from "../src/minecraft.ts";
import { loadConfig } from "../src/config.ts";
import { tomlInline } from "../src/pack.ts";
import { generateSigningKey, keyId, parsePublicKeyFile, signCatalog, verifyCatalog } from "../src/sign.ts";
import { bumpVersion, globToRegExp } from "../src/util.ts";

const examples = join(loadConfig({}).schemasDir, "examples");

describe("catalog signature (ADR-0006)", () => {
  const pub = parsePublicKeyFile(readFileSync(join(examples, "example-public-key.txt"), "utf8"));
  const catalog = readFileSync(join(examples, "catalog.json"));
  const sig = JSON.parse(readFileSync(join(examples, "catalog.json.sig"), "utf8"));

  it("verifies the example catalog with the example key", () => {
    expect(keyId(pub)).toBe("8e646969fad3880f");
    expect(verifyCatalog(catalog, sig, [pub])).toBe(true);
  });

  it("rejects a modified catalog and unknown keys", () => {
    const tampered = Buffer.from(catalog.toString().replace('"serial": 42', '"serial": 41'));
    expect(verifyCatalog(tampered, sig, [pub])).toBe(false);
    expect(verifyCatalog(catalog, sig, [generateSigningKey().publicRaw])).toBe(false);
  });

  it("signs and verifies with a fresh key", () => {
    const { privatePem, publicRaw } = generateSigningKey();
    const s = signCatalog(Buffer.from("{}"), privatePem);
    expect(s.keyId).toBe(keyId(publicRaw));
    expect(s.sig).toMatch(/^[A-Za-z0-9+/]{86}==$/);
    expect(verifyCatalog(Buffer.from("{}"), s, [publicRaw])).toBe(true);
  });
});

describe("helpers", () => {
  it("bumps versions", () => {
    expect(bumpVersion("0.0.0", "patch")).toBe("1.0.0");
    expect(bumpVersion("1.4.2", "patch")).toBe("1.4.3");
    expect(bumpVersion("1.4.2", "minor")).toBe("1.5.0");
    expect(bumpVersion("1.4.2", "major")).toBe("2.0.0");
  });

  it("matches globs", () => {
    expect(globToRegExp("config/blop/**").test("config/blop/a/b.json")).toBe(true);
    expect(globToRegExp("config/*.json").test("config/a/b.json")).toBe(false);
    expect(globToRegExp("options.txt").test("options_txt")).toBe(false);
  });

  it("writes inline TOML", () => {
    expect(tomlInline({ default: false, description: { pl: "Ą \"x\"", en: "A" } })).toBe(
      '{ default = false, description = { pl = "Ą \\"x\\"", en = "A" } }',
    );
  });
});

describe("forge versions", () => {
  it("prefers the recommended build and normalises full versions", () => {
    const promos = { "1.20.1-latest": "47.4.29", "1.20.1-recommended": "47.4.28", "1.21.5-latest": "55.0.1" };
    expect(forgeFromPromos(promos, "1.20.1")).toBe("47.4.28");
    expect(forgeFromPromos(promos, "1.21.5")).toBe("55.0.1");
    expect(forgeFromPromos(promos, "1.7.10")).toBeUndefined();
    expect(forgeShort("1.20.1", "1.20.1-47.3.0")).toBe("47.3.0");
    expect(forgeShort("1.20.1", "47.3.0")).toBe("47.3.0");
  });
  it("supports Minecraft 1.12.2 and newer", () => {
    expect(forgeSupported("1.12.2")).toBe(true);
    expect(forgeSupported("1.12.1")).toBe(false);
    expect(forgeSupported("1.8.9")).toBe(false);
    expect(forgeSupported("1.20.1")).toBe(true);
    expect(forgeSupported("26.1")).toBe(true);
  });
});

describe("neoforgePrefix", () => {
  it("maps Minecraft versions to NeoForge version prefixes", () => {
    expect(neoforgePrefix("1.21.1")).toBe("21.1.");
    expect(neoforgePrefix("1.21")).toBe("21.0.");
    expect(neoforgePrefix("26.1")).toBe("26.1.");
  });
});
