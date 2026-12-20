"""Do vien LED quat tren anh goc a0 (card nghieng 3/4) va khop elip. In tham so + anh kiem tra."""
import sys, json
import numpy as np
from PIL import Image, ImageDraw

src, out_png, out_json = sys.argv[1], sys.argv[2], sys.argv[3]
im = Image.open(src).convert("RGBA")
a = np.asarray(im, np.float32) / 255.0
r, g, b, al = a[..., 0], a[..., 1], a[..., 2], a[..., 3]
mx, mn = np.maximum(np.maximum(r, g), b), np.minimum(np.minimum(r, g), b)
sat = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
led = (sat > 0.45) & (mx > 0.45) & (al > 0.5)

GUESS = [(492, 708), (990, 570), (1440, 450)]
H, W = led.shape
yy, xx = np.nonzero(led)
fits = []
dbg = im.convert("RGB")
d = ImageDraw.Draw(dbg)


def fit_ellipse(x, y):
    # conic ax^2+bxy+cy^2+dx+ey=1 (least squares)
    A = np.stack([x * x, x * y, y * y, x, y], 1)
    p, *_ = np.linalg.lstsq(A, np.ones_like(x), rcond=None)
    a_, b_, c_, d_, e_ = p
    M = np.array([[a_, b_ / 2], [b_ / 2, c_]])
    c0 = np.linalg.solve(2 * M, -np.array([d_, e_]))
    k = 1 + c0 @ M @ c0
    w, v = np.linalg.eigh(M / k)
    ax = 1 / np.sqrt(w)  # ban truc
    return c0, ax, v


for i, (gx, gy) in enumerate(GUESS):
    dx, dy = xx - gx, yy - gy
    dist = np.hypot(dx, dy)
    sel = (dist > 150) & (dist < 330)
    # loai diem gan quat ben canh hon
    for j, (ox, oy) in enumerate(GUESS):
        if j != i:
            sel &= np.hypot(xx - ox, yy - oy) > dist
    px_, py_ = xx[sel].astype(np.float64), yy[sel].astype(np.float64)
    # moi goc lay diem xa nhat (vien ngoai), bo phan xa tren canh
    ang = np.arctan2(py_ - gy, px_ - gx)
    bins = np.floor((ang + np.pi) / (2 * np.pi) * 180).astype(int)
    keep_x, keep_y = [], []
    dd = np.hypot(px_ - gx, py_ - gy)
    for bb in np.unique(bins):
        m = bins == bb
        k = np.argmax(dd[m])
        keep_x.append(px_[m][k]); keep_y.append(py_[m][k])
    kx, ky = np.array(keep_x), np.array(keep_y)
    # 2 vong loc ngoai lai
    use = np.ones(len(kx), bool)
    for _ in range(3):
        c0, ax, v = fit_ellipse(kx[use], ky[use])
        # khoang cach chuan hoa
        q = np.stack([kx - c0[0], ky - c0[1]], 1) @ v
        rr = np.hypot(q[:, 0] / ax[0], q[:, 1] / ax[1])
        use = np.abs(rr - 1) < 0.06
    # truc lon / truc nho thanh vector
    e1 = v[:, 0] * ax[0]
    e2 = v[:, 1] * ax[1]
    fits.append({"c": c0.tolist(), "e1": e1.tolist(), "e2": e2.tolist(), "n": int(use.sum()), "of": len(kx)})
    for x_, y_, u in zip(kx, ky, use):
        d.ellipse((x_ - 3, y_ - 3, x_ + 3, y_ + 3), fill=(0, 255, 0) if u else (255, 0, 0))
    pts = [(c0[0] + e1[0] * np.cos(t) + e2[0] * np.sin(t), c0[1] + e1[1] * np.cos(t) + e2[1] * np.sin(t)) for t in np.linspace(0, 2 * np.pi, 120)]
    d.line(pts, fill=(255, 255, 0), width=3)

print(json.dumps(fits, indent=1))
json.dump(fits, open(out_json, "w"))
dbg.resize((dbg.width // 2, dbg.height // 2)).save(out_png)
