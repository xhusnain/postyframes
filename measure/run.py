import math, os, re, shutil, subprocess, glob
from PIL import Image, ImageChops
os.makedirs("seen", exist_ok=True)
BINS = {"old": "/tmp/old-pf", "new": "/tmp/new-pf"}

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
