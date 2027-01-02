import concurrent.futures as pool, json, os, random, re, subprocess, sys, time
THINGS = [m.group(1) for m in re.finditer(r"^= ([a-z0-9-]+)", open("assets/solids.txt").read(), re.M)]
COMMON = "kettle cup mug teapot watering-can plant pot flower sunflower candle lamp desk-lamp car van bicycle boat sailboat ball robot chair armchair table desk door clock bottle drinking-glass toaster burger pizza cake dog cat snowman train rocket umbrella guitar phone laptop book gift tree balloon drone suitcase shoe coin jar house shop lighthouse windmill tent campfire box cardboard-box bed sofa bench burger loaf hammer broom sponge".split()
ALONE = [
    "whistles", "pours", "pours tea into the {b}", "rocks", "sways", "wobbles", "trembles", "rattles", "shakes", "falls", "falls over", "falls into the {b}", "falls off the {b}", "drops onto the {b}", "lands", "lands on the {b}", "jumps", "jumps over the {b}", "hops onto the {b}", "bounces", "rolls", "rolls into the {b}", "rolls off the {b}", "slides", "slides in from the left", "tips over", "topples", "breaks", "cracks", "shatters", "grows", "grows taller", "shrinks", "waters the {b}", "cleans the {b}", "sweeps the crumbs", "bends", "bends down to the {b}", "lights up", "goes out", "glows", "flickers", "melts", "fills up", "empties", "spills onto the {b}", "steams", "burns", "smokes", "bubbles", "spins", "turns", "turns to the {b}", "tilts", "swings", "opens", "closes", "rises", "sinks", "flies", "flies to the {b}", "flies away", "takes off", "floats", "drifts", "drives past", "drives up to the {b}", "stops", "stops beside the {b}", "starts", "speeds up", "slows down", "circles the {b}", "climbs the {b}", "walks to the {b}", "runs past the {b}", "sits on the {b}", "rides past", "waves", "nods", "lifts its head", "looks at the {b}", "disappears", "appears", "pops up", "unfolds", "stacks up on the {b}", "knocks over the {b}", "pushes the {b}", "hits the {b}", "bumps into the {b}", "catches the {b}", "blooms", "wags its tail", "barks", "sleeps", "wakes up", "dances", "rings", "ticks", "beeps", "launches", "explodes into confetti", "changes colour", "moves to the right", "moves closer", "comes closer", "leaves", "returns",
]
PEOPLE = ["A woman", "A man", "A girl", "A boy", "A child", "A cook", "A baker", "A gardener", "A waiter", "A nurse", "Two friends", "An old man"]
DOES = [
    "lifts the {a} and pours", "lifts the {a}", "picks up the {a}", "puts the {a} on the {b}", "puts down the {a}", "pushes the {a}", "pulls the {a}", "throws the {a}", "catches the {a}", "drops the {a}", "kicks the {a}", "carries the {a} to the {b}", "opens the {a}", "closes the {a}", "walks to the {a}", "walks past the {a}", "runs to the {a}", "sits down on the {a}", "sits beside the {a}", "climbs onto the {a}", "stands behind the {a}", "waves", "waves at the {a}", "holds the {a}", "rides the {a}", "rides past", "waters the {a}", "cleans the {a}", "lights the {a}", "reads beside the {a}", "points at the {a}", "claps", "dances", "jumps", "bends down to the {a}", "nods", "leaves", "comes in from the left",
]
SHAPES = ["Square (1080x1080)", "Portrait (1080x1920)", "Landscape (1920x1080)"]
def brief(i):
    r = random.Random(13000 + i)
    a, b, c = r.sample(COMMON if r.random() < 0.75 else THINGS, 3)
    said = [r.choice([f"A {a} stands next to a {b}.", f"A {a} stands on a table beside a {b}.", f"A {a} and a {b} are in a garden.", f"A {b} stands behind a {a} on a street.", f"On a kitchen counter there is a {a}, a {b} and a {c}."])]
    who = r.choice([a, a, b])
    if r.random() < 0.3:
        b = r.choice(["menu-board", "sign", "lamp", "street-lamp", "clock", "shelf", "table", "house", "tree", "traffic-light"])
        said[0] = f"A {a} stands next to a {b}."
        who = a
    other = b if who == a else a
    person = r.choice(PEOPLE)
    for k in range(r.choice([2, 3, 3])):
        act = r.choice(ALONE).format(a=who, b=other)
        does = r.choice(DOES).format(a=who, b=other)
        lead = "" if k == 0 else r.choice(["Then ", "After that ", "Next, ", "A moment later ", f"When the {who} stops, ", f"When the {other} lands, "])
        low = lambda s: s[0].lower() + s[1:] if lead else s
        pick = r.random()
        if pick < 0.6:
            said.append(lead + low(f"The {who} {act}."))
        elif pick < 0.72 and k:
            said.append(lead + low(f"It {act}."))
        elif pick < 0.82:
            said.append(lead + low(f"The {who} {act} and {r.choice(ALONE).format(a=who, b=other)}."))
        else:
            said.append(lead + low(f"{person} {does}."))
    seen = " ".join(said[:4])
    dim = r.choice(["3D ", "3D ", ""])
    return f"# One {dim}film\n\n## 1. Blue Star\n- **Shape:** {r.choice(SHAPES)}. **Length:** {r.choice([6, 8, 10, 14])} seconds.\n- **On-screen words, in order:** \"Hello\" / \"Blue Star\"\n- **Mood:** Playful\n- **Colours:** red (#e4572e), cream (#fff4e0), dark blue (#1d2a44)\n- **What is seen and moves:** {seen}\n"
def run(args):
    try:
        p = subprocess.run(args, capture_output=True, text=True, timeout=150, env={**os.environ, "PF_CORES": "2"})
    except subprocess.TimeoutExpired:
        return None, ""
    return p.returncode, p.stdout + "\n" + p.stderr
def panics(text):
    l = text.splitlines()
    return [x.split("panicked at ")[-1].rstrip(":") + " | " + (l[k + 1] if k + 1 < len(l) else "") for k, x in enumerate(l) if "panicked at" in x]
def draft(bin, f, h):
    if os.path.exists(h):
        os.remove(h)
    code, _ = run([bin, "start", f, "-o", h])
    return code, open(h, "rb").read() if os.path.exists(h) else None
def one(i):
    f, h = f"/tmp/h/b{i}.md", f"/tmp/h/b{i}.html"
    open(f, "w").write(brief(i))
    a, b = draft("./old", f, h), draft("./new", f, h)
    out = {"i": i, "codes": [a[0], b[0]], "same": a == b, "made": b[1] is not None}
    if a != b:
        import difflib
        out["brief"] = brief(i)
        out["diff"] = [l[:400] for l in difflib.unified_diff((a[1] or b"").decode().splitlines(), (b[1] or b"").decode().splitlines(), lineterm="", n=0)][:12]
    return out
os.makedirs("/tmp/h", exist_ok=True)
os.makedirs("seen", exist_ok=True)
shard, per = int(sys.argv[1]), int(sys.argv[2])
with pool.ThreadPoolExecutor(2) as p, open(f"seen/s{shard}.jsonl", "w") as w:
    for x in p.map(one, range(shard * per, (shard + 1) * per)):
        w.write(json.dumps(x) + "\n")
        w.flush()
