import { describe, expect, it } from "vitest";
import launcher from "../../../../app/src/lib/components/PackIcon.svelte?raw";
import panel from "./PackIcon.svelte?raw";

describe("PackIcon copy", () => {
  it("matches the launcher's component (except the header and the import path)", () => {
    const body = panel
      .split("\n")
      .slice(2)
      .join("\n")
      .replace('"../../../../app/src/lib/design/packIcon"', '"../design/packIcon"');
    expect(body).toBe(launcher);
  });
});
