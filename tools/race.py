import argparse, json, os, platform, re, shlex, signal, statistics, subprocess, sys, tempfile, time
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
"clean" names folders of kept work inside the tool's folder. They are put aside for the render and put back after it, so nothing is answered from an earlier one.
"expect": {"one": [1080, 1920, 10]} fails a render whose video is not that wide, high and long in seconds.

A render is marked NOT QUIET when other programs used more than --others cores while it ran, when the computer is on battery or in low power mode, or when it is slowed by heat. With --again N the film is raced again with all tools, up to N times.'''


def seconds(clock):
    days, _, clock = clock.rpartition("-")
    total = 0.0
    for part in clock.split(":"):
        total = total * 60 + float(part)
    return total + int(days or 0) * 86400


def table():
    rows = subprocess.run(["ps", "-axo", "pid=,ppid=,pgid=,rss=,pcpu=,time=,comm="], capture_output=True, text=True).stdout.splitlines()
    return [(*map(int, p[:4]), float(p[4]), seconds(p[5]), os.path.basename(p[6])) for p in (r.split(None, 6) for r in rows) if len(p) == 7]


def family(root, rows):
    kids = {}
    for pid, parent, *_ in rows:
        kids.setdefault(parent, []).append(pid)
    todo, seen = [root] + [pid for pid, _, group, *_ in rows if group == root], set()
    while todo:
        pid = todo.pop()
        if pid not in seen:
            seen.add(pid)
            todo += kids.get(pid, [])
    return seen


def busy():
    if sys.platform.startswith("linux"):
        ticks = [int(n) for n in Path("/proc/stat").read_text().split("\n")[0].split()[1:9]]
        used = sum(ticks) - ticks[3] - ticks[4]
    elif sys.platform == "darwin":
        import ctypes
        system = ctypes.CDLL(None)
        system.mach_host_self.restype = ctypes.c_uint
        ticks, size = (ctypes.c_uint * 4)(), ctypes.c_uint(4)
        if system.host_statistics(system.mach_host_self(), 3, ticks, ctypes.byref(size)):
            return None
        used = ticks[0] + ticks[1] + ticks[3]
    else:
        return None
    return used / os.sysconf("SC_CLK_TCK")


def trouble():
    if sys.platform != "darwin":
        return []
    said = lambda *a: subprocess.run(["pmset", *a], capture_output=True, text=True).stdout
    out = []
    if "Battery Power" in said("-g", "batt"):
        out.append("on battery")
    if re.search(r"lowpowermode\s+1", said("-g")):
        out.append("low power mode")
    if any(int(n) < 100 for n in re.findall(r"CPU_Speed_Limit\s*=\s*(\d+)", said("-g", "therm"))):
        out.append("slowed by heat")
    return out


def own():
    import resource
    used = resource.getrusage(resource.RUSAGE_SELF)
    return used.ru_utime + used.ru_stime


def spent():
    import resource
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    return used.ru_utime + used.ru_stime


def run(command, folder, log, limit):
    peak, looking, others, sampled = 0.0, 0.0, {}, {}
    before, machine, mine, began = spent(), busy(), own(), time.monotonic()
    with open(log, "w") as errors:
        child = subprocess.Popen(command, shell=True, cwd=folder, stdout=subprocess.DEVNULL, stderr=errors, start_new_session=True)
        while child.poll() is None:
            mark = spent()
            rows = table()
            looking += spent() - mark
            seen = family(child.pid, rows)
            peak = max(peak, sum(r[3] for r in rows if r[0] in seen) / 1024)
            for pid, _, _, _, share, cpu, name in rows:
                if pid in seen:
                    sampled[pid] = cpu
                elif pid != os.getpid() and share > 30:
                    others[name] = max(share, others.get(name, 0))
            if time.monotonic() - began > limit:
                os.killpg(child.pid, signal.SIGKILL)
                child.wait()
                errors.write(f"stopped after {limit:.0f} s")
                break
            time.sleep(0.1)
    took, used = time.monotonic() - began, spent() - before
    beside = max(0.0, busy() - machine - max(used, looking + sum(sampled.values())) - (own() - mine)) / took if machine is not None else None
    named = [f"{n} {c:.0f}%" for n, c in sorted(others.items(), key=lambda x: -x[1])[:3]]
    return {"time": took, "computing": used - looking, "memory": peak, "code": child.returncode, "others": beside, "named": named}


def wrong_size(video, want):
    asked = ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height:format=duration", "-of", "json", str(video)]
    got = json.loads(subprocess.run(asked, capture_output=True, text=True).stdout or "{}")
    stream = (got.get("streams") or [{}])[0]
    have = [stream.get("width"), stream.get("height"), float(got.get("format", {}).get("duration", 0))]
    if have[:2] == want[:2] and abs(have[2] - want[2]) < 0.1:
        return ""
    return f"the video is {have[0]}x{have[1]}, {have[2]:.1f} s, not {want[0]}x{want[1]}, {want[2]} s"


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
    out = []
    for name, key, sign, places in [("Film", "time", "s", 1), ("Film, computing", "computing", "s", 1), ("Film, memory", "memory", "MB", 0)]:
        out += ["", f"| {name} | " + " | ".join(tools) + " |", "|---|" + "---|" * len(tools)]
        for film in films:
            cells = []
            for tool in tools:
                mine = [r for r in rows if r["tool"] == tool and r["film"] == film]
                good = [r[key] for r in mine if r["code"] == 0]
                cells.append("failed" if len(good) < len(mine) or not mine else " / ".join(f"{t:.{places}f} {sign}" for t in good))
            out.append(f"| {film} | " + " | ".join(cells) + " |")
    out += ["", "| All films | " + " | ".join(tools) + " |", "|---|" + "---|" * len(tools)]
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
    return "\n".join(out).strip()


def main(args):
    asked = argparse.ArgumentParser(description=HELP, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("race")
    asked.add_argument("--load", type=float, default=(os.cpu_count() or 4) / 2, help="warn when the computer is busier than this before a render")
    asked.add_argument("--json", help="write every single render here")
    asked.add_argument("--others", type=float, default=1.0, help="cores other programs may use during a render")
    asked.add_argument("--again", type=int, default=0, help="race a film again, up to so many times, when a render of it was not quiet")
    asked.add_argument("--warm", action="store_true", help="one round first that is not counted")
    asked.add_argument("--keep", help="keep the videos in this folder, which must not exist yet")
    asked.add_argument("--limit", type=float, default=900, help="seconds after which a render is stopped")
    asked = asked.parse_args(args)
    if os.name == "nt":
        raise SystemExit("race.py counts processes with ps, which Windows does not have. Use macOS or Linux")
    plan = json.loads(Path(asked.race).read_text())
    home, films, tools = Path(asked.race).resolve().parent, plan["films"], list(plan["tools"])
    every, rows, loaded = [], [], 0
    if asked.keep:
        keep = Path(asked.keep).resolve()
        keep.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as temporary:
        made = keep if asked.keep else Path(temporary)
        for turn in range(0 if asked.warm else 1, plan.get("rounds", 2) + 1):
            for n, film in enumerate(films):
                for attempt in range(asked.again + 1):
                    trio = []
                    for tool in order(tools, n, turn - 1 + attempt):
                        how = plan["tools"][tool]
                        folder = home / how.get("folder", ".").replace("{film}", film)
                        video, log = made / f"round{turn}-{film}-{tool}-{attempt}.mp4", Path(temporary) / "errors.txt"
                        command = how["command"].replace("{film}", shlex.quote(film)).replace("{out}", shlex.quote(str(video)))
                        load, before = os.getloadavg()[0], trouble()
                        with tempfile.TemporaryDirectory(dir=home) as store:
                            moved = aside(folder, how.get("clean", []), store)
                            try:
                                got = run(command, folder, log, asked.limit)
                            finally:
                                back(moved)
                        why = ""
                        if got["code"] == 0 and not (video.exists() and video.stat().st_size):
                            got["code"], why = 1, "no video was written"
                        if got["code"] == 0 and film in plan.get("expect", {}):
                            why = wrong_size(video, plan["expect"][film])
                            got["code"] = 1 if why else 0
                        noisy = sorted(set(before + trouble()))
                        if got["others"] is not None and got["others"] > asked.others:
                            noisy.append(f"others used {got['others']:.1f} cores: {', '.join(got['named']) or 'no single program'}")
                        trio.append({"tool": tool, "film": film, "round": turn, "attempt": attempt, "load": load, "noisy": noisy, **got})
                        warn = f"  BUSY: load {load:.1f} before it began" if load > asked.load else ""
                        loaded += bool(warn) and turn > 0
                        warn += "  NOT QUIET: " + "; ".join(noisy) if noisy else ""
                        beside = "" if got["others"] is None else f", others {got['others']:.1f} cores"
                        print(f"{turn} {film} {tool}: {got['time']:.1f} s, computing {got['computing']:.1f} s, {got['memory']:.0f} MB, load {load:.1f}{beside}{warn}", flush=True)
                        if got["code"]:
                            print("  FAILED: " + (why or log.read_text(errors="replace")[-400:].strip()), flush=True)
                    last = attempt == asked.again or not any(r["noisy"] for r in trio)
                    every += [{**r, "counted": last and turn > 0} for r in trio]
                    if last:
                        break
                    print(f"  {film} is raced again", flush=True)
    rows = [r for r in every if r["counted"]]
    noisy, dropped = sum(bool(r["noisy"]) for r in rows), sum(not r["counted"] and r["round"] > 0 for r in every)
    print(f"\n{platform.platform()}, {os.cpu_count()} cores, {time.strftime('%Y-%m-%d')}\n\n" + summary(rows, tools, films))
    print("\nComputing and memory count the command and what it started; computing misses programs that go on after the command has ended. Memory is looked at ten times a second and counts memory that processes share once for each of them, so programs of many processes look a little larger than they are.")
    if loaded:
        print(f"{loaded} of {len(every)} renders began on a busy computer. Say so when you show these numbers, or race again.")
    if noisy:
        print(f"{noisy} of {len(rows)} counted renders were NOT QUIET. Say so when you show these numbers, or race again.")
    if dropped:
        print(f"{dropped} renders were not counted and raced again, because something else disturbed them.")
    if asked.json:
        Path(asked.json).write_text(json.dumps(every, indent=1))
    return any(r["code"] for r in every)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
