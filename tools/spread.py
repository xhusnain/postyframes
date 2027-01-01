"""Run the tests whose names hold the wanted words on several GitHub machines at once (needs gh, and a remote you may push to).

python3 tools/spread.py 5 city a_draft_ start_ words_
python3 tools/spread.py 5 city --seen
"""
import json
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from near import ROOT, known

MAC = re.compile(r'#\[cfg\((?:all\()?target_os = "macos"[^\n]*\n(?:\s*#\[[^\n]*\n)*\s*(?:pub )?(?:mod|fn) (\w+)')


def elsewhere(root):
    files = [*(root / "src").rglob("*.rs"), *(root / "tests").glob("*.rs")]
    return {name for file in files for name in MAC.findall(file.read_text())}


def chosen(words, tests, mac):
    hits, left = set(), set()
    for _, path in tests:
        if any(word in path for word in words):
            (left if set(path.split("::")) & mac else hits).add(path.split("::")[-1])
    return sorted(hits), sorted(left - hits)


def parts(names, many):
    return [part for part in (names[k::many] for k in range(many)) if part]


def ask(*words):
    done = subprocess.run(words, cwd=ROOT, capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(f"{' '.join(words[:3])}: {done.stderr.strip()}")
    return done.stdout.strip()


def send(job):
    branch, names = job
    ask("git", "push", "-q", "origin", f"HEAD:refs/heads/{branch}")
    return ask("gh", "workflow", "run", "near.yml", "--ref", branch, "-f", "browser=no", "-f", f"tests={' '.join(names)}")


def seen(branch):
    runs = json.loads(ask("gh", "run", "list", "--branch", branch, "--workflow", "near.yml", "--limit", "1", "--json", "databaseId,headSha,status,conclusion"))
    if not runs:
        return f"{branch}: no run"
    run = runs[0]
    text = f"{branch} {run['headSha'][:7]} {run['databaseId']}: {run['conclusion'] or run['status']}"
    if run["conclusion"] == "failure":
        log = ask("gh", "run", "view", str(run["databaseId"]), "--log-failed")
        red = sorted(set(re.findall(r"test (\S+) \.\.\. FAILED", log)))
        text += "".join(f"\n  {name}" for name in red or ["no test failed: read the log"])
    return text


def main(many, name, words):
    branches = [f"work/{name}-{k}" for k in range(many)]
    if words != ["--seen"]:
        names, left = chosen(words, known(ROOT), elsewhere(ROOT))
        if left:
            print(f"Only on a Mac, not run: {' '.join(left)}")
        jobs = list(zip(branches, parts(names, many)))
        if not jobs:
            raise SystemExit("No test has one of these words in its name")
        with ThreadPoolExecutor(8) as pool:
            list(pool.map(send, jobs))
        print(f"{len(names)} tests in {len(jobs)} parts. See them with: python3 tools/spread.py {many} {name} --seen")
        return
    with ThreadPoolExecutor(8) as pool:
        print("\n".join(pool.map(seen, branches)))


if __name__ == "__main__":
    if len(sys.argv) < 4 or not sys.argv[1].isdigit():
        raise SystemExit(__doc__)
    main(int(sys.argv[1]), sys.argv[2], sys.argv[3:])
