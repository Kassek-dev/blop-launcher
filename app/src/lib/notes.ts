// Release notes shown in the launcher: the small part of Markdown used in docs/release-notes/*.md, parsed to plain
// data (never to HTML). Text after the first `---` line (server admins, installation) stays on GitHub.

export type Inline = { text: string; bold?: boolean; code?: boolean };
export type Block = { kind: "heading" | "item" | "text"; parts: Inline[] };

function inline(text: string): Inline[] {
  return text
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .split(/(\*\*[^*]+\*\*|`[^`]+`)/)
    .filter(Boolean)
    .map((s) => {
      if (s.length > 4 && s.startsWith("**") && s.endsWith("**")) return { text: s.slice(2, -2), bold: true };
      if (s.length > 2 && s.startsWith("`") && s.endsWith("`")) return { text: s.slice(1, -1), code: true };
      return { text: s };
    });
}

export function parseNotes(md: string | null | undefined): Block[] {
  const raw: { kind: Block["kind"]; text: string }[] = [];
  let open = false; // the previous line continues on the next one
  for (const line of (md ?? "").split(/\r?\n/)) {
    const s = line.trim();
    if (s === "---") break;
    const heading = /^#{1,6}\s+(.*)$/.exec(s);
    const item = /^[-*]\s+(.*)$/.exec(s);
    if (!s || s === "-") {
      open = false;
    } else if (heading) {
      raw.push({ kind: "heading", text: heading[1] });
      open = false;
    } else if (item) {
      raw.push({ kind: "item", text: item[1] });
      open = true;
    } else if (open) {
      raw[raw.length - 1].text += ` ${s}`;
    } else {
      raw.push({ kind: "text", text: s });
      open = true;
    }
  }
  return raw.map((b) => ({ kind: b.kind, parts: inline(b.text) }));
}
