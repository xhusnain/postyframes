import argparse, json, os, platform, shlex, statistics, subprocess, sys, tempfile, time
from pathlib import Path

HELP = '''Races video tools on your own films: time, computing and memory of each render, the tools taking turns.

  python3 tools/race.py race.json

race.json:
  {"rounds": 2,
   "films": ["one", "two"],
   "tools": {
     "postyframes": {"folder": "pf/{film}", "command": "postyframes render film.html -o {out}", "clean": [".postyframes"]},
     "remotion": {"folder": "remotion", "command": "npx remotion render {film} {out} --log=error"},
     "hyperframes": {"folder": "hf/{film}", "command": "npx hyperframes render -o {out}"}}}

{film} is the name of the film, {out} the video to write. Folders are seen from where race.json lies.
"clean" names folders of kept work inside the tool's folder. They are put aside for the render and put back after it, so nothing is answered from an earlier one.'''


def table():
    rows = subprocess.run(["ps", "-axo", "pid=,ppid=,pgid=,rss="], capture_output=True, text=True).stdout.splitlines()
    return [tuple(map(int, r.split())) for r in rows if len(r.split()) == 4]


def family(root, rows):
    kids = {}
    for pid, parent, _, _ in rows:
        kids.setdefault(parent, []).append(pid)
    todo, seen = [root] + [pid for pid, _, group, _ in rows if group == root], set()
    while todo:
        pid = todo.pop()
        if pid not in seen:
            seen.add(pid)
            todo += kids.get(pid, [])
    return sum(rss for pid, _, _, rss in rows if pid in seen) / 1024


def spent():
    import resource
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    return used.ru_utime + used.ru_stime


def run(command, folder, log):
    peak, looking, before, began = 0.0, 0.0, spent(), time.monotonic()
    with open(log, "w") as errors:
        child = subprocess.Popen(command, shell=True, cwd=folder, stdout=subprocess.DEVNULL, stderr=errors, start_new_session=True)
        while child.poll() is None:
            mark = spent()
            rows = table()
            looking += spent() - mark
            peak = max(peak, family(child.pid, rows))
            time.sleep(0.1)
    return {"time": time.monotonic() - began, "computing": spent() - before - looking, "memory": peak, "code": child.returncode}


def aside(folder, names, store):
    moved = []
    for i, name in enumerate(names):
        here = (folder / name).resolve()
        if here == folder.resolve() or folder.resolve() not in here.parents:
            raise SystemExit(f'"clean": "{name}" leaves the folder of the tool. Name something inside it')
        if here.exists():
            there = Path(store) / str(i)
            here.rename(there)
            moved.append((there, here))
    return moved


def back(moved):
    for there, here in moved:
        if here.exists():
            here.rename(there.with_name(there.name + "-new"))
        there.rename(here)


def order(tools, film, turn):
    k = (film + turn) % len(tools)
    return tools[k:] + tools[:k]


def summary(rows, tools, films):
    out = ["| Film | " + " | ".join(tools) + " |", "|---|" + "---|" * len(tools)]
    for film in films:
        cells = []
        for tool in tools:
            own = [r for r in rows if r["tool"] == tool and r["film"] == film]
            good = [r["time"] for r in own if r["code"] == 0]
            cells.append("failed" if len(good) < len(own) or not own else " / ".join(f"{t:.1f} s" for t in good))
        out.append(f"| {film} | " + " | ".join(cells) + " |")
    for name, key, sign in [("All, time", "time", "s"), ("All, computing", "computing", "s"), ("Highest memory", "memory", "MB")]:
        cells = []
        for tool in tools:
            own = [r for r in rows if r["tool"] == tool]
            if not own or any(r["code"] for r in own):
                cells.append("failed")
            elif key == "memory":
                cells.append(f"{max(r[key] for r in own):.0f} {sign}")
            else:
                cells.append(f"{sum(statistics.median(r[key] for r in own if r['film'] == f) for f in films):.1f} {sign}")
        out.append(f"| {name} | " + " | ".join(cells) + " |")
    return "\n".join(out)


def main(args):
    asked = argparse.ArgumentParser(description=HELP, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("race")
    asked.add_argument("--load", type=float, default=(os.cpu_count() or 4) / 2, help="warn when the computer is busier than this before a render")
    asked.add_argument("--json", help="write every single render here")
    asked = asked.parse_args(args)
    if os.name == "nt":
        raise SystemExit("race.py counts processes with ps, which Windows does not have. Use macOS or Linux")
    plan = json.loads(Path(asked.race).read_text())
    home, films, tools = Path(asked.race).resolve().parent, plan["films"], list(plan["tools"])
    rows, busy = [], 0
    with tempfile.TemporaryDirectory() as made:
        for turn in range(plan.get("rounds", 2)):
            for n, film in enumerate(films):
                for tool in order(tools, n, turn):
                    how = plan["tools"][tool]
                    folder = home / how.get("folder", ".").replace("{film}", film)
                    video, log = Path(made) / f"{len(rows)}.mp4", Path(made) / "errors.txt"
                    command = how["command"].replace("{film}", shlex.quote(film)).replace("{out}", shlex.quote(str(video)))
                    load = os.getloadavg()[0]
                    with tempfile.TemporaryDirectory(dir=home) as store:
                        moved = aside(folder, how.get("clean", []), store)
                        try:
                            got = run(command, folder, log)
                        finally:
                            back(moved)
                    if got["code"] == 0 and not (video.exists() and video.stat().st_size):
                        got["code"] = 1
                    rows.append({"tool": tool, "film": film, "round": turn + 1, "load": load, **got})
                    warn = f"  BUSY: load {load:.1f} before it began" if load > asked.load else ""
                    busy += bool(warn)
                    print(f"{turn + 1} {film} {tool}: {got['time']:.1f} s, computing {got['computing']:.1f} s, {got['memory']:.0f} MB, load {load:.1f}{warn}", flush=True)
                    if got["code"]:
                        print("  FAILED: " + log.read_text(errors="replace")[-400:].strip(), flush=True)
                    video.unlink(missing_ok=True)
    print(f"\n{platform.platform()}, {os.cpu_count()} cores, {time.strftime('%Y-%m-%d')}\n\n" + summary(rows, tools, films))
    print("\nComputing and memory count the command and what it started; computing misses programs that go on after the command has ended. Memory is looked at ten times a second and counts memory that processes share once for each of them, so programs of many processes look a little larger than they are.")
    if busy:
        print(f"{busy} of {len(rows)} renders began on a busy computer. Say so when you show these numbers, or race again.")
    if asked.json:
        Path(asked.json).write_text(json.dumps(rows, indent=1))
    return any(r["code"] for r in rows)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
