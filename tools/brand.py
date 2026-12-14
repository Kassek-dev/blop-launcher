#!/usr/bin/env python3
"""Blop brand assets from one source (ADR-0018): the 12x12 "Kropla" pixel map below.

Writes brand/ (logo SVG/PNG/ICO, wordmark, GitHub social preview) and the Tauri app icons.
The wordmark and social preview use glyph outlines from the bundled fonts (Pixelify Sans, Inter; SIL OFL 1.1),
so the SVGs need no installed font. Needs: fontTools + brotli, Pillow, rsvg-convert (librsvg).

    python3 tools/brand.py
"""

from __future__ import annotations

import io
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "brand"
ICONS = ROOT / "app" / "src-tauri" / "icons"
FONTS = ROOT / "app" / "node_modules" / "@fontsource-variable"

# Colours from wiki/05-design/design-tokens.json.
BG = "#0c0e11"
LIGHT_BG = "#f3f5f8"
TEXT = "#e9edf2"
TEXT_DARK = "#0c0e11"
TEXT_2 = "#a8b1be"
ACCENT = "#2fd66b"

# Logo A "Kropla" (wiki/05-design/mockups/v2-views/Logo.dc.html, app/src/lib/components/Logo.svelte).
# g = accent-500, d = accent-600, l = accent-300, e = text-on-accent (eyes), . = transparent.
DROP = [
    ".....gg.....",
    "....gggg....",
    "...gggggg...",
    "..glgggggg..",
    ".glgggggggg.",
    ".glgggggggg.",
    "gggeeggeeggg",
    "gggeeggeeggg",
    "gggggggggggg",
    "gggggggggggg",
    ".dddddddddd.",
    "..dddddddd..",
]
PALETTE = {"g": ACCENT, "d": "#22b457", "l": "#8af0ac", "e": "#06210f"}


def drop_rects(scale: float = 1, x0: float = 0, y0: float = 0) -> str:
    """The drop as SVG rects (one per horizontal run of a colour)."""
    out = []
    for y, row in enumerate(DROP):
        x = 0
        while x < len(row):
            c = row[x]
            if c == ".":
                x += 1
                continue
            end = x
            while end < len(row) and row[end] == c:
                end += 1
            out.append(
                f'<rect x="{x0 + x * scale:g}" y="{y0 + y * scale:g}" width="{(end - x) * scale:g}" '
                f'height="{scale:g}" fill="{PALETTE[c]}"/>'
            )
            x = end
    return "".join(out)


def svg(w: float, h: float, body: str, title: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w:g}" height="{h:g}" viewBox="0 0 {w:g} {h:g}" '
        f'shape-rendering="crispEdges" role="img" aria-label="{title}"><title>{title}</title>{body}</svg>\n'
    )


# --- Glyph outlines ----------------------------------------------------------------------------------------------

_fonts: dict[str, object] = {}


def font(name: str, files: list[str], wght: int):
    """A static instance of a bundled variable woff2 font (several subset files merged by lookup order)."""
    key = f"{name}-{wght}"
    if key in _fonts:
        return _fonts[key]
    from fontTools.ttLib import TTFont
    from fontTools.varLib import instancer

    out = []
    for f in files:
        tt = TTFont(FONTS / name / "files" / f)
        if "fvar" in tt:
            tt = instancer.instantiateVariableFont(tt, {"wght": wght})
        out.append(tt)
    _fonts[key] = out
    return out


def text_path(fonts, text: str, size: float, x: float, baseline: float, fill: str, spacing: float = 0) -> tuple[str, float]:
    """`text` as one SVG path; returns (svg, advance width)."""
    from fontTools.pens.svgPathPen import SVGPathPen
    from fontTools.pens.transformPen import TransformPen

    parts = []
    pen_x = x
    for ch in text:
        for tt in fonts:
            gname = tt.getBestCmap().get(ord(ch))
            if gname:
                break
        else:
            raise SystemExit(f"no glyph for {ch!r}")
        upem = tt["head"].unitsPerEm
        s = size / upem
        gs = tt.getGlyphSet()
        sp = SVGPathPen(gs)
        gs[gname].draw(TransformPen(sp, (s, 0, 0, -s, pen_x, baseline)))
        parts.append(sp.getCommands())
        pen_x += tt["hmtx"][gname][0] * s + spacing
    return f'<path fill="{fill}" d="{" ".join(parts)}"/>', pen_x - x - spacing


def pixelify(wght: int = 600):
    return font("pixelify-sans", ["pixelify-sans-latin-wght-normal.woff2", "pixelify-sans-latin-ext-wght-normal.woff2"], wght)


def inter(wght: int = 400):
    return font("inter", ["inter-latin-wght-normal.woff2", "inter-latin-ext-wght-normal.woff2"], wght)


def cap_height(fonts, size: float) -> float:
    tt = fonts[0]
    os2 = tt["OS/2"]
    ch = getattr(os2, "sCapHeight", 0) or tt["head"].unitsPerEm * 0.7
    return ch * size / tt["head"].unitsPerEm


# --- Files -------------------------------------------------------------------------------------------------------


def write(path: Path, data: str | bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(data, str):
        path.write_text(data, encoding="utf-8")
    else:
        path.write_bytes(data)
    print(f"wrote {path.relative_to(ROOT)}")


def drop_png(size: int, bg: str | None = None):
    """The drop on a size×size canvas, whole-pixel scale (crisp), centred with a small margin."""
    from PIL import Image

    scale = size // 12 if size <= 48 else int(size * 0.94) // 12
    img = Image.new("RGBA", (size, size), bg or (0, 0, 0, 0))
    off = (size - 12 * scale) // 2
    for y, row in enumerate(DROP):
        for x, c in enumerate(row):
            if c != ".":
                rgb = tuple(int(PALETTE[c][i : i + 2], 16) for i in (1, 3, 5))
                for dy in range(scale):
                    for dx in range(scale):
                        img.putpixel((off + x * scale + dx, off + y * scale + dy), rgb + (255,))
    return img


def png_bytes(img) -> bytes:
    b = io.BytesIO()
    img.save(b, format="PNG", optimize=True)
    return b.getvalue()


def ico_bytes(sizes: list[int]) -> bytes:
    imgs = [drop_png(s) for s in sizes]
    b = io.BytesIO()
    imgs[-1].save(b, format="ICO", sizes=[(s, s) for s in sizes], append_images=imgs[:-1])
    return b.getvalue()


def render(svg_path: Path, png_path: Path, width: int) -> None:
    png = subprocess.run(["rsvg-convert", "-w", str(width), str(svg_path)], check=True, capture_output=True).stdout
    write(png_path, png)


def wordmark(text_fill: str, title: str) -> str:
    """Drop + "Blop" (Pixelify Sans 600), drop 96 px high, text cap height ~ 2/3 of it, centred."""
    size = 104
    f = pixelify(600)
    ch = cap_height(f, size)
    drop_h = 96
    baseline = (drop_h + ch) / 2
    body, adv = text_path(f, "Blop", size, drop_h + 24, baseline, text_fill, spacing=2)
    w = drop_h + 24 + adv + 4
    # Room for the descender of "p".
    from fontTools.pens.boundsPen import BoundsPen

    tt = f[0]
    bp = BoundsPen(tt.getGlyphSet())
    tt.getGlyphSet()[tt.getBestCmap()[ord("p")]].draw(bp)
    descent = -bp.bounds[1] * size / tt["head"].unitsPerEm
    h = max(drop_h, int(baseline + descent + 0.999))
    return svg(w, h, drop_rects(8) + body, title)


def social() -> str:
    """GitHub social preview, 1280×640: drop, name, one line on a dark ground with a pixel ground strip."""
    w, h = 1280, 640
    body = [f'<rect width="{w}" height="{h}" fill="{BG}"/>']
    # Grass-like strip of the accent at the bottom (pixel steps), as on the start screen.
    for i in range(0, w, 32):
        top = h - 48 - (16 if (i // 32) % 3 == 0 else 0)
        body.append(f'<rect x="{i}" y="{top}" width="32" height="{h - top}" fill="#198a43"/>')
        body.append(f'<rect x="{i}" y="{top}" width="32" height="16" fill="#22b457"/>')
    body.append(drop_rects(16, (w - 192) / 2, 96))
    title_f = pixelify(600)
    t, tw = text_path(title_f, "Blop Launcher", 96, 0, 0, TEXT, spacing=2)
    body.append(f'<g transform="translate({(w - tw) / 2:.1f},{96 + 192 + 48 + cap_height(title_f, 96):.1f})">{t}</g>')
    sub_f = inter(400)
    s, sw = text_path(sub_f, "Launcher Minecrafta dla paczki znajomych", 34, 0, 0, TEXT_2)
    body.append(f'<g transform="translate({(w - sw) / 2:.1f},{96 + 192 + 48 + cap_height(title_f, 96) + 64:.1f})">{s}</g>')
    return svg(w, h, "".join(body), "Blop Launcher").replace(' shape-rendering="crispEdges"', "")


def main() -> int:
    # Logo: transparent, and on dark / light tiles (16×16 grid, 2 px margin).
    write(BRAND / "logo.svg", svg(12, 12, drop_rects(), "Blop"))
    for name, bg in (("logo-dark.svg", BG), ("logo-light.svg", LIGHT_BG)):
        write(BRAND / name, svg(16, 16, f'<rect width="16" height="16" rx="3" fill="{bg}"/>' + drop_rects(1, 2, 2), "Blop"))
    for s in (16, 32, 48, 64, 128, 256, 512, 1024):
        write(BRAND / "png" / f"logo-{s}.png", png_bytes(drop_png(s)))
    write(BRAND / "logo.ico", ico_bytes([16, 24, 32, 48, 64, 128, 256]))

    # Wordmark for dark and light backgrounds.
    write(BRAND / "wordmark-dark.svg", wordmark(TEXT, "Blop"))
    write(BRAND / "wordmark-light.svg", wordmark(TEXT_DARK, "Blop"))
    render(BRAND / "wordmark-dark.svg", BRAND / "png" / "wordmark-dark.png", 960)
    render(BRAND / "wordmark-light.svg", BRAND / "png" / "wordmark-light.png", 960)

    # GitHub social preview (Settings → General → Social preview: upload by hand).
    write(BRAND / "social-preview.svg", social())
    render(BRAND / "social-preview.svg", BRAND / "png" / "social-preview.png", 1280)

    # Tauri app icons (same names as `tauri icon`).
    write(ICONS / "icon.png", png_bytes(drop_png(512)))
    write(ICONS / "32x32.png", png_bytes(drop_png(32)))
    write(ICONS / "128x128.png", png_bytes(drop_png(128)))
    write(ICONS / "128x128@2x.png", png_bytes(drop_png(256)))
    write(ICONS / "icon.ico", ico_bytes([16, 24, 32, 48, 64, 128, 256]))
    # In-app logo source (same map).
    write(
        ROOT / "app" / "src" / "assets" / "logo.svg",
        '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 12 12" '
        f'shape-rendering="crispEdges">{drop_rects()}</svg>\n',
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
