"""Do mep trong lo quat (noi vong LED co dinh nam): quet tia tu tam, tim cho do sang tut manh nhat
(ben trong: canh/la tan nhiet/LED -> ben ngoai: mep vo toi). Khop elip ben vung cho ca 3 quat."""
import json, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

s = sys.argv[1]
init = json.load(open(rf"{s}\rims_auto.json"))
init[0] = json.load(open(rf"{s}\rims.json"))[0]  # quat 1: elip cung hinh dang lam diem xuat phat
im = Image.open(rf"{s}\gpu_dl\a0.bin").convert("RGBA")
lum_img = im.convert("L").filter(ImageFilter.GaussianBlur(1.5))
L = np.asarray(lum_img, np.float32) / 255
H, W = L.shape


def samp(x, y):
    x = np.clip(x, 0, W - 1.001); y = np.clip(y, 0, H - 1.001)
    xi, yi = x.astype(int), y.astype(int); fx, fy = x - xi, y - yi
    return (L[yi, xi] * (1 - fx) + L[yi, xi + 1] * fx) * (1 - fy) + (L[yi + 1, xi] * (1 - fx) + L[yi + 1, xi + 1] * fx) * fy


def fit(x, y):
    A = np.stack([x * x, x * y, y * y, x, y], 1)
    p, *_ = np.linalg.lstsq(A, np.ones_like(x), rcond=None)
    a, b, c, d, e = p
    M = np.array([[a, b / 2], [b / 2, c]])
    c0 = np.linalg.solve(2 * M, -np.array([d, e]))
    k = 1 + c0 @ M @ c0
    w, v = np.linalg.eigh(M / k)
    ax = 1 / np.sqrt(w)
    return c0, v[:, 0] * ax[0], v[:, 1] * ax[1]


def param_r(c0, e1, e2, x, y):
    Mi = np.linalg.inv(np.array([[e1[0], e2[0]], [e1[1], e2[1]]]))
    q = Mi @ np.stack([x - c0[0], y - c0[1]])
    return np.hypot(q[0], q[1])


out = []
dbg = im.convert("RGB")
dr = ImageDraw.Draw(dbg)
for i, f in enumerate(init):
    c0, e1, e2 = np.array(f["c"]), np.array(f["e1"]), np.array(f["e2"])
    rho = np.linspace(0.82, 1.15, 120)
    ex, ey = [], []
    for t in np.linspace(0, 2 * np.pi, 240, endpoint=False):
        d = e1 * np.cos(t) + e2 * np.sin(t)
        xs, ys = c0[0] + rho * d[0], c0[1] + rho * d[1]
        if xs.min() < 2 or ys.min() < 2 or xs.max() > W - 3 or ys.max() > H - 3:
            continue
        prof = samp(xs, ys)
        # tut sang: trung binh 4 mau trong - 6 mau ngoai, ben ngoai phai toi that
        best, bj = 0, -1
        for j in range(4, len(rho) - 8):
            inside = prof[j - 4:j].mean()
            outside = prof[j:j + 8].mean()
            sc = inside - outside
            if outside < 0.22 and sc > best:
                best, bj = sc, j
        if bj > 0 and best > 0.025:
            ex.append(xs[bj]); ey.append(ys[bj])
    ex, ey = np.array(ex), np.array(ey)
    use = np.ones(len(ex), bool)
    for _ in range(5):
        cc, a1, a2 = fit(ex[use], ey[use])
        rr = param_r(cc, a1, a2, ex, ey)
        use = np.abs(rr - 1) < 0.035
    print(i, "pts", len(ex), "used", use.sum(), "c", cc.round(1), "axes", np.linalg.norm(a1).round(1), np.linalg.norm(a2).round(1))
    out.append({"c": cc.tolist(), "e1": a1.tolist(), "e2": a2.tolist()})
    for x_, y_, u in zip(ex, ey, use):
        dr.point((x_, y_), fill=(0, 255, 0) if u else (255, 0, 0))
    pts = [(cc[0] + a1[0] * np.cos(t) + a2[0] * np.sin(t), cc[1] + a1[1] * np.cos(t) + a2[1] * np.sin(t)) for t in np.linspace(0, 2 * np.pi, 300)]
    dr.line(pts, fill=(255, 255, 0), width=1)

json.dump(out, open(rf"{s}\rims_edge.json", "w"))
dbg.crop((200, 440, 760, 1000)).resize((840, 840), Image.LANCZOS).save(rf"{s}\edge1.png")
dbg.crop((640, 230, 1740, 830)).save(rf"{s}\edge23.png")
