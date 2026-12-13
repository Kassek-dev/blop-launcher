import { describe, expect, it } from "vitest";
import { packIcon, packIconPixels } from "./packIcon";

describe("generated pack icon (F-41)", () => {
  it("is 16×16 and the same for the same id", () => {
    const a = packIconPixels("initial-pack");
    expect(a).toHaveLength(16);
    expect(a.every((r) => r.length === 16)).toBe(true);
    expect(packIconPixels("initial-pack")).toEqual(a);
    expect(packIcon("initial-pack").url).toMatch(/^data:image\/svg\+xml,/);
    expect(packIcon("initial-pack").tint).toMatch(/^#[0-9a-f]{6}$/);
  });

  it("differs between packs and is an item on a transparent background", () => {
    const ids = ["survival", "create-mods", "initial-pack", "skyblock", "magic", "tech"];
    const icons = new Set(ids.map((id) => packIcon(id).url));
    expect(icons.size).toBe(ids.length);
    for (const id of ids) {
      const px = packIconPixels(id).flat();
      expect(px).toContain(null);
      expect(new Set(px.filter(Boolean)).size).toBeGreaterThan(3); // outline + material shades
    }
  });
});
