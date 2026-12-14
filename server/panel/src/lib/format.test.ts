import { describe, expect, it } from "vitest";
import { plural, shortIp, size, when } from "./format";

describe("format", () => {
  it("polish plurals", () => {
    expect(plural(1, "mod", "mody", "modów")).toBe("1 mod");
    expect(plural(3, "mod", "mody", "modów")).toBe("3 mody");
    expect(plural(12, "mod", "mody", "modów")).toBe("12 modów");
    expect(plural(22, "mod", "mody", "modów")).toBe("22 mody");
  });
  it("sizes and ips", () => {
    expect(size(1536 * 1024)).toBe("1,5 MB");
    expect(shortIp("83.24.11.200")).toBe("83.24.x.x");
    expect(shortIp("")).toBe("—");
  });
  it("relative days", () => {
    const now = new Date(2026, 11, 14, 20, 0).getTime();
    expect(when(new Date(2026, 11, 14, 19, 46).getTime(), now)).toBe("dziś 19:46");
    expect(when(new Date(2026, 11, 13, 21, 12).getTime(), now)).toBe("wczoraj 21:12");
  });
});
