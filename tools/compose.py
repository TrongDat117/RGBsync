"""Ghep anh dong card AORUS 5060 ELITE: anh goc a0 (nghieng 3/4) + vong halo (GIF gigabyte.com)
dat dung elip vien LED da do (rims.json) + quat quay (giua nguoc chieu), nap logo dung yen.
python compose.py a0 halo.gif rims.json out.webp [check.png]"""
import sys, json
import numpy as np
from PIL import Image, ImageFilter

a0p, gifp, rimp, outp = sys.argv[1:5]
chk = sys.argv[5] if len(sys.argv) > 5 else None
OUT_W = 440
N, DT = 60, 100            # 60 khung x 100 ms = 6 s (khop chu ky GIF 150 x 40 ms)
STEP = 6.0                 # do / khung -> 1 vong / 6 s, khong bi giat lui
BLUR = 5.0
NB = 5
DIRS = [-1, +1, -1]        # -1 = nguoc kim dong ho tren man hinh; quat giua quay nguoc 2 quat ben
GIF_C = [(275, 267), (661, 267), (1047, 267)]
GIF_R = 182.0
RING_AT = 0.975            # elip = mep trong lo quat (fitedge.py); dai LED nam ngay trong mep

src = Image.open(a0p).convert("RGBA")
A = np.asarray(src, np.float32)
H, W = A.shape[:2]
rims = json.load(open(rimp))
gif = Image.open(gifp)
print("gif", gif.size, gif.mode, gif.n_frames)
# chi giu vanh quanh vong R (bo mep vong ben canh lot vao)
_s = int(2 * (GIF_R + 40))
_yy, _xx = np.mgrid[0:_s, 0:_s] - (GIF_R + 40)
_d = np.hypot(_xx, _yy)
RING_MASK = Image.fromarray((np.clip(1 - (np.abs(_d - GIF_R) - 13) / 6, 0, 1) * 255).astype(np.uint8), "L")

# khung cat: bao quanh card + le cho quang sang
ys, xs = np.nonzero(A[..., 3] > 12)
PAD = 40
x0, x1 = max(xs.min() - PAD, 0), min(xs.max() + PAD, W)
y0, y1 = max(ys.min() - PAD, 0), min(ys.max() + PAD, H)
cw, ch = x1 - x0, y1 - y0
sc = OUT_W / cw
OUT_H = int(round(ch * sc))
print("crop", x0, y0, x1, y1, "->", OUT_W, OUT_H)

yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)


def sample(img, x, y):
    x = np.clip(x, 0, W - 1.001)
    y = np.clip(y, 0, H - 1.001)
    xi, yi = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = (x - xi)[..., None], (y - yi)[..., None]
    a = img[yi, xi] * (1 - fx) + img[yi, xi + 1] * fx
    b = img[yi + 1, xi] * (1 - fx) + img[yi + 1, xi + 1] * fx
    return a * (1 - fy) + b * fy


def sm(a, b, x):
    return np.clip((x - a) / (b - a), 0, 1)


fans = []
for f, d in zip(rims, DIRS):
    c = np.array(f["c"], np.float32)
    M = np.array([[f["e1"][0], f["e2"][0]], [f["e1"][1], f["e2"][1]]], np.float32)
    Mi = np.linalg.inv(M)
    # chi tinh trong hop bao elip
    ext = np.abs(M).sum(1) * 1.15
    bx0, bx1 = int(max(c[0] - ext[0], 0)), int(min(c[0] + ext[0], W))
    by0, by1 = int(max(c[1] - ext[1], 0)), int(min(c[1] + ext[1], H))
    sl = (slice(by0, by1), slice(bx0, bx1))
    dx, dy = xx[sl] - c[0], yy[sl] - c[1]
    u = Mi[0, 0] * dx + Mi[0, 1] * dy
    v = Mi[1, 0] * dx + Mi[1, 1] * dy
    r = np.hypot(u, v)
    hand = np.sign(np.linalg.det(M))  # chieu (u->v) so voi (x->y)
    spin = sm(0.27, 0.33, r) * (1 - sm(0.88, 0.94, r))
    inner = 1 - sm(0.88, 0.94, r)
    dim = np.clip(1 - np.abs(r - 0.97) / 0.07, 0, 1)  # vong LED tinh trong anh goc -> tat di
    fans.append(dict(c=c, M=M, sl=sl, u=u, v=v, spin=spin, inner=inner, dim=dim, d=d * hand))

# anh goc da tat vong LED tinh
base = A.copy()
for fa in fans:
    sub = base[fa["sl"]]
    lum = sub[..., :3].mean(-1, keepdims=True) * 0.35
    m = fa["dim"][..., None]
    sub[..., :3] = sub[..., :3] * (1 - m) + lum * m

frames = []
for k in range(N):
    fr = base.copy()
    for fa in fans:
        sl, u, v, M, c = fa["sl"], fa["u"], fa["v"], fa["M"], fa["c"]
        acc = 0
        for j in range(NB):
            th = np.radians(fa["d"] * (k * STEP - BLUR * j / (NB - 1)))
            cs, sn = np.cos(-th), np.sin(-th)
            us, vs = u * cs - v * sn, u * sn + v * cs
            px = c[0] + M[0, 0] * us + M[0, 1] * vs
            py = c[1] + M[1, 0] * us + M[1, 1] * vs
            acc = acc + sample(base, px, py)
        rot = acc / NB
        s = fa["spin"][..., None]
        inn = fa["inner"][..., None]
        cur = fr[sl]
        mixed = rot * s + cur * (1 - s)
        fr[sl] = mixed * inn + cur * (1 - inn)
    img = Image.fromarray(np.clip(fr, 0, 255).astype(np.uint8), "RGBA")

    # vong halo
    gif.seek(int(k * DT / 40) % gif.n_frames)
    g = gif.convert("RGBA")
    layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for fa, (gx, gy) in zip(fans, GIF_C):
        Mr = fa["M"] * RING_AT / GIF_R  # 1 px GIF (tu tam) -> anh; vong nam sat trong mep lo quat
        # anh -> GIF: p_gif = gc + inv(Mr) (p - c)
        Ri = np.linalg.inv(Mr)
        cx, cy = fa["c"]
        coeffs = (Ri[0, 0], Ri[0, 1], gx - Ri[0, 0] * cx - Ri[0, 1] * cy,
                  Ri[1, 0], Ri[1, 1], gy - Ri[1, 0] * cx - Ri[1, 1] * cy)
        # chi lay vanh quanh vong (tranh vong ben canh trong GIF)
        crop = Image.new("RGBA", g.size, (0, 0, 0, 0))
        box = (int(gx - GIF_R - 40), int(gy - GIF_R - 40), int(gx + GIF_R + 40), int(gy + GIF_R + 40))
        crop.paste(Image.composite(g.crop(box), Image.new("RGBA", (box[2] - box[0], box[3] - box[1]), (0, 0, 0, 0)), RING_MASK), box[:2])
        w = crop.transform((W, H), Image.AFFINE, coeffs, resample=Image.BILINEAR)
        layer = Image.alpha_composite(layer, w)
    glow = layer.filter(ImageFilter.GaussianBlur(14))
    img = Image.alpha_composite(img, glow)
    img = Image.alpha_composite(img, layer)
    img = img.crop((x0, y0, x1, y1)).resize((OUT_W, OUT_H), Image.LANCZOS)
    frames.append(img)
    if k % 10 == 0:
        print("frame", k, flush=True)

frames[0].save(outp, save_all=True, append_images=frames[1:], duration=DT, loop=0, quality=88, method=4)
print("saved", outp)
if chk:
    sheet = Image.new("RGBA", (OUT_W * 2, OUT_H * 2), (15, 15, 18, 255))
    for i, k in enumerate((0, 15, 30, 45)):
        f = frames[k]
        sheet.alpha_composite(f, ((i % 2) * OUT_W, (i // 2) * OUT_H))
    sheet.resize((OUT_W * 4, OUT_H * 4), Image.LANCZOS).save(chk)
