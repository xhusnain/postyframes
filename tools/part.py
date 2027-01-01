import json, os, subprocess, sys

mine, parts = map(int, sys.argv[1].split("/"))
build = ["cargo", "test", "--release", "--locked", "--no-run", "--message-format=json-render-diagnostics"]
made = subprocess.run(build, stdout=subprocess.PIPE, text=True, encoding="utf-8")
if made.returncode:
    sys.exit(made.returncode)
programs = []
for line in made.stdout.splitlines():
    note = json.loads(line) if line.startswith("{") else {}
    if note.get("reason") == "compiler-artifact" and note.get("executable") and note["profile"]["test"]:
        programs.append(note["executable"])
if not programs:
    sys.exit("no test program was built")
red, place, ran = [], 0, 0
env = dict(os.environ, CARGO_MANIFEST_DIR=os.getcwd())
for program in sorted(programs, key=os.path.basename):
    said = subprocess.run([program, "--list", "--format", "terse"], stdout=subprocess.PIPE, text=True, encoding="utf-8", check=True, env=env).stdout
    names = [n[: -len(": test")] for n in said.splitlines() if n.endswith(": test")]
    own = [n for k, n in enumerate(names) if (place + k) % parts == mine - 1]
    place += len(names)
    while own:
        some, size = [], 0
        while own and size + len(own[0]) < 24000:
            size += len(own[0]) + 3
            some.append(own.pop(0))
        ran += len(some)
        if subprocess.run([program, "--exact", *some], env=env).returncode:
            red.append(os.path.basename(program))
print(f"Part {mine} of {parts}: {ran} of {place} tests. {'Red: ' + ', '.join(red) if red else 'Green.'}", flush=True)
sys.exit(1 if red or not ran else 0)
