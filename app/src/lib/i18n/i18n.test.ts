import { describe, expect, it } from "vitest";
import en from "./en.json";
import { detectLang, errorMessage, t } from "./index";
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
    expect(t("packs.exited", { code: 0 }, "pl")).toBe("Gra zamknięta (kod 0)");
  });
});
