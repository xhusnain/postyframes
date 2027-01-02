import numpy as np
from atlas import *
from scipy.interpolate import splprep, splev
from scipy.spatial import cKDTree
m, hit = raster(np.hstack([rest[src], nor[src], w[src]]))
m = m.astype('f4').astype(float)
p = m[..., :3]
n = m[..., 3:6]
n /= np.linalg.norm(n, axis=2)[..., None]
ww = m[..., 6:]
fin = np.stack([ww[..., f * 3:f * 3 + 3].sum(2) for f in range(5)], 2)
ss = lambda a, b, x: (lambda k: k * k * (3 - 2 * k))(np.clip((x - a) / (b - a), 0, 1))
rng = np.random.default_rng(7)
fine = globals().get('fine', False)

def noise(q, f, seed, oct=1):
    out = np.zeros(q.shape[:2])
    amp = 1
    tot = 0
    for o in range(oct):
        g = np.random.default_rng(seed * 31 + o).uniform(-1, 1, (32, 32, 32))
        x = q * f * 2 ** o
        i = np.floor(x).astype(int)
        u = x - i
        u = u * u * (3 - 2 * u)
        v = 0
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1):
                    v = v + g[(i[..., 0] + a) % 32, (i[..., 1] + b) % 32, (i[..., 2] + c) % 32] * np.where(a, u[..., 0], 1 - u[..., 0]) * np.where(b, u[..., 1], 1 - u[..., 1]) * np.where(c, u[..., 2], 1 - u[..., 2])
        out += v * amp
        tot += amp
        amp *= 0.5
    return out / tot
n1 = noise(p, 14, 1, 3)
n2 = noise(p, 45, 2, 2)
n3 = noise(p, 5, 3, 2)
wob = noise(p, 22, 4, 2)
h = np.zeros(p.shape[:2])
dark = np.zeros_like(h)
red = np.zeros_like(h)
val = np.zeros_like(h)
rough = np.full_like(h, 0.7)
nail = np.zeros_like(h)
tip = np.zeros_like(h)

if fine:
    uneven = np.clip(0.9 + 1.2 * noise(p, 24, 70, 2) + 0.7 * noise(p, 90, 71, 2), 0.45, 1.35)
    jolt = noise(p, 85, 72, 2) * 0.0016 + noise(p, 30, 73, 2) * 0.0022

def groove(d, wide, deep, ink, mask, bulge=0.22):
    global h, dark
    if fine:
        d = d + jolt
        wide = wide * (0.7 + 0.35 * uneven)
        mask = mask * uneven
    g = np.exp(-(d / wide) ** 2) * mask
    h -= g * deep
    h += np.exp(-((np.abs(d) - 2.6 * wide) / (1.5 * wide)) ** 2) * mask * deep * bulge
    dark = np.maximum(dark, g * ink)
turn = ss(0.15, 0.85, fin[..., 0])[..., None]
way = turn * -frames[0][2] + (1 - turn) * np.array([0, 0, 1.0])
way /= np.linalg.norm(way, axis=2)[..., None]
face = (way * n).sum(2)
front = ss(-0.35, 0.3, face)
back = 1 - ss(-0.25, 0.2, face)
palmf = ss(-0.1, 0.3, n[..., 2])

def crease(y, x, wide, deep, ink, mask, seed, left=9, right=9):
    g = np.random.default_rng(900 + seed).uniform(0, 1, 24)
    u = (x + 2.2) * 3.4
    i = np.clip(np.floor(u).astype(int), 0, 21)
    t = u - i
    t = t * t * (3 - 2 * t)
    v = g[i] * (1 - t) + g[i + 1] * t
    run = ss(-left - 0.3, -left + 0.3, x) * (1 - ss(right - 0.3, right + 0.3, x))
    k = (0.35 + 0.75 * v) * run
    groove(y, wide * (0.75 + 0.75 * v), deep * k, ink * k, mask, 0.12)
fr = front * (0.62 + 0.38 * ss(0.1, 0.8, face)) * (0.85 + 0.6 * n1).clip(0.35, 1.1)
for f in range(5):
    own = ss(0.45, 0.75, fin[..., f])
    a0, a1, a2 = [np.array(j) for j in J[f]]
    ids = np.where((w.argmax(1) // 3 == f) & (w.argmax(1) < 15))[0]
    d2 = unit(a2 - a1)
    end = (rest[ids] @ d2).max()
    a3 = a2 + d2 * (end - a2 @ d2)
    acr = frames[f][1]
    hw = 0.046 if f else 0.055
    if f == 4:
        hw = 0.036

    def at(c, d):
        return ((p - c) @ d, (p - c) @ acr / hw)
    d01 = unit(a1 - a0)
    d12 = unit(a2 - a1)
    mid1 = unit(d01 + d12)
    ends = np.random.default_rng(40 + f).uniform(0.15, 1.35, 12)
    if f:
        y, x = at(a1, mid1)
        wv = wob * 0.0045 + n2 * 0.0015
        lens = 1 - 0.55 * np.clip(x, -1.2, 1.2) ** 2
        crease(y - 0.006 * lens + wv, x, 0.0026, 0.0017, 0.36, fr * own, f * 9, ends[0] + 0.35, 9)
        crease(y + 0.006 * lens + wv * 1.3, x, 0.0024, 0.0014, 0.31, fr * own, f * 9 + 1, 9 if f % 2 else ends[1] * 0.6, ends[2] * 0.6 if f % 2 else 9)
        crease(y - 0.001 + 0.007 * x + wv * 2, x, 0.0016, 0.0008, 0.16, front * own, f * 9 + 2, 0.5, 0.4)
        y, x = at(a2, d12)
        crease(y - 0.002 + 0.0015 * x * x + wob * 0.006, x, 0.0025, 0.0015, 0.33, fr * own, f * 9 + 3, 9 if f != 3 else 0.6, ends[4] + 0.3)
        crease(y + 0.006 + 0.003 * x + wob * 0.007, x, 0.0017, 0.0008, 0.16, front * own, f * 9 + 4, ends[5] * 0.5, ends[6] * 0.5)
        L = np.linalg.norm(a1 - a0)
        y, x = at(a0 + d01 * L * (0.5 if f != 4 else 0.6), d01)
        base = ss(0.25, 0.55, fin[..., f])
        crease(y - 0.003 * x * x + wob * 0.006, x, 0.0026, 0.0015, 0.32, fr * base, f * 9 + 5, ends[7] + 0.3, 9)
        crease(y + 0.008 + 0.006 * x + wob * 0.007, x, 0.0018, 0.0009, 0.18, front * base, f * 9 + 6, ends[8] * 0.5, ends[9] * 0.6)
        kn = [(a1, mid1, 1.0, 7), (a2, d12, 0.55, 5)]
    else:
        y, x = at(a2, d12)
        crease(y + wob * 0.007, x, 0.0027, 0.0018, 0.36, fr * own, 7)
        crease(y + 0.011 - 0.004 * x + wob * 0.008, x, 0.002, 0.0011, 0.2, front * own, 8, 0.3, 0.9)
        y, x = at(a1, d01)
        crease(y - 0.01 + wob * 0.007, x, 0.0026, 0.0014, 0.26, fr * own, 60, 0.9, 9)
        crease(y + 0.004 + 0.012 * x + wob * 0.007, x, 0.002, 0.0011, 0.22, front * own, 61, 0.8, 0.4)
        kn = [(a2, mid1, 1.0, 7)]
    for c, d, am, cnt in kn:
        y, x = at(c, d)
        y = y - 0.002
        side = np.clip(1 - (x / 1.25) ** 2, 0, 1)
        for k in range(cnt):
            o = ((k - (cnt - 1) / 2) * 0.0078 + [0.0012, -0.0022, 0.0018, -0.0008, 0.0024, -0.0016, 0.0006][(k + f * 3) % 7]) * (1 if am == 1 else 0.85)
            lens = o * (0.38 + 0.62 * np.sqrt(side)) + noise(p + k * 1.9, 20, 77 + k, 2) * 0.0075 + n2 * 0.002
            far = abs(k - (cnt - 1) / 2) / (cnt / 2)
            part = ss(-0.35, 0.4, noise(p + k * 3.7, 18, 9) + 0.18) * [1, 0.55, 0.85, 1.1, 0.6, 0.9, 0.5][(k + f * 2) % 7]
            groove(y - lens, 0.0016 + 0.0005 * n1, 0.0019 * am * (1 - 0.45 * far), 0.27 * am * (1 - 0.45 * far), back * own * part * ss(0, 0.5, side), 0.5)
        blob = np.exp(-(y / 0.03) ** 2 - (x / 1.0) ** 2) * back * own
        red += blob * 0.55 * am
        val -= blob * 0.1 * am
        h += blob * 0.001
    y, x = at(a3, d12)
    t = ss(-0.16, -0.015, y)
    red += own * t * (0.52 * front + 0.28 * (1 - front))
    val -= own * t * 0.05 * front
    Nn, pts = NN[f]
    c0 = pts.mean(0)
    al = unit(d12 - Nn * (d12 @ Nn))
    ac = np.cross(al, Nn)
    q = p - c0
    s = (pts - c0) @ al
    r_ = (pts - c0) @ ac
    sl, sh_ = (s.min(), s.max())
    wl, wh = (r_.min(), r_.max())
    Y = (q @ al - (sl + sh_) / 2) / ((sh_ - sl) / 2) * 1.0
    X = (q @ ac - (wl + wh) / 2) / ((wh - wl) / 2) * 1.02
    e = (np.abs(X) ** 3.2 + np.abs(np.where(Y > 0, Y * 1.0, Y * 0.98)) ** 3.2) ** (1 / 3.2)
    on = own * (1 - front) * (np.abs(q @ Nn) < 0.05)
    k = 1 - ss(0.9, 0.95, e)
    nail = np.maximum(nail, k * on)
    sc = (sh_ - sl) / 2
    fold = (e - 0.95) * sc * 0.8
    low = ss(0.75, 0.35, Y)
    groove(fold, 0.0022, 0.003, 0.55, on * (0.35 + 0.65 * low), 0)
    edge = 0.7 - 0.1 * X * X
    tip = np.maximum(tip, ss(edge - 0.03, edge + 0.03, Y) * k * on)
    lun = 1 - ss(0.3, 0.42, np.hypot(X * 0.62, (Y + 1.0) * 0.9))
    tip = np.maximum(tip, lun * k * on * 0.35)
    cut = np.exp(-((e - 1.06) / 0.07) ** 2) * on * low
    red += cut * 0.25
    rough -= cut * 0.05

def line(pts, wide, deep, ink, jit=0.004, seed=0):
    pts = np.array(pts, float)
    t, _ = splprep(pts.T, s=0, k=min(3, len(pts) - 1))
    g = np.stack(splev(np.linspace(0, 1, 160), t), 1)
    d, i = cKDTree(g).query((p[..., :2] + np.stack([wob, noise(p, 22, 40 + seed, 2)], -1) * jit).reshape(-1, 2))
    d = d.reshape(h.shape)
    u = i.reshape(h.shape) / 159
    fade = ss(0, 0.12, u) * ss(1, 0.65, u) * (0.72 + 0.75 * n1 + 0.25 * n2).clip(0.2, 1.1)
    groove(d, wide * (1.1 + 0.5 * n1), deep * 0.85, ink * 0.82, palmf * fade * (1 - ss(0.5, 0.9, fin[..., 1:].max(2))))
line([(-0.235, 0.405), (-0.17, 0.4), (-0.1, 0.345), (-0.058, 0.25), (-0.052, 0.15), (-0.085, 0.05)], 0.0027, 0.0027, 0.54, seed=1)
line([(-0.235, 0.415), (-0.16, 0.415), (-0.06, 0.375), (0.04, 0.315), (0.12, 0.25), (0.165, 0.2)], 0.0026, 0.003, 0.48, seed=2)
line([(0.235, 0.345), (0.17, 0.345), (0.09, 0.375), (0.0, 0.42), (-0.05, 0.47), (-0.07, 0.515)], 0.0027, 0.0026, 0.52, seed=3)
line([(-0.02, 0.09), (0.018, 0.17), (0.012, 0.27), (0.035, 0.37)], 0.0017, 0.001, 0.2, seed=4, jit=0.01)
line([(-0.16, -0.005), (-0.06, 0.012), (0.05, 0.012), (0.15, -0.01)], 0.0026, 0.0022, 0.34, seed=5)
line([(-0.16, -0.035), (-0.05, -0.022), (0.06, -0.024), (0.15, -0.04)], 0.0022, 0.0016, 0.24, seed=6)
for k in range(70):
    x, y = (rng.uniform(-0.2, 0.19), rng.uniform(0.06, 0.5))
    a = rng.choice([rng.normal(0.5, 0.35), rng.normal(-0.7, 0.3), rng.normal(1.5, 0.25)])
    L = rng.uniform(0.03, 0.085)
    dx, dy = (np.cos(a) * L, np.sin(a) * L)
    line([(x - dx, y - dy), (x + rng.normal(0, 0.012), y + rng.normal(0, 0.012)), (x + dx, y + dy)], 0.0013, rng.uniform(0.0003, 0.0007), rng.uniform(0.05, 0.14), seed=7, jit=0.009)

def fam(a, f, sd):
    q = p[..., 0] * np.cos(a) + p[..., 1] * np.sin(a) + p[..., 2] * 0.4 + noise(p, 30, sd, 2) * 0.007
    return np.abs(q * f % 1 - 0.5) * 2
mesh = np.minimum(fam(0.5, 150, 50), np.minimum(fam(2.0, 135, 51), fam(1.2, 105, 52)))
skinl = 1 - ss(0, 0.38, mesh)
h -= skinl * (0.00026 * back + 0.00012 * front) * (0.8 + 0.8 * n1) * (1 - nail)
dark = np.maximum(dark, skinl * (0.05 * back + 0.035 * front) * (1 - nail))
def cells(f, seed):
    g = np.random.default_rng(seed).uniform(0.08, 0.92, (32, 32, 32, 3))
    q = p * f
    at = np.floor(q).astype(int)
    one = np.full(h.shape, 9.0)
    two = np.full(h.shape, 9.0)
    for k in range(27):
        o = np.array([k % 3 - 1, k // 3 % 3 - 1, k // 9 - 1])
        c = at + o
        e = ((c + g[c[..., 0] % 32, c[..., 1] % 32, c[..., 2] % 32] - q) ** 2).sum(-1)
        two = np.minimum(two, np.maximum(one, e))
        one = np.minimum(one, e)
    return np.sqrt(one), np.sqrt(two)
pits = np.zeros_like(h)
if fine:
    grow = np.clip(0.75 + 0.9 * n1 + 0.5 * n2, 0.25, 1.3) * (1 - nail)
    near, next_ = cells(95, 80)
    h -= (1 - ss(0, 0.3, next_ - near)) * grow * (0.0005 * back + 0.00034 * front)
    near, next_ = cells(175, 81)
    h -= (1 - ss(0, 0.35, next_ - near)) * grow * (0.00022 * back + 0.00024 * front)
    near, _ = cells(84, 82)
    pits = (1 - ss(0.1, 0.27, near)) * grow * back
    h -= pits * 0.0005
    h += noise(p, 38, 83, 2) * 0.0011 * (1 - nail)
    dark = np.maximum(dark, pits * 0.11)
b = lambda x, y, r, s=1: np.exp(-(((p[..., 0] - x) ** 2 + ((p[..., 1] - y) * s) ** 2) / r ** 2))
palmish = palmf * (1 - ss(0.4, 0.8, fin[..., 1:].max(2))) * ss(-0.02, 0.06, p[..., 1])
red += palmish * (0.42 * b(-0.17, 0.2, 0.14) + 0.42 * b(0.15, 0.22, 0.14, 0.8) + 0.36 * (b(-0.11, 0.5, 0.06) + b(0.01, 0.5, 0.06) + b(0.1, 0.47, 0.06) + b(0.18, 0.42, 0.05)) - 0.28 * b(-0.01, 0.28, 0.1))
red += n1 * 0.3 + n2 * 0.14 + n3 * 0.2
val += n3 * 0.05 + n1 * 0.035 + n2 * 0.03 - 0.02
mott = ss(-0.15, 0.65, noise(p, 52, 60, 3)) * (palmish + front * 0.5).clip(0, 1)
val += mott * 0.05
red -= mott * 0.34
bk = (1 - ss(-0.5, -0.1, n[..., 2])) * ss(-0.3, 0.0, p[..., 1])

def vein(pts, wd, am):
    global h, red, val
    pts = np.array(pts, float)
    t, _ = splprep(pts.T, s=0, k=min(3, len(pts) - 1))
    g = np.stack(splev(np.linspace(0, 1, 200), t), 1)
    d, i = cKDTree(g).query((p[..., :2] + wob[..., None] * 0.006).reshape(-1, 2))
    d = d.reshape(h.shape)
    u = i.reshape(h.shape) / 199
    g = np.exp(-(d / wd) ** 2) * bk * ss(0, 0.15, u) * ss(1, 0.8, u) * am
    h += g * 0.0016
    red -= g * 0.38
    val -= g * 0.02
vein([(0.15, 0.02), (0.13, 0.15), (0.15, 0.28), (0.155, 0.4), (0.16, 0.5)], 0.015, 1)
vein([(0.13, 0.15), (0.07, 0.25), (0.055, 0.36), (0.05, 0.47)], 0.015, 0.9)
vein([(-0.02, 0.0), (-0.03, 0.14), (-0.06, 0.26), (-0.07, 0.38), (-0.065, 0.48)], 0.016, 1)
rough = np.where(1, 0.7 - 0.05 * back + 0.07 * n2 + 0.05 * n1, 0) + dark * 0.18 + 0.05 * palmish
rough = rough + pits * 0.08 + (noise(p, 50, 84, 2) * 0.1 if fine else 0)
rough = rough - 0.05 * np.clip(red, 0, 1) * front
rough = rough * (1 - nail) + 0.36 * nail + nail * tip * 0.1
red *= 1 - nail
val *= 1 - nail
dark *= 1 - 0.9 * nail * 1

def grad(a):
    du = np.zeros_like(a)
    dv = np.zeros_like(a)
    du[:, 1:-1] = (a[:, 2:] - a[:, :-2]) / 2
    dv[1:-1] = (a[2:] - a[:-2]) / 2
    return (du, dv)
pu, pv = zip(*[grad(p[..., i]) for i in range(3)])
pu = np.stack(pu, -1)
pv = np.stack(pv, -1)
hs = nd.gaussian_filter(h, 0.45)
hu, hv = grad(hs)
lu = np.linalg.norm(pu, axis=2)
lv = np.linalg.norm(pv, axis=2)
lo = 0.6 / K
sx = np.clip(hu / np.maximum(lu, lo), -1.2, 1.2)
sy = np.clip(hv / np.maximum(lv, lo), -1.2, 1.2)
er = nd.binary_erosion(hit, iterations=2)
idx = nd.distance_transform_edt(~er, return_distances=False, return_indices=True)
fill = lambda a: a[idx[0], idx[1]]
sx, sy, red, val, dark, rough, nail, tip = map(fill, (sx, sy, red, val, dark, rough, nail, tip))
inner = fill(front * ss(-0.12, 0.06, p[..., 1]))
ln = np.sqrt(sx * sx + sy * sy + 1)
u8 = lambda a: (np.clip(a, 0, 1) * 255 + 0.5).astype('u1')
maps = dict(a=np.dstack([u8(-sx / ln * 0.5 + 0.5), u8(sy / ln * 0.5 + 0.5), u8(rough)]), b=np.dstack([u8(inner), u8(red * 0.33 + 0.33), u8(val * 1.6 + 0.5)]), c=np.dstack([u8(nail), u8(tip), u8(dark)]))
