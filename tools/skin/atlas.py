from palm import *
import numpy as np
from scipy import ndimage as nd
from scipy.sparse import coo_matrix, identity
from scipy.sparse.linalg import splu
rest = smooth(pos)
nor = normals(rest)
w = np.vstack([W, H @ W, F @ W])
ctr = rest[quads].mean(1)
fn = np.cross(rest[quads[:, 2]] - rest[quads[:, 0]], rest[quads[:, 3]] - rest[quads[:, 1]])
fn /= np.linalg.norm(fn, axis=1)[:, None] + 1e-12
fw = np.stack([w[:, f * 3:f * 3 + 3].sum(1) for f in range(5)], 1)
J = [[heads[f * 3 + k] for k in range(3)] for f in range(5)]

def unit(v):
    return v / np.linalg.norm(v)

def nailn(f):
    q = [k for k in range(C) if nails[k] and W[faces[k]].sum(0)[:15].reshape(5, 3).sum(1).argmax() == f]
    n = sum((np.cross(pos[faces[k][2]] - pos[faces[k][0]], pos[faces[k][3]] - pos[faces[k][1]]) for k in q))
    return (unit(n), pos[sorted({v for k in q for v in faces[k]})])
NN = [nailn(f) for f in range(5)]
frames = []
for f in range(5):
    along = unit(J[f][2] - J[f][0])
    back = NN[f][0]
    back = unit(back - along * (back @ along))
    frames.append((along, np.cross(along, back), back))
part = np.full(len(quads), -1)
qf = fw[quads].mean(1)
for f in range(5):
    d = unit(J[f][1] - J[f][0])
    L = np.linalg.norm(J[f][1] - J[f][0])
    far = (ctr - J[f][0]) @ d / L
    part[(qf[:, f] > 0.6) & (far > (0.05 if f == 0 else 0.66 if f < 4 else 0.74))] = f
sheet = np.zeros(len(quads), int)
for f in range(-1, 5):
    back = frames[f][2] if f >= 0 else np.array([0, 0, -1.0])
    i = part == f
    sheet[i] = (f + 1) * 2 + (fn[i] @ back > 0)
edge = {}
for i, q in enumerate(quads):
    for a_, b_ in zip(q, np.roll(q, -1)):
        edge.setdefault((min(a_, b_), max(a_, b_)), []).append(i)
nb = [[] for _ in quads]
for l in edge.values():
    if len(l) == 2:
        nb[l[0]].append(l[1])
        nb[l[1]].append(l[0])
for _ in range(12):
    new = sheet.copy()
    for i in range(len(quads)):
        same = [sheet[j] for j in nb[i] if part[j] == part[i]]
        if same.count(sheet[i]) <= 1 and same.count(sheet[i] ^ 1) >= 2:
            new[i] = sheet[i] ^ 1
    if (new == sheet).all():
        break
    sheet = new
SIZE = 1024
G = 7

def relax(sh):
    f = sh // 2 - 1
    bk = sh % 2
    qi = quads[sheet == sh]
    ids = np.unique(qi)
    loc = {v: i for i, v in enumerate(ids)}
    q = np.vectorize(loc.get)(qi)
    if f < 0:
        u = rest[ids][:, :2] * [1 if bk == 0 else -1, 1]
    else:
        u = np.stack([rest[ids] @ frames[f][1] * (1 if bk else -1), rest[ids] @ frames[f][0]], 1)
    e = np.vstack([q[:, [0, 1]], q[:, [1, 2]], q[:, [2, 3]], q[:, [3, 0]], q[:, [0, 2]], q[:, [1, 3]]])
    L = np.linalg.norm(rest[ids][e[:, 0]] - rest[ids][e[:, 1]], axis=1)
    L = np.maximum(L, 1e-05)
    k = 1 / L
    n = len(ids)
    G_ = coo_matrix((np.r_[k, k, -k, -k], (np.r_[e[:, 0], e[:, 1], e[:, 0], e[:, 1]], np.r_[e[:, 0], e[:, 1], e[:, 1], e[:, 0]])), (n, n)).tocsc()
    lu = splu((G_ + identity(n) * 0.001 * k.mean()).tocsc())
    for it in range(400):
        d = u[e[:, 0]] - u[e[:, 1]]
        l = np.linalg.norm(d, axis=1)[:, None] + 1e-12
        d = d / l * L[:, None]
        r = np.zeros_like(u)
        np.add.at(r, e[:, 0], d * k[:, None])
        np.add.at(r, e[:, 1], -d * k[:, None])
        u = lu.solve(r + u * 0.001 * k.mean())
    if f < 0:
        y = u[:, 1]
        u[:, 1] = np.where(y < -0.1, -0.1 + (y + 0.1) * 0.45, y)
    u = u - u.min(0)
    u[:, 1] = u[:, 1].max() - u[:, 1]
    return (ids, u)
charts = [relax(s) for s in range(12)]
ext = [c[1].max(0) for c in charts]

def place(K):
    S = SIZE / K
    g = G / K
    free = [(0.0, 0.0, S, S)]
    o = {}
    for s in sorted(range(12), key=lambda s: -ext[s][0] * ext[s][1]):
        w_, h_ = (ext[s][0] + g, ext[s][1] + g)
        fit = [(min(r[2] - w_, r[3] - h_), r) for r in free if r[2] >= w_ and r[3] >= h_]
        if not fit:
            return None
        x, y, _, _ = min(fit)[1]
        o[s] = (x + g / 2, y + g / 2)
        nf = []
        for fx, fy, fw_, fh in free:
            if x >= fx + fw_ or x + w_ <= fx or y >= fy + fh or (y + h_ <= fy):
                nf.append((fx, fy, fw_, fh))
                continue
            if x > fx:
                nf.append((fx, fy, x - fx, fh))
            if x + w_ < fx + fw_:
                nf.append((x + w_, fy, fx + fw_ - x - w_, fh))
            if y > fy:
                nf.append((fx, fy, fw_, y - fy))
            if y + h_ < fy + fh:
                nf.append((fx, y + h_, fw_, fy + fh - y - h_))
        free = [r for i, r in enumerate(nf) if not any((j != i and q[0] <= r[0] and (q[1] <= r[1]) and (q[0] + q[2] >= r[0] + r[2]) and (q[1] + q[3] >= r[1] + r[3]) and (q != r or j < i) for j, q in enumerate(nf)))]
    return o
K = 900
while place(K) is None and K > 100:
    K -= 1
orig = place(K)
UV = {s: np.zeros((len(rest), 2)) for s in range(12)}
for s in range(12):
    UV[s][charts[s][0]] = (charts[s][1] + orig[s]) * K / SIZE
src = []
vuv = []
ids = {}
Q = []
for q, s in zip(quads, sheet):
    r = []
    for v in q:
        key = (v, s)
        if key not in ids:
            ids[key] = len(src)
            src.append(v)
            vuv.append(UV[s][v])
        r.append(ids[key])
    Q.append(r)
src = np.array(src)
vuv = np.array(vuv)
Q = np.array(Q)
T = np.vstack([Q[:, [0, 1, 2]], Q[:, [0, 2, 3]]])

def raster(att):
    out = np.zeros((SIZE, SIZE, att.shape[1]))
    hit = np.zeros((SIZE, SIZE), bool)
    for t in T:
        p = vuv[t] * SIZE - 0.5
        lo = np.floor(p.min(0)).astype(int)
        hi = np.ceil(p.max(0)).astype(int) + 1
        xs, ys = np.meshgrid(np.arange(lo[0], hi[0]), np.arange(lo[1], hi[1]))
        a, b, c = p
        d = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(d) < 1e-09:
            continue
        u = ((xs - a[0]) * (c[1] - a[1]) - (ys - a[1]) * (c[0] - a[0])) / d
        v = ((b[0] - a[0]) * (ys - a[1]) - (b[1] - a[1]) * (xs - a[0])) / d
        m = (u >= -0.0001) & (v >= -0.0001) & (u + v <= 1.0001)
        A_ = att[t]
        y, x = (ys[m], xs[m])
        u, v = (u[m][:, None], v[m][:, None])
        out[y, x] = A_[0] * (1 - u - v) + A_[1] * u + A_[2] * v
        hit[y, x] = 1
    i = nd.distance_transform_edt(~hit, return_distances=False, return_indices=True)
    return (out[i[0], i[1]], hit)
