// F-41: default pack icon — a 16×16 pixel item (sword, pickaxe, axe, bow, torch, flower, …) in a material colour, both picked from the
// pack id: same id → same icon. Own pixel art, no Mojang textures. The item is transparent; PackIcon puts it on a tile
// tinted with `tint` and animates it on hover.

const SIZE = 16;

/** Materials: dark, mid, light (template digits 1, 2, 3). */
const MATERIALS: [string, string, string][] = [
  ["#13853c", "#2fd66b", "#a6f7c2"], // emerald (the launcher accent)
  ["#16838b", "#43d9d6", "#c4fbf6"], // diamond
  ["#a8770c", "#f2c13a", "#fff0a6"], // gold
  ["#7d0f0f", "#dc2f28", "#ff8f80"], // redstone
  ["#1b3790", "#3d68dc", "#a3bbff"], // lapis
  ["#5c3196", "#a46cee", "#e3cbff"], // amethyst
  ["#933f1c", "#de7841", "#ffc49b"], // copper
  ["#8c8273", "#ddd5c8", "#ffffff"], // quartz
];

/** Fixed colours: outline, shine, wood (dark, light), iron (dark, light), paper (light, dark), leaf (light, dark), yellow. */
const FIXED: Record<string, string> = {
  k: "#1c1a22",
  w: "#ffffff",
  a: "#5a3a1e",
  b: "#9a6633",
  g: "#6e6e78",
  h: "#c4c4cc",
  p: "#efe6cf",
  q: "#c9bc9a",
  l: "#4caf3d",
  m: "#2c7a2a",
  y: "#ffd23f",
};

/** Item templates, 16×16: `.` empty, `1`–`3` material, letters from FIXED. */
const ITEMS: Record<string, string[]> = {
  sword: [
    "................",
    "............kkk.",
    "...........k33k.",
    "..........k332k.",
    ".........k332k..",
    "........k332k...",
    ".......k332k....",
    "..kk..k332k.....",
    "..kgkk332k......",
    "...kgh32k.......",
    "....kgk2k.......",
    "...kabkghk......",
    "..kabk.kgk......",
    ".kkak...kk......",
    ".kkk............",
    "................",
  ],
  pickaxe: [
    "................",
    "....kkkkkk......",
    "..kk333332kk....",
    ".k333kkkk221k...",
    ".k3kk..kbk221k..",
    ".kk...kabk.k21k.",
    "......kabk..k21k",
    ".....kabk....k1k",
    "....kabk......kk",
    "...kabk.........",
    "..kabk..........",
    ".kabk...........",
    ".kak............",
    "..k.............",
    "................",
    "................",
  ],
  potion: [
    "................",
    "......kkkk......",
    "......kbak......",
    "......kkkk......",
    ".......khk......",
    ".......khk......",
    "......khhhk.....",
    ".....kh.hhhk....",
    "....kh33222hk...",
    "....k3w32221k...",
    "....k3322211k...",
    "....k2222111k...",
    ".....k22111k....",
    "......kkkkk.....",
    "................",
    "................",
  ],
  gem: [
    "................",
    "................",
    "....kkkkkkkk....",
    "...k3w333322k...",
    "..k3w33322221k..",
    "..kkkkkkkkkkkk..",
    "..k333222221k...",
    "...k3322221k....",
    "....k32221k.....",
    ".....k3221k.....",
    "......k21k......",
    ".......kk.......",
    "................",
    "................",
    "................",
    "................",
  ],
  apple: [
    "................",
    "........kk......",
    ".......kak......",
    "...kkkkbakkkk...",
    "..k3w32kk3221k..",
    ".k3w3322222211k.",
    ".k333222222211k.",
    ".k322222222111k.",
    ".k322222221111k.",
    ".k222222211111k.",
    "..k2222211111k..",
    "..k2222111111k..",
    "...k22211111k...",
    "....kk2kk1kk....",
    "......k..k......",
    "................",
  ],
  key: [
    "................",
    "................",
    "................",
    "..kkkk..........",
    ".k3332k.........",
    "k33kk22kkkkkkkk.",
    "k3k..k233333332k",
    "k2k..k222222211k",
    "k22kk21kkk2kk1k.",
    ".k2111k..k1k.kk.",
    "..kkkk...kk.....",
    "................",
    "................",
    "................",
    "................",
    "................",
  ],
  book: [
    "................",
    "...kkkkkkkkk....",
    "..k33333332pk...",
    "..k3kkkkk32pk...",
    "..k3k222k32pk...",
    "..k3kkkkk22pk...",
    "..k32222221pk...",
    "..k32222221pk...",
    "..k3222ww21pk...",
    "..k3222ww21pk...",
    "..k22222211pk...",
    "..k22222111qk...",
    "..k1111111kk....",
    "...kppppppk.....",
    "....kkkkkkk.....",
    "................",
  ],
  shield: [
    "................",
    "..kkkkkkkkkkk...",
    "..khhhhhhhhgk...",
    "..kh3332221gk...",
    "..kh3w32221gk...",
    "..kh3322211gk...",
    "..kh2222211gk...",
    "..kh2222111gk...",
    "...kh22211gk....",
    "...kh22111gk....",
    "....kh211gk.....",
    ".....kh1gk......",
    "......kgk.......",
    ".......k........",
    "................",
    "................",
  ],
  axe: [
    "................",
    ".......kkkk.....",
    "......k3332k....",
    ".....k33322kk...",
    ".....k3322kabk..",
    ".....k322kabk1k.",
    "......kkkabk21k.",
    ".......kabk221k.",
    "......kabkkkkk..",
    ".....kabk.......",
    "....kabk........",
    "...kabk.........",
    "..kabk..........",
    ".kabk...........",
    ".kak............",
    "..k.............",
  ],
  torch: [
    "................",
    "......k.........",
    ".....k3k........",
    "....k33k.k......",
    "....k3w32k......",
    "...k3ww321k.....",
    "...k3w2221k.....",
    "....k2211k......",
    ".....kbbk.......",
    ".....kbak.......",
    ".....kbak.......",
    ".....kbak.......",
    ".....kbak.......",
    ".....kbak.......",
    ".....kaak.......",
    "......kk........",
  ],
  bow: [
    "...kkkkkk.......",
    "..kbbbaaak......",
    "..khkkkbbakk....",
    "..khk..kkbaak...",
    "..khk....kbak...",
    ".kkhk.....kbak..",
    "khhhkkkkkkkba3k.",
    "khbbbbbbbbbgg22k",
    "khhhkkkkkkkaa1k.",
    ".kkhk.....kbak..",
    "..khk.....kbak..",
    "..khk....kbak...",
    "..khk..kkbaak...",
    "..khkkkbbakk....",
    "..kbbbaaak......",
    "...kkkkkk.......",
  ],
  flower: [
    "................",
    "...k...k...k....",
    "..k3k.k3k.k2k...",
    "..k33k332k22k...",
    "..k3332222221k..",
    "..k3w22222211k..",
    "..k32222221111k.",
    "...k222221111k..",
    "....k2211111k...",
    "..kk.klmkkkk....",
    ".kllkklmkklmk...",
    ".kllmklmklmmk...",
    "..kllmlmlmmk....",
    "...klllmmmk.....",
    "....kklmkk......",
    "......kk........",
  ],
  gear: [
    "......kkkk......",
    "..kk..k33k..kk..",
    ".k33kkk33kkk22k.",
    ".k333333222221k.",
    "..k33w3222221k..",
    "..k3333kk2221k..",
    "kkk333k..k221kkk",
    "k3333k....k2221k",
    "k3222k....k2111k",
    "kkk222k..k111kkk",
    "..k2222kk1111k..",
    "..k2222221111k..",
    ".k222222111111k.",
    ".k22kkk21kkk11k.",
    "..kk..k21k..kk..",
    "......kkkk......",
  ],
  crown: [
    "................",
    "................",
    ".......kk.......",
    "......k33k......",
    ".kk...k32k...kk.",
    "k33k...kk...k22k",
    "k32k..k33k..k21k",
    ".kkk..k32k..kkk.",
    ".k33kk3322kk21k.",
    ".k3w3333222221k.",
    ".k333332222211k.",
    ".k332yy22yy211k.",
    ".k322yy22yy111k.",
    ".kkkkkkkkkkkkkk.",
    ".k322222221111k.",
    "..kkkkkkkkkkkk..",
  ],
  mushroom: [
    "................",
    ".....kkkkkk.....",
    "...kk333322kk...",
    "..k33ww332222k..",
    ".k333ww3322ww1k.",
    ".k333332222ww1k.",
    "k3ww33222222211k",
    "k3ww32222ww2211k",
    "k22222222ww1111k",
    ".kk1111111111kk.",
    "...kkkppppkkk...",
    ".....kppqqk.....",
    ".....kppqqk.....",
    "....kpppqqqk....",
    "....kkkkkkkk....",
    "................",
  ],
};
export const ITEM_NAMES = Object.keys(ITEMS);
/** Only the first 12 are picked from the id hash: later items are chosen by name, so no pack's default icon changes. */
const HASHED_ITEMS = 12;

/** FNV-1a, 32 bit. */
function hash(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  // Final avalanche (murmur3 fmix32): FNV's low bits alone repeat too often for short ids.
  h ^= h >>> 16;
  h = Math.imul(h, 0x85ebca6b);
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35);
  h ^= h >>> 16;
  return h >>> 0;
}

/** Colour names of MATERIALS, in order — `item-colour` picks an icon by name (F-49: pack.toml `icon_item`). */
export const MATERIAL_NAMES = ["emerald", "diamond", "gold", "redstone", "lapis", "amethyst", "copper", "quartz"];

function pick(id: string) {
  const [named, colour, extra] = id.split("-");
  const m = MATERIAL_NAMES.indexOf(colour);
  if (extra === undefined && named in ITEMS && m >= 0) return { item: named, material: MATERIALS[m] };
  const h = hash(id);
  const item = ITEM_NAMES[h % HASHED_ITEMS];
  const material = MATERIALS[Math.floor(h / HASHED_ITEMS) % MATERIALS.length];
  return { item, material };
}

/** Pixel colours row by row, `null` = transparent (exported for tests). */
export function packIconPixels(id: string): (string | null)[][] {
  const { item, material } = pick(id);
  const palette: Record<string, string> = { ...FIXED, "1": material[0], "2": material[1], "3": material[2] };
  return ITEMS[item].map((row) => [...row].map((c) => (c === "." ? null : palette[c])));
}

export type PackIconArt = { url: string; tint: string; item: string };

const cache = new Map<string, PackIconArt>();

/** The item as an SVG data URL (rows merged into runs; crisp at any size) and the tile tint. */
export function packIcon(id: string): PackIconArt {
  const hit = cache.get(id);
  if (hit) return hit;
  const px = packIconPixels(id);
  const rects: string[] = [];
  for (let y = 0; y < SIZE; y++) {
    let x = 0;
    while (x < SIZE) {
      let w = 1;
      while (x + w < SIZE && px[y][x + w] === px[y][x]) w++;
      const fill = px[y][x];
      if (fill) rects.push(`<rect x="${x}" y="${y}" width="${w}" height="1" fill="${fill}"/>`);
      x += w;
    }
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${SIZE} ${SIZE}" shape-rendering="crispEdges">${rects.join("")}</svg>`;
  const { item, material } = pick(id);
  const art = { url: `data:image/svg+xml,${encodeURIComponent(svg)}`, tint: material[1], item };
  cache.set(id, art);
  return art;
}

/** New seed for a local pack's generated icon (F-44): `[a-z0-9]`, stored in pack.json as `icon.item`. */
export function randomIconSeed(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(8));
  return Array.from(bytes, (b) => (b % 36).toString(36)).join("");
}

/** A player's image scaled to a 64×64 PNG (data URL) for a local pack icon; rejects non-images. */
export async function iconFromFile(file: File): Promise<string> {
  const bmp = await createImageBitmap(file);
  const side = Math.min(bmp.width, bmp.height);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 64;
  const ctx = canvas.getContext("2d")!;
  // Pixel art stays crisp when scaled down by whole steps; photos get smoothing.
  ctx.imageSmoothingEnabled = side > 256;
  ctx.drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, 64, 64);
  bmp.close();
  return canvas.toDataURL("image/png");
}
