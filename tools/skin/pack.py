import io
import runpy
from PIL import Image
from bake import *
finer = runpy.run_path(str(Path(__file__).with_name('bake.py')), init_globals={'fine': True})['maps']
n = len(rest)
assert sorted(set(src)) == list(range(n))
first = {}
new = np.zeros(len(src), int)
extra = []
for i, v in enumerate(src):
    if v not in first:
        first[v] = i
        new[i] = v
    else:
        new[i] = n + len(extra)
        extra.append(i)
uvs = np.zeros((n + len(extra), 2))
uvs[new] = vuv
q = new[Q]
patch = [(i * 4 + c, q[i, c]) for i in range(len(q)) for c in range(4) if q[i, c] != quads[i, c]]
assert len(q) * 4 < 65536 and vuv.min() >= 0 and (vuv.max() < 1)
u2 = lambda a: np.asarray(a).astype('<u2').tobytes()
out = struct.pack('<2H', len(extra), len(patch)) + u2(src[extra]) + u2(np.round(uvs * 65535)) + u2(patch)
for sheet_of in (finer['a'], maps['b'], maps['c'], finer['c']):
    sheet_ = io.BytesIO()
    Image.fromarray(sheet_of).save(sheet_, 'JPEG', quality=86, subsampling=0)
    b = sheet_.getvalue()
    out += struct.pack('<I', len(b)) + b
(ASSETS / 'skin.bin').write_bytes(out)
print(len(out), 'bytes')
