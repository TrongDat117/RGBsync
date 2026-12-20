"""Nan phang anh that XPG SPECTRIX D41 (TechPowerUp review, both.jpg, thanh duoi) thanh anh chinh dien.

Dau ra assets/ram_d41.png (RGBA): nen trang bo di, dai den tren dinh + 2 o tam giac goc
de trong suot mot phan de app ve mau LED that phia sau.
Chay: python -I ram_photo.py <both.jpg> <out.png> [--debug dbg.png]
"""
import sys
import numpy as np
from PIL import Image

src, out = sys.argv[1], sys.argv[2]
dbg = sys.argv[4] if len(sys.argv) > 4 else None

im = Image.open(src).convert("RGB")
OY = 340  # crop offset dung khi do
# 4 goc do tren anh (toa do anh goc): TL/TR = dinh dai den, BR/BL = mep duoi chan vang
TL, TR, BR, BL = (148, 47 + OY), (882, 10 + OY), (1006, 296 + OY), (37, 382 + OY)
W = 880
H = round(W * 45.0 / 133.35)
INSET = float(sys.argv[3]) if len(sys.argv) > 3 else 0.025
dst = [(INSET * W, 0), ((1 - INSET) * W, 0), (W, H), (0, H)]


def coeffs(pa, pb):
    # PIL perspective: tim he so anh xa tu dst (pa) ve src (pb)
    m = []
    for (x, y), (u, v) in zip(pa, pb):
        m.append([x, y, 1, 0, 0, 0, -u * x, -u * y])
        m.append([0, 0, 0, x, y, 1, -v * x, -v * y])
    A = np.array(m, float)
    b = np.array(pb, float).reshape(8)
    return np.linalg.solve(A, b).tolist()


flat = im.transform((W, H), Image.PERSPECTIVE, coeffs(dst, [TL, TR, BR, BL]), Image.BICUBIC)
if dbg:
    flat.save(dbg)

from PIL import ImageDraw, ImageFilter

a = np.asarray(flat).astype(np.int16)
mn, mx = a.min(2), a.max(2)
# 1) nen trang: loang tu mep anh qua cac diem sang, it mau
bgc = (mn > 226) & (mx - mn < 30)
bg = np.zeros_like(bgc)
from collections import deque

q = deque()
for x in range(W):
    for y in (0, H - 1):
        if bgc[y, x]:
            q.append((y, x))
for y in range(H):
    for x in (0, W - 1):
        if bgc[y, x]:
            q.append((y, x))
while q:
    y, x = q.popleft()
    if bg[y, x] or not bgc[y, x]:
        continue
    bg[y, x] = True
    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        yy, xx = y + dy, x + dx
        if 0 <= yy < H and 0 <= xx < W and not bg[yy, xx]:
            q.append((yy, xx))
alpha = np.where(bg, 0, 255).astype(np.uint8)

# 2) vung tan quang (de LED that hien qua): dai tren dinh + 2 o tam giac
BAR_Y = 41
TRI_L = [(23, 54), (79, 54), (19, 104)]
TRI_R = [(787, 51), (842, 51), (857, 105)]
m = Image.new("L", (W, H), 0)
d = ImageDraw.Draw(m)
d.rectangle([0, 0, W, BAR_Y], fill=255)
d.polygon(TRI_L, fill=255)
d.polygon(TRI_R, fill=255)
m = np.asarray(m.filter(ImageFilter.GaussianBlur(1.0))) / 255.0
DIFF = 0.22  # do duc con lai cua tan quang
alpha = (alpha * (1 - m * (1 - DIFF))).astype(np.uint8)

rgba = np.dstack([a.astype(np.uint8), alpha])
res = Image.fromarray(rgba, "RGBA")
# bo hang/cot trong suot thua
bb = res.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox()
print("bbox", bb)
res = res.resize((W // 2, H // 2), Image.LANCZOS)
res.save(out, optimize=True)
print(W // 2, H // 2, "bar_y_frac", BAR_Y / H, "triL", [(x / W, y / H) for x, y in TRI_L], "triR", [(x / W, y / H) for x, y in TRI_R])
