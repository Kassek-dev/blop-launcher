#!/usr/bin/env python3
"""Ready-made skins and capes for the Blop galleries (F-22, ADR-0014) — original pixel art, CC0.

    python3 server/gallery/make.py          # writes skins/*.png and capes/*.png next to this file

No dependencies (own PNG writer). Skins: 64×64 (classic 4-px arms, "wizard" slim 3-px), capes: 64×32 incl. the
elytra area. Upload: see README.md (`blopctl skin|cape add`).
"""

import random
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
Color = tuple[int, int, int, int]


def hexc(s: str, a: int = 255) -> Color:
    s = s.lstrip("#")
    return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16), a)


def shade(c: Color, f: float) -> Color:
    return (*(max(0, min(255, round(v * f))) for v in c[:3]), c[3])


class Img:
    def __init__(self, w: int, h: int):
        self.w, self.h = w, h
        self.px: list[list[Color]] = [[(0, 0, 0, 0)] * w for _ in range(h)]

    def set(self, x: int, y: int, c: Color) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y][x] = c

    def png(self) -> bytes:
        def chunk(t: bytes, d: bytes) -> bytes:
            return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))

        raw = b"".join(b"\0" + bytes(v for p in row for v in p) for row in self.px)
        ihdr = struct.pack(">IIBBBBB", self.w, self.h, 8, 6, 0, 0, 0)
        return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


# --- Skin geometry -------------------------------------------------------------------------------------------------
# A cuboid w×h×d with its UV net at (ox, oy): top, bottom, right, front, left, back (Minecraft layout).
def faces(ox: int, oy: int, w: int, h: int, d: int):
    return {
        "top": (ox + d, oy, w, d),
        "bottom": (ox + d + w, oy, w, d),
        "right": (ox, oy + d, d, h),
        "front": (ox + d, oy + d, w, h),
        "left": (ox + d + w, oy + d, d, h),
        "back": (ox + 2 * d + w, oy + d, w, h),
    }


def paint(img: Img, ox: int, oy: int, w: int, h: int, d: int, fn) -> None:
    """fn(face, u, v, fw, fh) -> Color | None for every pixel of every face (u, v from the face's top-left)."""
    for face, (fx, fy, fw, fh) in faces(ox, oy, w, h, d).items():
        for v in range(fh):
            for u in range(fw):
                c = fn(face, u, v, fw, fh)
                if c is not None:
                    img.set(fx + u, fy + v, c)


class Part:
    """Base layer and overlay positions of each body part (64×64 skin)."""

    HEAD = ((0, 0), (32, 0), (8, 8, 8))
    BODY = ((16, 16), (16, 32), (8, 12, 4))
    LEG_R = ((0, 16), (0, 32), (4, 12, 4))
    LEG_L = ((16, 48), (0, 48), (4, 12, 4))

    @staticmethod
    def arm_r(slim: bool):
        return ((40, 16), (40, 32), (3 if slim else 4, 12, 4))

    @staticmethod
    def arm_l(slim: bool):
        return ((32, 48), (48, 48), (3 if slim else 4, 12, 4))


def noisy(rng: random.Random, c: Color, amount: float = 0.06) -> Color:
    return shade(c, 1 + rng.uniform(-amount, amount))


def skin(slim: bool, head, body, arm, leg, hat=None, jacket=None) -> Img:
    """Each argument: fn(face, u, v, fw, fh) -> Color; arms/legs also get side ('r' | 'l') as the first argument."""
    img = Img(64, 64)
    (bo, oo, (w, h, d)) = Part.HEAD
    paint(img, *bo, w, h, d, head)
    if hat:
        paint(img, *oo, w, h, d, hat)
    (bo, oo, (w, h, d)) = Part.BODY
    paint(img, *bo, w, h, d, body)
    if jacket:
        paint(img, *oo, w, h, d, jacket)
    for side, part in (("r", Part.arm_r(slim)), ("l", Part.arm_l(slim))):
        (bo, oo, (w, h, d)) = part
        paint(img, *bo, w, h, d, lambda f, u, v, fw, fh, s=side: arm(s, f, u, v, fw, fh))
    for side, part in (("r", Part.LEG_R), ("l", Part.LEG_L)):
        (bo, oo, (w, h, d)) = part
        paint(img, *bo, w, h, d, lambda f, u, v, fw, fh, s=side: leg(s, f, u, v, fw, fh))
    return img


def face_head(rng, skin_c, hair, eye, mouth, *, hair_rows=2, fringe=True, beard=None, side_hair=3):
    """Head with hair on top/back/sides, eyes on row 4, mouth on row 6."""

    def fn(face, u, v, fw, fh):
        if face == "top":
            return noisy(rng, hair)
        if face == "bottom":
            return shade(skin_c, 0.8)
        if face == "back":
            return noisy(rng, hair) if v < 6 else noisy(rng, shade(hair, 0.9))
        if face in ("left", "right"):
            if v < hair_rows or (v < side_hair + 2 and ((u < 3) if face == "left" else (u > 4))):
                return noisy(rng, hair)
            return noisy(rng, skin_c, 0.03)
        # front
        if v < hair_rows or (fringe and v == hair_rows and u in (0, 7)):
            return noisy(rng, hair)
        if v == 4 and u in (1, 6):
            return (240, 240, 240, 255)
        if v == 4 and u in (2, 5):
            return eye
        if v == 3 and u in (1, 2, 5, 6):
            return shade(hair, 0.8)
        if v == 5 and u in (3, 4):
            return shade(skin_c, 0.85)
        if v == 6 and u in (3, 4):
            return mouth
        if beard and v >= 6:
            return noisy(rng, beard)
        return noisy(rng, skin_c, 0.03)

    return fn


def write(kind: str, name: str, img: Img) -> None:
    out = HERE / kind / f"{name}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(img.png())


# --- Skins ---------------------------------------------------------------------------------------------------------
def explorer() -> Img:
    rng = random.Random(1)
    sk, hair = hexc("c68a5e"), hexc("5a3a22")
    shirt, pants, boots, strap = hexc("2fd66b"), hexc("6b4a2e"), hexc("3a2a1c"), hexc("8a5a32")

    def body(f, u, v, fw, fh):
        if f == "front" and (u + v) % 9 == 0 and v < 10:
            return strap  # bag strap across the chest
        if v >= 10:
            return noisy(rng, hexc("4a3420"))  # belt
        return noisy(rng, shirt)

    def arm(s, f, u, v, fw, fh):
        if f == "top":
            return noisy(rng, shirt)
        if f == "bottom" or v >= 8:
            return noisy(rng, sk, 0.03)
        return noisy(rng, shirt) if v < 4 else noisy(rng, sk, 0.03)

    def leg(s, f, u, v, fw, fh):
        if f == "bottom" or v >= 9:
            return noisy(rng, boots)
        return noisy(rng, pants)

    return skin(False, face_head(rng, sk, hair, hexc("3a6a2a"), hexc("8a4a3a")), body, arm, leg)


def miner() -> Img:
    rng = random.Random(2)
    sk, hair = hexc("e0ac80"), hexc("3a2a1a")
    helmet, lamp = hexc("e8b820"), hexc("fff6b0")
    shirt, overall, boots = hexc("8a8a8a"), hexc("2f4f9a"), hexc("2a2a2a")
    head_base = face_head(rng, sk, hair, hexc("3a3a8a"), hexc("8a4a3a"), beard=hexc("5a3a22"))

    def hat(f, u, v, fw, fh):
        if f in ("top",):
            return noisy(rng, helmet)
        if f == "bottom":
            return None
        if v < 3:
            if f == "front" and v in (1, 2) and u in (3, 4):
                return lamp
            return noisy(rng, helmet) if v < 2 else noisy(rng, shade(helmet, 0.75))
        return None

    def body(f, u, v, fw, fh):
        if v < 4 and f == "front" and 2 <= u <= 5:
            return noisy(rng, overall)  # bib
        if v < 5:
            return noisy(rng, shirt)
        if f == "front" and v == 6 and u in (2, 5):
            return hexc("d0d0d0")  # buttons
        return noisy(rng, overall)

    def arm(s, f, u, v, fw, fh):
        if v >= 10 or f == "bottom":
            return noisy(rng, hexc("6a4a2a"))  # gloves
        return noisy(rng, shirt)

    def leg(s, f, u, v, fw, fh):
        return noisy(rng, boots) if (v >= 10 or f == "bottom") else noisy(rng, overall)

    return skin(False, head_base, body, arm, leg, hat=hat)


def knight() -> Img:
    rng = random.Random(3)
    iron, dark, plume, tabard = hexc("b8bec6"), hexc("5a6068"), hexc("c8302a"), hexc("2a3a8a")

    def head(f, u, v, fw, fh):
        if f == "front":
            if v == 4 and 1 <= u <= 6:
                return hexc("101418")  # visor slit
            if v in (5, 6) and u in (2, 5):
                return dark  # breathing holes
            if u == 3 or u == 4:
                return noisy(rng, shade(iron, 1.08))
        if f == "top" and u in (3, 4):
            return noisy(rng, plume)
        return noisy(rng, iron, 0.08)

    def body(f, u, v, fw, fh):
        if f in ("front", "back") and 2 <= u <= 5:
            if f == "front" and (u in (3, 4) and 2 <= v <= 8 or v == 4 and 2 <= u <= 5):
                return hexc("e8c040")  # golden cross
            return noisy(rng, tabard)
        if v == 9:
            return hexc("4a3020")  # belt
        return noisy(rng, iron, 0.08)

    def arm(s, f, u, v, fw, fh):
        if v in (0, 1) and f != "bottom":
            return noisy(rng, shade(iron, 1.1))  # pauldron edge
        return noisy(rng, iron, 0.08) if v < 10 else noisy(rng, dark)

    def leg(s, f, u, v, fw, fh):
        if v >= 10 or f == "bottom":
            return noisy(rng, dark)
        return noisy(rng, iron, 0.08)

    return skin(False, head, body, arm, leg)


def wizard() -> Img:
    rng = random.Random(4)
    sk, hair = hexc("f0c8a0"), hexc("e8e8f0")
    robe, trim, star = hexc("5c3196"), hexc("e8c040"), hexc("fff1a0")
    head_base = face_head(rng, sk, hair, hexc("5a8ae0"), hexc("c05a6a"), side_hair=6)

    def hat(f, u, v, fw, fh):
        if f == "top":
            return noisy(rng, robe)
        if f == "bottom":
            return None
        if v < 2:
            return noisy(rng, robe)
        if v == 2:
            return trim  # hat band
        return None

    def body(f, u, v, fw, fh):
        if f == "front" and u in (3, 4):
            return trim  # robe opening
        if f == "front" and v == 3 and u == 1:
            return star
        return noisy(rng, robe)

    def arm(s, f, u, v, fw, fh):
        if v >= 10 or f == "bottom":
            return noisy(rng, sk, 0.03)
        if v == 9:
            return trim  # sleeve cuff
        return noisy(rng, robe)

    def leg(s, f, u, v, fw, fh):
        if v >= 11 or f == "bottom":
            return noisy(rng, hexc("3a2a5a"))
        return noisy(rng, shade(robe, 0.9))

    return skin(True, head_base, body, arm, leg, hat=hat)


def ninja() -> Img:
    rng = random.Random(5)
    cloth, sk, belt = hexc("1c1e24"), hexc("d8a070"), hexc("c8302a")

    def head(f, u, v, fw, fh):
        if f == "front" and v in (3, 4, 5) and 1 <= u <= 6:
            if v == 4 and u in (2, 5):
                return hexc("202020")
            if v == 4 and u in (1, 6):
                return (240, 240, 240, 255)
            return noisy(rng, sk, 0.03)
        if f == "back" and v == 3 and u in (3, 4):
            return belt  # headband knot
        if v == 2 and f != "top" and f != "bottom":
            return belt  # headband
        return noisy(rng, cloth, 0.12)

    def body(f, u, v, fw, fh):
        if v in (8, 9):
            return belt
        if f == "front" and u + v in (7, 8) and v < 8:
            return noisy(rng, shade(cloth, 1.6))  # wrap fold
        return noisy(rng, cloth, 0.12)

    def arm(s, f, u, v, fw, fh):
        if v in (9,):
            return noisy(rng, shade(cloth, 1.6))  # wrist wraps
        return noisy(rng, cloth, 0.12)

    def leg(s, f, u, v, fw, fh):
        if v == 8:
            return noisy(rng, shade(cloth, 1.6))
        return noisy(rng, cloth, 0.12)

    return skin(False, head, body, arm, leg)


def robot() -> Img:
    rng = random.Random(6)
    metal, dark, glow = hexc("4fa8a8"), hexc("2a5a62"), hexc("2fd66b")

    def plate(f, u, v, fw, fh, base=metal):
        if u == 0 or v == 0:
            return noisy(rng, shade(base, 1.15), 0.03)
        if u == fw - 1 or v == fh - 1:
            return noisy(rng, shade(base, 0.8), 0.03)
        return noisy(rng, base, 0.04)

    def head(f, u, v, fw, fh):
        if f == "front":
            if v == 3 and 1 <= u <= 6:
                return dark  # visor
            if v == 4 and 1 <= u <= 6:
                return glow if u in (1, 2, 5, 6) else dark
            if v == 6 and 2 <= u <= 5:
                return glow if u % 2 == 0 else dark  # speaker grille
        if f == "top" and u in (3, 4) and v in (3, 4):
            return glow  # antenna light
        return plate(f, u, v, fw, fh)

    def body(f, u, v, fw, fh):
        if f == "front" and 2 <= u <= 5 and 3 <= v <= 6:
            return glow if (u, v) in ((3, 4), (4, 5), (3, 5), (4, 4)) else dark  # core
        if v == 9 and f != "top":
            return dark
        return plate(f, u, v, fw, fh)

    def arm(s, f, u, v, fw, fh):
        if v in (4, 8) and f != "top" and f != "bottom":
            return dark  # joints
        return plate(f, u, v, fw, fh)

    def leg(s, f, u, v, fw, fh):
        if v == 5 and f not in ("top", "bottom"):
            return dark
        return plate(f, u, v, fw, fh, metal if v < 9 else dark)

    return skin(False, head, body, arm, leg)


def pirate() -> Img:
    rng = random.Random(7)
    sk, hair = hexc("d09a6c"), hexc("2a1c14")
    scarf, white, navy = hexc("c8302a"), hexc("ece6d8"), hexc("24304e")
    gold, leather, boots = hexc("e8c040"), hexc("5a3a22"), hexc("241a14")
    base = face_head(rng, sk, hair, hexc("3a6a8a"), hexc("8a4a3a"), beard=hair)

    def head(f, u, v, fw, fh):
        if f == "front" and (v == 4 and u in (4, 5, 6) or v == 5 and u == 5):
            return hexc("141414")  # eye patch
        if f == "front" and v == 3 and u in (3, 6, 7) or f == "left" and v == 3:
            return hexc("141414")  # its strap
        if f == "right" and v == 5 and u == 4:
            return gold  # earring
        return base(f, u, v, fw, fh)

    def hat(f, u, v, fw, fh):
        if f == "top":
            return noisy(rng, scarf)
        if f == "bottom":
            return None
        if v < 2:
            return hexc("f4ead8") if (u + 2 * v) % 4 == 1 else noisy(rng, scarf)  # dotted bandana
        if f == "back" and v in (2, 3, 4) and u in (3, 4):
            return noisy(rng, shade(scarf, 0.8))  # knot
        return None

    def body(f, u, v, fw, fh):
        if v in (8, 9):
            return gold if f == "front" and u in (3, 4) else noisy(rng, leather)  # belt and buckle
        if v > 9:
            return noisy(rng, navy)
        return noisy(rng, scarf) if v % 2 else noisy(rng, white, 0.03)  # striped shirt

    def jacket(f, u, v, fw, fh):
        if f == "bottom" or f == "front" and 2 <= u <= 5:
            return None  # open waistcoat
        if f == "front" and u in (1, 6) and v in (2, 5):
            return gold  # buttons
        return noisy(rng, navy) if v < 8 else None

    def arm(s, f, u, v, fw, fh):
        if f == "bottom" or v >= 9:
            return noisy(rng, sk, 0.03)
        if v == 8:
            return noisy(rng, white, 0.03)
        return noisy(rng, scarf) if v % 2 else noisy(rng, white, 0.03)

    def leg(s, f, u, v, fw, fh):
        if v >= 7 or f == "bottom":
            return noisy(rng, shade(boots, 1.6)) if v == 7 else noisy(rng, boots)
        return noisy(rng, navy)

    return skin(False, head, body, arm, leg, hat=hat, jacket=jacket)


def astronaut() -> Img:
    rng = random.Random(8)
    suit, grey, dark = hexc("e6e9ee"), hexc("a4acb8"), hexc("4a5260")
    visor, orange = hexc("1c3f70"), hexc("f08a1e")

    def head(f, u, v, fw, fh):
        if f == "front" and 1 <= u <= 6 and 2 <= v <= 6:
            if (u, v) in ((2, 3), (3, 3), (2, 4)):
                return hexc("a8dcff")  # reflection
            if u + v >= 10:
                return noisy(rng, hexc("122a50"), 0.03)
            return noisy(rng, visor, 0.04)
        if f == "front" and 0 < v:
            return noisy(rng, grey, 0.03)  # visor frame
        if f in ("left", "right") and v in (4, 5) and u in (3, 4):
            return orange  # headset
        if f == "top" and u in (3, 4):
            return orange  # stripe
        return noisy(rng, suit, 0.03)

    def body(f, u, v, fw, fh):
        if f == "front" and 2 <= u <= 5 and 3 <= v <= 6:  # control panel
            return {(2, 4): hexc("dc2f28"), (3, 4): hexc("2fd66b"), (5, 4): hexc("f2c13a")}.get((u, v), dark)
        if f == "back" and 1 <= u <= 6 and 1 <= v <= 9:  # backpack
            return dark if v in (1, 9) or u in (1, 6) else noisy(rng, grey, 0.04)
        if v == 10:
            return orange
        return noisy(rng, suit, 0.03)

    def arm(s, f, u, v, fw, fh):
        if v >= 10 or f == "bottom":
            return noisy(rng, dark)
        if v == 2 and f != "top":
            return orange
        if v in (5, 6) and f != "top":
            return noisy(rng, grey, 0.04)  # elbow folds
        return noisy(rng, suit, 0.03)

    def leg(s, f, u, v, fw, fh):
        if v >= 9 or f == "bottom":
            return noisy(rng, dark)
        if v in (4, 5):
            return noisy(rng, grey, 0.04)
        return noisy(rng, suit, 0.03)

    return skin(False, head, body, arm, leg)


def fox() -> Img:
    rng = random.Random(9)
    sk, hair = hexc("f2c9a4"), hexc("7a3a1c")
    fur, cream, dark = hexc("e8792b"), hexc("fbeedd"), hexc("3a241c")
    head = face_head(rng, sk, hair, hexc("3f8f4a"), hexc("c05a5a"), hair_rows=2, side_hair=6)

    def hat(f, u, v, fw, fh):  # a fox hood around the face
        if f == "top":
            if v in (4, 5) and u in (0, 1, 6, 7):
                return dark if v == 4 else cream  # ears
            return noisy(rng, fur)
        if f == "front":
            if v == 0 and u in (0, 1, 6, 7):
                return dark  # ear tips
            if v == 1 and u in (1, 6):
                return cream
            if v < 2 or u in (0, 7):
                return noisy(rng, fur)
            return None
        if f == "bottom":
            return None
        return noisy(rng, fur) if v < 7 else noisy(rng, cream, 0.03)

    def body(f, u, v, fw, fh):
        if f == "front" and 2 <= u <= 5 and 1 <= v <= 8:
            return noisy(rng, cream, 0.03)  # belly
        if f == "back" and 3 <= u <= 4 and v >= 6:
            return noisy(rng, cream, 0.03) if v >= 10 else noisy(rng, shade(fur, 0.8))  # tail
        return noisy(rng, fur)

    def arm(s, f, u, v, fw, fh):
        return noisy(rng, dark) if (v >= 9 or f == "bottom") else noisy(rng, fur)

    def leg(s, f, u, v, fw, fh):
        if v >= 8 or f == "bottom":
            return noisy(rng, dark)
        return noisy(rng, shade(fur, 0.92))

    return skin(True, head, body, arm, leg, hat=hat)


# --- Capes ---------------------------------------------------------------------------------------------------------
# Cape cuboid 10×16×1 at (0, 0); outer side (seen from behind) = front face at (1, 1). Elytra use the area from x 22.
def cape(fn) -> Img:
    img = Img(64, 32)

    def face_fn(face, u, v, fw, fh):
        if face in ("front", "back"):
            return fn(u, v, face == "back")
        # edges and top/bottom: the colour of the nearest outer pixel, darker
        return shade(fn(min(u, 9), min(v, 15), False), 0.8)

    paint(img, 0, 0, 10, 16, 1, face_fn)
    for y in range(0, 22):
        for x in range(22, 46):
            img.set(x, y, shade(fn((x - 22) * 10 // 24, y * 16 // 22, False), 0.95))
    return img


def cape_blop() -> Img:
    rng = random.Random(11)
    base, dark = hexc("1f9e4f"), hexc("13703a")
    blob, blob_dark, eye, shine = hexc("8af0aa"), hexc("4cc878"), hexc("0c3a1e"), hexc("ffffff")
    rows = {4: (3, 6), 5: (2, 7), 6: (1, 8), 7: (1, 8), 8: (1, 8), 9: (1, 8), 10: (2, 7)}  # a pixel slime "blop"

    def fn(u, v, inner):
        if inner:
            return noisy(rng, dark, 0.04)
        if v in rows and rows[v][0] <= u <= rows[v][1]:
            if (u, v) in ((3, 7), (6, 7), (3, 8), (6, 8)):
                return eye
            if (u, v) in ((3, 5), (2, 6)):
                return shine
            if v == 10 or u == rows[v][1]:
                return blob_dark  # shadow side
            return blob
        if v == 11 and 2 <= u <= 7:
            return shade(base, 0.7)  # shadow under the blob
        if v in (0, 15) or u in (0, 9):
            return dark
        return noisy(rng, base, 0.05)

    return cape(fn)


def cape_night() -> Img:
    rng = random.Random(12)
    stars = {(2, 2), (7, 3), (4, 6), (8, 9), (1, 11), (5, 13), (3, 9), (6, 1)}
    moon = {(6, 5), (7, 5), (7, 6), (6, 7), (7, 7)}

    def fn(u, v, inner):
        sky = shade(hexc("1a2a5a"), 0.75 + v * 0.02)
        if inner:
            return shade(sky, 0.8)
        if (u, v) in moon:
            return hexc("f0eac0")
        if (u, v) in stars:
            return hexc("fff6c8") if rng.random() > 0.3 else hexc("a8c8ff")
        return noisy(rng, sky, 0.04)

    return cape(fn)


def cape_fire() -> Img:
    rng = random.Random(13)
    heights = [rng.randint(5, 10) for _ in range(10)]

    def fn(u, v, inner):
        if inner:
            return hexc("5a1410")
        flame = 15 - v  # rows from the bottom
        h = heights[u]
        if flame < h * 0.45:
            return noisy(rng, hexc("ffd23a"), 0.05)
        if flame < h * 0.75:
            return noisy(rng, hexc("ff8a1e"), 0.05)
        if flame < h:
            return noisy(rng, hexc("e0401c"), 0.05)
        return noisy(rng, hexc("7a1a12"), 0.05)

    return cape(fn)


def cape_forest() -> Img:
    rng = random.Random(14)
    trees = [(2, 9), (6, 7), (8, 11)]

    def fn(u, v, inner):
        if inner:
            return hexc("2a3a1e")
        if v >= 14:
            return noisy(rng, hexc("6b4a2e"))  # soil
        if v == 13:
            return noisy(rng, hexc("4caa3a"))  # grass
        for tx, ty in trees:
            if u == tx and ty < v < 13:
                return hexc("5a3a22")  # trunk
            if abs(u - tx) + abs(v - ty) <= 2 and v <= ty + 1:
                return noisy(rng, hexc("2e8a3a"), 0.1)  # crown
        return noisy(rng, shade(hexc("8ac8e8"), 1 - v * 0.015), 0.03)  # sky

    return cape(fn)


def cape_ocean() -> Img:
    rng = random.Random(15)

    def fn(u, v, inner):
        if inner:
            return hexc("0e2a4a")
        base = shade(hexc("1e6ab0"), 1.2 - v * 0.035)  # deeper towards the bottom
        if v % 4 == 1 and (u + v // 4) % 4 in (0, 1):
            return shade(base, 1.45)  # foam on the crest
        if v % 4 == 2 and (u + v // 4) % 4 in (1, 2):
            return shade(base, 1.2)
        return noisy(rng, base, 0.03)

    return cape(fn)


def cape_rainbow() -> Img:
    rng = random.Random(16)
    colors = [hexc(c) for c in ("e0302a", "f08a1e", "f2c13a", "2fd66b", "3d68dc", "8a4ae0")]

    def fn(u, v, inner):
        if inner:
            return hexc("2a2a30")
        if u in (0, 9):
            return hexc("f0f0f0")
        return noisy(rng, colors[min(v // 3, 5)], 0.04)

    return cape(fn)


def cape_aurora() -> Img:
    rng = random.Random(17)
    wave = [5, 4, 3, 3, 4, 6, 7, 6, 5, 4]
    band = [hexc(c) for c in ("c4fbe0", "5ef0b0", "2fc8a0", "3a8ac0", "6a58b8", "4a3a88")]
    stars = {(1, 1), (6, 2), (8, 1), (4, 0)}
    hills = [13, 12, 12, 13, 14, 13, 12, 11, 12, 13]

    def fn(u, v, inner):
        if inner:
            return hexc("141a34")
        if v >= hills[u]:
            return noisy(rng, hexc("0c1420"), 0.05)  # mountains
        if (u, v) in stars:
            return hexc("e8f0ff")
        d = v - wave[u]
        if 0 <= d < len(band):
            return noisy(rng, band[d], 0.04)
        return noisy(rng, hexc("16204a"), 0.04)

    return cape(fn)


def cape_sakura() -> Img:
    rng = random.Random(18)
    bark = {(0, 3), (1, 3), (2, 4), (3, 4), (4, 5), (5, 5), (6, 4), (7, 4), (8, 3), (9, 3), (5, 6), (6, 7), (3, 3), (3, 2)}
    flowers = [(2, 2), (7, 2), (4, 7), (8, 6), (1, 6)]
    petals = {(6, 10), (2, 11), (8, 12), (4, 13), (1, 14), (7, 15)}

    def fn(u, v, inner):
        if inner:
            return hexc("8a3a5a")
        for fx, fy in flowers:
            if (u, v) == (fx, fy):
                return hexc("f2c13a")
            if abs(u - fx) + abs(v - fy) == 1:
                return noisy(rng, hexc("ff8fb8"), 0.04)
        if (u, v) in petals:
            return hexc("ff8fb8")
        if (u, v) in bark:
            return noisy(rng, hexc("5a3a2e"))
        return noisy(rng, shade(hexc("fbdde6"), 1 - v * 0.008), 0.015)

    return cape(fn)


def cape_circuit() -> Img:
    rng = random.Random(19)
    trace = (
        {(1, v) for v in range(1, 6)} | {(u, 5) for u in range(1, 4)} | {(8, v) for v in range(1, 4)}
        | {(7, 3), (6, 3), (6, 4), (6, 5)} | {(4, v) for v in range(9, 12)} | {(u, 11) for u in range(1, 5)}
        | {(1, v) for v in range(11, 15)} | {(6, v) for v in range(9, 14)} | {(7, 13), (8, 13), (8, 14)}
    )  # fmt: skip
    nodes = {(1, 1), (8, 1), (1, 14), (8, 14)}

    def fn(u, v, inner):
        if inner:
            return hexc("0c2a20")
        if 3 <= u <= 6 and 6 <= v <= 8:
            return hexc("8af0aa") if (u, v) in ((4, 7), (5, 7)) else noisy(rng, hexc("22262e"), 0.05)  # chip
        if (u, v) in nodes:
            return hexc("fff0a6")
        if (u, v) in trace:
            return hexc("2fd66b")
        return noisy(rng, hexc("10402e"), 0.05)

    return cape(fn)


SKINS = {
    "explorer": ("Odkrywca", explorer, False),
    "miner": ("Górnik", miner, False),
    "knight": ("Rycerz", knight, False),
    "wizard": ("Czarodziejka", wizard, True),
    "ninja": ("Ninja", ninja, False),
    "robot": ("Robot", robot, False),
    "pirate": ("Pirat", pirate, False),
    "astronaut": ("Astronauta", astronaut, False),
    "fox": ("Lisica", fox, True),
}
CAPES = {
    "blop": ("Blop", cape_blop),
    "night": ("Nocne niebo", cape_night),
    "fire": ("Ogień", cape_fire),
    "forest": ("Las", cape_forest),
    "ocean": ("Ocean", cape_ocean),
    "rainbow": ("Tęcza", cape_rainbow),
    "aurora": ("Zorza", cape_aurora),
    "sakura": ("Kwitnąca wiśnia", cape_sakura),
    "circuit": ("Obwód", cape_circuit),
}

if __name__ == "__main__":
    for key, (_, make, _) in SKINS.items():
        write("skins", key, make())
    for key, (_, make) in CAPES.items():
        write("capes", key, make())
    print(f"{len(SKINS)} skins, {len(CAPES)} capes → {HERE}")
