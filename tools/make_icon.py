"""Build the RGBsync app icon (rgbsync-rs/assets/app.ico + app_256.png).

Mecha plate: dark chamfered square (top-left and bottom-right corners cut),
orange edge on the top-left chamfer, segmented RGB ring for "sync".
Drawn at 1024 px and downsampled for every icon size.
"""
import colorsys
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

S = 1024
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[1] / "rgbsync-rs" / "assets"

BG_TOP = (30, 33, 40)
BG_BOT = (11, 12, 15)
LINE = (58, 63, 74)
ORANGE = (255, 122, 26)


def plate_poly(m, cut):
    a, b = m, S - m
    return [(a + cut, a), (b, a), (b, b - cut), (b - cut, b), (a, b), (a, a + cut)]


def draw(size_hint):
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    # small sizes: thicker strokes, fewer gaps
    small = size_hint <= 24
    m = 40
    cut = 230

    # plate with vertical gradient
    grad = Image.new("RGBA", (S, S))
    gd = ImageDraw.Draw(grad)
    for y in range(S):
        t = y / (S - 1)
        c = tuple(int(BG_TOP[i] + (BG_BOT[i] - BG_TOP[i]) * t) for i in range(3))
        gd.line([(0, y), (S, y)], fill=c + (255,))
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).polygon(plate_poly(m, cut), fill=255)
    img.paste(grad, (0, 0), mask)

    d = ImageDraw.Draw(img)
    # seam
    d.line(plate_poly(m, cut) + [plate_poly(m, cut)[0]], fill=LINE + (255,), width=26 if small else 18, joint="curve")
    # orange chamfer edges (top-left strong, bottom-right short)
    w = 70 if small else 52
    d.line([(m, m + cut), (m + cut, m)], fill=ORANGE + (255,), width=w)
    d.line([(S - m, S - m - cut), (S - m - cut, S - m)], fill=ORANGE + (255,), width=w)

    # RGB ring: conic hue, segmented
    cx = cy = S / 2
    r_out, r_in = 330, (205 if small else 235)
    segs = 0 if small else 12
    gap = 7.0  # degrees
    ring = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    rp = ring.load()
    for y in range(int(cy - r_out) - 2, int(cy + r_out) + 3):
        for x in range(int(cx - r_out) - 2, int(cx + r_out) + 3):
            dx, dy = x + 0.5 - cx, y + 0.5 - cy
            r = math.hypot(dx, dy)
            if r_in <= r <= r_out:
                ang = (math.degrees(math.atan2(dy, dx)) + 90) % 360
                if segs and (ang % (360 / segs)) < gap:
                    continue
                h = (ang / 360 + 0.02) % 1.0
                cr, cg, cb = colorsys.hsv_to_rgb(h, 0.88, 1.0)
                rp[x, y] = (int(cr * 255), int(cg * 255), int(cb * 255), 255)
    # soft glow under the ring
    glow = ring.filter(ImageFilter.GaussianBlur(40))
    ga = glow.split()[3].point(lambda v: int(v * 0.55))
    glow.putalpha(ga)
    img.alpha_composite(glow)
    img.alpha_composite(ring)

    # center: orange chamfered core
    k = 95 if small else 80
    c2 = 30
    core = [(cx - k + c2, cy - k), (cx + k, cy - k), (cx + k, cy + k - c2), (cx + k - c2, cy + k), (cx - k, cy + k), (cx - k, cy - k + c2)]
    d = ImageDraw.Draw(img)
    d.polygon(core, fill=ORANGE + (255,))
    # clip everything to plate mask (glow spill)
    a = img.split()[3]
    a = Image.composite(a, Image.new("L", (S, S), 0), mask)
    img.putalpha(a)
    return img


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    big = draw(256)
    sm = draw(16)
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    frames = [(sm if s <= 24 else big).resize((s, s), Image.LANCZOS) for s in sizes]
    frames[-1].save(OUT / "app.ico", format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])
    frames[-1].save(OUT / "app_256.png")
    # preview strip
    strip = Image.new("RGBA", (sum(sizes) + 10 * len(sizes), 260), (40, 40, 40, 255))
    x = 0
    for f in frames:
        strip.alpha_composite(f, (x, 0))
        x += f.width + 10
    strip.save(OUT.parent / "target" / "icon_preview.png") if (OUT.parent / "target").exists() else None
    print("ok", OUT / "app.ico")


if __name__ == "__main__":
    main()
