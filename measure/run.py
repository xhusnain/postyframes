import math, os, re, shutil, subprocess, glob
from PIL import Image, ImageChops
os.makedirs("seen", exist_ok=True)
BINS = {"old": "/tmp/old-pf", "new": "/tmp/new-pf"}
for b in BINS.values():
    print("BINARY", b, subprocess.run(["sha256sum", b], capture_output=True, text=True).stdout.split()[0][:16])

def film(w, h, css, body, dur):
    return f'<film width="{w}" height="{h}" fps="30"><style>{css}</style><scene duration="{dur}s" style="background: #eeeeee; padding: 0px">{body}</scene></film>'

stripes = "background: repeating-linear-gradient(90deg, #44aa88 0px, #44aa88 40px, #228855 40px, #228855 80px)"
cards = "".join(f'<div style="position: absolute; left: {x}px; top: {y}px; width: 260px; height: 160px; background: #ffffff; border-radius: 24px; box-shadow: 0px 12px 30px #0006; font-size: 44px; color: #123; padding: 20px">Card {x // 400}.{y // 300}</div>' for x in range(100, 2900, 400) for y in range(100, 2200, 300))
turn = "@keyframes turn { from { transform: rotateX(20deg) rotateZ(-4deg) } to { transform: rotateX(48deg) rotateZ(-18deg) } } @keyframes spin { from { transform: translate(0px, 0px) } to { transform: translate(200px, 100px) } }"
def plane(x, y, w, h, inner):
    return f'<div style="position: absolute; left: {x}px; top: {y}px; width: {w}px; height: {h}px; {stripes}; animation: turn 4s linear both">{inner}</div>'
FILMS = {
    "fits-twice": film(1920, 1080, turn, plane(-500, -400, 2920, 1880, cards[:len(cards) // 2]), 4),
    "huge": film(1920, 1080, turn, plane(-2000, -2000, 6000, 5000, cards), 4),
    "huge-moving": film(1920, 1080, turn, plane(-2000, -2000, 6000, 5000, f'<div style="position: absolute; left: 2200px; top: 2200px; width: 300px; height: 300px; background: #cc3333; animation: spin 4s linear both"></div>' + cards), 4),
    "inside": film(1920, 1080, turn, plane(560, 290, 800, 500, ""), 4),
}
for name, text in FILMS.items():
    open(f"seen/{name}.html", "w").write(text)
    got = {k: [] for k in BINS}
    for i in range(5):
        for k, b in BINS.items():
            r = subprocess.run(["/usr/bin/time", "-f", "TIME %e %U %S %M", b, "render", f"seen/{name}.html", "-o", f"/tmp/{name}-{k}.mp4"], capture_output=True, text=True, env=dict(os.environ, PF_CORES="4"))
            assert r.returncode == 0, r.stdout + r.stderr
            e, u, s, m = re.search(r"TIME (\S+) (\S+) (\S+) (\S+)", r.stderr).groups()
            got[k].append((float(e), float(u) + float(s), int(m) / 1024))
    for k, v in got.items():
        print(f"RENDER {name} {k} wall {sorted(x[0] for x in v)[2]:.2f} s, cpu {sorted(x[1] for x in v)[2]:.2f} s, peak {max(x[2] for x in v):.0f} MB")

for name in FILMS:
    got = {}
    for k in BINS:
        n = subprocess.run(["ffprobe", "-v", "error", "-count_frames", "-select_streams", "v", "-show_entries", "stream=nb_read_frames,width,height", "-of", "csv=p=0", f"/tmp/{name}-{k}.mp4"], capture_output=True, text=True).stdout.strip()
        for t in (0, 2, 3.9):
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(t), "-i", f"/tmp/{name}-{k}.mp4", "-frames:v", "1", f"seen/{name}-{k}-{t}.png"], check=True)
        got[k] = n
    for t in (0, 2, 3.9):
        a, b = (Image.open(f"seen/{name}-{k}-{t}.png").convert("RGB") for k in BINS)
        bare = [sum(1 for p in im.getdata() if max(abs(v - 238) for v in p) < 6) for im in (a, b)]
        d = sum(1 for p in ImageChops.difference(a, b).getdata() if max(p) > 24)
        print(f"FRAME {name} t={t} frames {got} background pixels old {bare[0]} new {bare[1]}, differing {d}")

for f in sorted(glob.glob("templates/*/film.html")):
    name = f.split("/")[1]
    out = {}
    for k, b in BINS.items():
        out[k] = os.path.abspath(f"seen/{name}-{k}.png")
        r = subprocess.run([b, "sheet", f, "-o", out[k]], capture_output=True, text=True)
        if r.returncode:
            print(f"SHEET {name} {k} failed: {(r.stdout + r.stderr)[-300:]}")
    if all(os.path.exists(p) for p in out.values()):
        a, b = (Image.open(out[k]).convert("RGB") for k in BINS)
        if a.size != b.size:
            print(f"SHEET {name} size differs {a.size} {b.size}")
            continue
        d = ImageChops.difference(a, b)
        box = d.getbbox()
        n = sum(1 for p in d.getdata() if p != (0, 0, 0)) if box else 0
        print(f"SHEET {name} differing pixels {n} box {box} most {max(x[1] for x in d.getextrema())}")
        if name != "app-launch" and not box:
            os.remove(out["old"]); os.remove(out["new"])

def rx(a, p):
    c, s = math.cos(math.radians(a)), math.sin(math.radians(a)); x, y, z = p
    return (x, c * y - s * z, s * y + c * z)
def ry(a, p):
    c, s = math.cos(math.radians(a)), math.sin(math.radians(a)); x, y, z = p
    return (c * x + s * z, y, -s * x + c * z)
def tr(x, y, p):
    return (p[0] + x, p[1] + y, p[2])

CASES = {
    "distance": ("rotateX(40deg) rotateY(-30deg)", [("rx", 40), ("ry", -30)]),
    "translate": ("translate(100px, -60px) rotateX(35deg) rotateY(-25deg)", [("t", 100, -60), ("rx", 35), ("ry", -25)]),
    "order-yx": ("rotateY(-35deg) rotateX(40deg)", [("ry", -35), ("rx", 40)]),
    "translate-after": ("rotateY(-40deg) translate(100px, 0px)", [("ry", -40), ("t", 100, 0)]),
}
O, EYE, HALF, D = (600.0, 300.0), (480.0, 270.0), (150.0, 100.0), 700.0
for name, (css, ops) in CASES.items():
    body = f'<div style="position: absolute; left: 0px; top: 0px; width: 960px; height: 540px; perspective: {D:.0f}px"><div style="position: absolute; left: {O[0] - HALF[0]}px; top: {O[1] - HALF[1]}px; width: {HALF[0] * 2}px; height: {HALF[1] * 2}px; background: #228855; transform: {css}"></div></div>'
    open(f"seen/parent-{name}.html", "w").write(film(960, 540, "", body, 1))
    png = os.path.abspath(f"seen/parent-{name}.png")
    r = subprocess.run([BINS["new"], "still", f"seen/parent-{name}.html", "--at", "0.5", "--big", "-o", png], capture_output=True, text=True)
    assert r.returncode == 0, r.stdout + r.stderr
    im = Image.open(png).convert("RGB")
    green = [(x + 0.5, y + 0.5) for y in range(im.height) for x in range(im.width) if (lambda c: c[1] - c[0] > 50)(im.getpixel((x, y)))]
    want = []
    for sx, sy in [(-1, -1), (1, -1), (1, 1), (-1, 1)]:
        p = (sx * HALF[0], sy * HALF[1], 0)
        for op in reversed(ops):
            p = rx(op[1], p) if op[0] == "rx" else ry(op[1], p) if op[0] == "ry" else tr(op[1], op[2], p)
        q = (O[0] + p[0], O[1] + p[1]); w = 1 - p[2] / D
        want.append((EYE[0] + (q[0] - EYE[0]) / w, EYE[1] + (q[1] - EYE[1]) / w))
    worst = 0
    for (sx, sy), c in zip([(-1, -1), (1, -1), (1, 1), (-1, 1)], want):
        far = lambda p: (p[0] - c[0]) ** 2 + (p[1] - c[1]) ** 2
        worst = max(worst, math.sqrt(min(map(far, green))))
    xs, ys = [p[0] for p in green], [p[1] for p in green]
    box = (min(xs) - .5, min(ys) - .5, max(xs) + .5, max(ys) + .5)
    css_box = (min(c[0] for c in want), min(c[1] for c in want), max(c[0] for c in want), max(c[1] for c in want))
    print(f"PARENT {name}: CSS corner to nearest drawn pixel at most {worst:.1f} px; box off by {max(abs(a - b) for a, b in zip(box, css_box)):.1f} px; CSS {[tuple(round(v) for v in c) for c in want]}")
