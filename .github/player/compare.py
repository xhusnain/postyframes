import glob, json, os, re, subprocess, sys

work = sys.argv[1]
shots = os.path.join(work, "shots")


def raw(path):
    if os.path.getsize(path) == 640 * 360 * 4:
        data = open(path, "rb").read()
        return bytes(v for i, v in enumerate(data) if i % 4 != 3)
    return subprocess.run(["ffmpeg", "-loglevel", "error", "-i", path, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout


def mean(a, b):
    return round(sum(abs(x - y) for x, y in zip(a, b)) / len(a), 3)


near = {float(os.path.basename(p)[2:-4]): p for p in glob.glob(os.path.join(work, "near", "*.png"))}
numbers = {}
for path in sorted(glob.glob(os.path.join(shots, "*.png"))):
    found = re.match(r"(firefox|safari)-(clip|three)-([\d.]+)b?\.png$", os.path.basename(path))
    if not found:
        continue
    if os.path.getsize(path) == 0:
        numbers[found[0]] = "empty picture"
        continue
    a, b = raw(path), raw(os.path.join(shots, f"ref-{found[2]}-{found[3]}.png"))
    if len(a) != len(b):
        numbers[found[0]] = "size differs"
        continue
    row = {"mean": mean(a, b), "max": max(abs(x - y) for x, y in zip(a, b))}
    if found[2] == "clip":
        row["neighbours"] = [mean(a, raw(p)) for t, p in sorted(near.items()) if abs(t - float(found[3])) < 0.05]
    numbers[found[0]] = row
for path in sorted(glob.glob(os.path.join(shots, "*.json"))):
    told = json.load(open(path))
    told.pop("series", None) if "three" in path else None
    numbers[os.path.basename(path)] = told
text = json.dumps(numbers, indent=1)
open(os.path.join(work, "numbers.json"), "w").write(text)
print(text)
