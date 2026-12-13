// F-41: default pack icon — a 16×16 pixel "ore block" drawn from the pack id: stone texture with ore specks in the
// pack's colour, light top-left edge and shaded bottom-right. Same id → same icon; no Mojang textures.

const SIZE = 16;

/** Ores: dark, mid, light. */
const ORES: [string, string, string][] = [
  ["#13853c", "#2fd66b", "#a6f7c2"], // emerald (the launcher accent)
  ["#16838b", "#43d9d6", "#c4fbf6"], // diamond
  ["#a8770c", "#f2c13a", "#fff0a6"], // gold
  ["#7d0f0f", "#dc2f28", "#ff8f80"], // redstone
  ["#1b3790", "#3d68dc", "#a3bbff"], // lapis
  ["#5c3196", "#a46cee", "#e3cbff"], // amethyst
  ["#933f1c", "#de7841", "#ffc49b"], // copper
  ["#8c8273", "#ddd5c8", "#ffffff"], // quartz
];

/** Stones: four shades, dark → light. */
const STONES: string[][] = [
  ["#57575c", "#66666b", "#75757b", "#85858b"], // stone
  ["#303037", "#3b3b43", "#47474f", "#54545d"], // deepslate
  ["#4b4e47", "#585b53", "#656960", "#73776d"], // tuff
];
const EDGE_DARK = "#00000059";
const EDGE_LIGHT = "#ffffff26";

/** FNV-1a, 32 bit. */
function hash(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

/** mulberry32: small seeded PRNG, [0, 1). */
function rng(seed: number): () => number {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Pixel colours, row by row (exported for tests). */
/** Ore lump shapes ([dx, dy] cells), like the specks of Minecraft ore blocks. */
const LUMPS: [number, number][][] = [
  [[0, 0], [1, 0], [0, 1], [1, 1]],
  [[0, 0], [1, 0], [2, 0], [0, 1], [1, 1]],
  [[0, 0], [1, 0], [1, 1], [2, 1]],
  [[1, 0], [0, 1], [1, 1], [2, 1], [1, 2]],
  [[0, 0], [0, 1], [1, 1], [1, 2]],
  [[0, 0], [1, 0], [0, 1], [1, 1], [2, 1], [1, 2]],
];

/** Pixel colours, row by row (exported for tests). */
export function packIconPixels(id: string): string[][] {
  const r = rng(hash(id));
  const ore = ORES[Math.floor(r() * ORES.length)];
  const stone = STONES[Math.floor(r() * STONES.length)];

  // Stone: shades weighted to the middle.
  const px: string[][] = [];
  for (let y = 0; y < SIZE; y++) {
    const row: string[] = [];
    for (let x = 0; x < SIZE; x++) row.push(stone[Math.min(3, Math.floor(((r() + r()) / 2) * 4))]);
    px.push(row);
  }

  // Ore: 4–6 lumps placed off the edge, not touching each other.
  const isOre: boolean[][] = Array.from({ length: SIZE }, () => Array(SIZE).fill(false));
  const lumps = 4 + Math.floor(r() * 3);
  for (let placed = 0, tries = 0; placed < lumps && tries < 60; tries++) {
    const shape = LUMPS[Math.floor(r() * LUMPS.length)];
    const ox = 1 + Math.floor(r() * (SIZE - 4));
    const oy = 1 + Math.floor(r() * (SIZE - 4));
    const cells = shape.map(([dx, dy]) => [ox + dx, oy + dy]);
    const clear = cells.every(([x, y]) => {
      for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) if (isOre[y + j]?.[x + i]) return false;
      return true;
    });
    if (!clear) continue;
    for (const [x, y] of cells) isOre[y][x] = true;
    placed++;
  }
  // Shading: light top-left cells, dark bottom-right ones, a stone shadow below-right of the lump.
  for (let y = 0; y < SIZE; y++)
    for (let x = 0; x < SIZE; x++) {
      if (!isOre[y][x]) continue;
      const up = isOre[y - 1]?.[x], left = isOre[y]?.[x - 1], down = isOre[y + 1]?.[x], right = isOre[y]?.[x + 1];
      px[y][x] = !up && !left ? ore[2] : !down && !right ? ore[0] : ore[1];
    }
  for (let y = 0; y < SIZE - 1; y++)
    for (let x = 0; x < SIZE - 1; x++) if (isOre[y][x] && !isOre[y + 1][x + 1]) px[y + 1][x + 1] = stone[0];
  return px;
}

const cache = new Map<string, string>();

/** SVG data URL (rows merged into runs; crisp edges at any size). */
export function packIcon(id: string): string {
  const hit = cache.get(id);
  if (hit) return hit;
  const px = packIconPixels(id);
  const rects: string[] = [];
  for (let y = 0; y < SIZE; y++) {
    let x = 0;
    while (x < SIZE) {
      let w = 1;
      while (x + w < SIZE && px[y][x + w] === px[y][x]) w++;
      rects.push(`<rect x="${x}" y="${y}" width="${w}" height="1" fill="${px[y][x]}"/>`);
      x += w;
    }
  }
  // Block edge: light top/left, shadow bottom/right.
  rects.push(
    `<rect x="0" y="0" width="${SIZE}" height="1" fill="${EDGE_LIGHT}"/>`,
    `<rect x="0" y="1" width="1" height="${SIZE - 1}" fill="${EDGE_LIGHT}"/>`,
    `<rect x="0" y="${SIZE - 1}" width="${SIZE}" height="1" fill="${EDGE_DARK}"/>`,
    `<rect x="${SIZE - 1}" y="0" width="1" height="${SIZE - 1}" fill="${EDGE_DARK}"/>`,
  );
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${SIZE} ${SIZE}" shape-rendering="crispEdges">${rects.join("")}</svg>`;
  const url = `data:image/svg+xml,${encodeURIComponent(svg)}`;
  cache.set(id, url);
  return url;
}
