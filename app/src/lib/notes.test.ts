import { expect, test } from "vitest";
import { parseNotes } from "./notes";

test("headings, items over many lines, bold, code, links as text", () => {
  expect(parseNotes("## Nowe\r\n- **Czas gry** w `paczce`\r\n  i dalej\n\nZobacz [wiki](https://x.y)\n")).toEqual([
    { kind: "heading", parts: [{ text: "Nowe" }] },
    { kind: "item", parts: [{ text: "Czas gry", bold: true }, { text: " w " }, { text: "paczce", code: true }, { text: " i dalej" }] },
    { kind: "text", parts: [{ text: "Zobacz wiki" }] },
  ]);
});

test("the part after --- stays on GitHub; empty notes give nothing", () => {
  expect(parseNotes("- gracze\n\n---\n## Serwer\n- admin")).toHaveLength(1);
  expect(parseNotes(null)).toEqual([]);
  expect(parseNotes("-\n")).toEqual([]);
});

test("HTML stays text", () => {
  expect(parseNotes("<img src=x onerror=1>")[0].parts).toEqual([{ text: "<img src=x onerror=1>" }]);
});
