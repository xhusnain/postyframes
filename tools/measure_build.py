import os, statistics, subprocess, threading, time

SETS = {
    "today, all programs": ([], {}),
    "cli only": (["--test", "cli"], {}),
    "unit tests only": (["--bin", "postyframes"], {}),
    "cli, 64 units": (["--test", "cli"], {"CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "64"}),
    "cli, 256 units": (["--test", "cli"], {"CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "256"}),
}

def used():
    total = 0
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            name = open(f"/proc/{pid}/comm").read().strip()
            if name in ("rustc", "cargo", "ld", "cc", "collect2", "ld.lld", "rust-lld", "lld"):
                total += int(open(f"/proc/{pid}/smaps_rollup").read().split("Pss:")[1].split()[0])
        except (OSError, IndexError, ValueError):
            pass
    return total / 1048576

def size():
    return int(subprocess.run(["du", "-sm", "target"], capture_output=True, text=True).stdout.split()[0])

def build(args, env):
    subprocess.run(["cargo", "clean", "--release", "--locked", "-p", "postyframes"], check=True, capture_output=True)
    bare, peak, done = size(), [0.0], threading.Event()
    def watch():
        while not done.is_set():
            peak[0] = max(peak[0], used())
            done.wait(0.5)
    w = threading.Thread(target=watch); w.start()
    start = time.time()
    code = subprocess.run(["cargo", "test", "--release", "--locked", "--no-run", *args], env={**os.environ, **env}, capture_output=True).returncode
    spent = time.time() - start
    done.set(); w.join()
    return code, round(spent), round(peak[0], 2), size() - bare, bare

rows = {k: [] for k in SETS}
for name, (args, env) in SETS.items():
    if env:
        subprocess.run(["cargo", "test", "--release", "--locked", "--no-run", *args], env={**os.environ, **env}, capture_output=True)
for lap in range(3):
    for name, (args, env) in SETS.items():
        r = build(args, env)
        rows[name].append(r)
        print("LAP", lap + 1, name, "code", r[0], "seconds", r[1], "peak GB", r[2], "own MB", r[3], "libraries MB", r[4], flush=True)
for name, r in rows.items():
    print("MEDIAN", name, "seconds", statistics.median(x[1] for x in r), "peak GB", statistics.median(x[2] for x in r), "own MB", statistics.median(x[3] for x in r), flush=True)
