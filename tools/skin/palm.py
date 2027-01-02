import struct
from pathlib import Path
import numpy as np
ASSETS = Path(__file__).resolve().parents[2] / 'assets'
D = (ASSETS / 'palm.bin').read_bytes()
P, C, R = struct.unpack('<3H', D[:6])
o = 6

def i2(n):
    global o
    a = np.frombuffer(D, '<i2', n, o).astype(float)
    o += 2 * n
    return a
pos = i2(P * 3).reshape(-1, 3) / 16000
faces = [list(map(int, f)) for f in np.frombuffer(D, '<u2', C * 4, o).reshape(-1, 4)]
o += C * 8
faces.append(list(map(int, np.frombuffer(D, '<u2', R, o))))
o += R * 2
nails = np.append(np.frombuffer(D, 'u1', C, o), 0)
o += C
W = np.zeros((P, 16))
for p in range(P):
    n = D[o]
    o += 1
    for k in range(n):
        W[p, D[o]] = D[o + 1] / 255
        o += 2
heads = i2(45).reshape(15, 3) / 16000
poses = i2(9 * 15 * 4).reshape(9, 15, 4) / 32000
known = {}
edges = []
beside = []
quads = []
around = [[] for _ in range(P)]
joined = [[] for _ in range(P)]
for k, f in enumerate(faces):
    own = []
    for i in range(len(f)):
        a, b = (f[i], f[(i + 1) % len(f)])
        key = (min(a, b), max(a, b))
        if key not in known:
            known[key] = len(edges)
            edges.append((a, b))
            beside.append([])
        beside[known[key]].append(k)
        own.append(known[key])
    for i in range(len(f)):
        around[f[i]].append(k)
        quads.append((f[i], own[i], k, own[i - 1]))
for e, (a, b) in enumerate(edges):
    joined[a].append(e)
    joined[b].append(e)
M = len(edges)
quads = np.array([(a, P + b, P + M + c, P + d) for a, b, c, d in quads])
import scipy.sparse as sp

def mat(rows, n):
    r = []
    c = []
    v = []
    for i, l in enumerate(rows):
        for j in l:
            r.append(i)
            c.append(j)
            v.append(1 / len(l))
    return sp.csr_matrix((v, (r, c)), (len(rows), n))
F = mat(faces, P)
H = mat(edges, P)
A = mat(around, len(faces))
J = mat(joined, M)
N = np.array([len(a) for a in around])[:, None]

def smooth(p):
    mid = F @ p
    half = H @ p
    a = (A @ mid + 2 * (J @ half) + (N - 3) * p) / N
    return np.vstack([a, (half * 2 + np.array([mid[b[0]] + mid[b[1]] for b in beside])) * 0.25, mid])

def normals(out):
    a, b, c, d = (out[quads[:, i]] for i in range(4))
    n = np.cross(c - a, d - b)
    r = np.zeros_like(out)
    for i in range(4):
        np.add.at(r, quads[:, i], n)
    return r / np.linalg.norm(r, axis=1)[:, None]
