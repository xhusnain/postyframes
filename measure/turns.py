import os, subprocess, sys, time, glob, hashlib
os.makedirs("seen", exist_ok=True)
names = sorted(glob.glob("measure/b/*.md"))
part, of = int(sys.argv[1]), int(sys.argv[2])
with open(f"seen/turns{part}.txt", "w") as w:
    for f in names[part::of]:
        n = os.path.basename(f)[:-3]
        secs, marks = {"old": [], "new": []}, {"old": set(), "new": set()}
        for who in ["old", "new", "new", "old"]:
            h = f"/tmp/d/{n}.html"
            os.makedirs("/tmp/d", exist_ok=True)
            if os.path.exists(h):
                os.remove(h)
            z = time.time()
            p = subprocess.run([f"./{who}", "start", f, "-o", h], capture_output=True)
            secs[who].append(round(time.time() - z, 1))
            marks[who].add(hashlib.sha256((open(h, "rb").read() if os.path.exists(h) else b"none") + p.stdout).hexdigest()[:12])
        o, e = sum(secs["old"]) / 2, sum(secs["new"]) / 2
        print(f"{n:18} old {secs['old']} new {secs['new']} {o / e:.2f} times  draft and words {'same' if marks['old'] == marks['new'] and len(marks['old']) == 1 else 'OTHER'}", file=w, flush=True)
