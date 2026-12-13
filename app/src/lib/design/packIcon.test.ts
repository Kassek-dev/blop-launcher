import { describe, expect, it } from "vitest";
import { packIcon, packIconPixels } from "./packIcon";

describe("generated pack icon (F-41)", () => {
  it("is 16×16 and the same for the same id", () => {
    const a = packIconPixels("initial-pack");
    expect(a).toHaveLength(16);
    expect(a.every((r) => r.length === 16)).toBe(true);
    expect(packIconPixels("initial-pack")).toEqual(a);
    expect(packIcon("initial-pack")).toMatch(/^data:image\/svg\+xml,/);
  });

  it("differs between packs and has ore specks", () => {
    const ids = ["survival", "create-mods", "initial-pack", "skyblock", "magic", "tech"];
    const icons = new Set(ids.map((id) => packIcon(id)));
    expect(icons.size).toBe(ids.length);
    for (const id of ids) expect(new Set(packIconPixels(id).flat()).size).toBeGreaterThan(4); // 4 stone shades + ore
  });
});
