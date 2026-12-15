import { describe, expect, it } from "vitest";
import en from "./en.json";
import { detectLang, errorMessage, formatAgo, formatBytes, formatDuration, t } from "./index";
import pl from "./pl.json";

describe("i18n", () => {
  it("PL and EN have the same keys", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(pl).sort());
  });

  it("detects language and translates", () => {
    expect(detectLang("pl-PL")).toBe("pl");
    expect(detectLang("de-DE")).toBe("en");
    expect(t("titlebar.close", {}, "en")).toBe("Close");
    expect(errorMessage("nope")).toBe(t("error.unknown"));
  });

  it("substitutes variables", () => {
    expect(t("status.online", { n: 5, max: 20 }, "pl")).toBe("5/20 online");
    expect(t("status.online", { max: 20 }, "pl")).toBe("{n}/20 online");
  });

  it("formats sizes and relative days", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(38_000_000)).toMatch(/^38 MB$/);
    expect(formatBytes(1_600_000_000)).toMatch(/^1[.,]6 GB$/);
    const now = new Date(2026, 11, 11, 12);
    expect(formatAgo(new Date(2026, 11, 11, 9).toISOString(), now)).toBe(t("time.today"));
    expect(formatAgo(new Date(2026, 11, 10, 20).toISOString(), now)).not.toBe(t("time.today"));
  });
});

it("formatDuration", () => {
  expect([20, 2700, 7200, 8100].map(formatDuration)).toEqual(["1 min", "45 min", "2 h", "2 h 15 min"]);
});
