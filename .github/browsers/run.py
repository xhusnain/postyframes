import http.server, json, os, struct, subprocess, sys, threading, time, urllib.request, zlib
browser, pages, out = sys.argv[1], os.path.abspath(sys.argv[2]), os.path.abspath(sys.argv[3])
must = browser in sys.argv[4:]
os.makedirs(out, exist_ok=True)
times = json.load(open(os.path.join(pages, "times.json")))

told, pictures, wrong = {}, {}, []

class Here(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript", ".m4a": "audio/mp4"}
    def __init__(self, *a):
        super().__init__(*a, directory=pages)
    def log_message(self, *a):
        pass
    def do_GET(self):
        if "/measure.html" not in self.path:
            return super().do_GET()
        page = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "measure.html"), "rb").read()
        self.send_response(200)
        self.send_header("content-type", "text/html")
        self.send_header("content-length", str(len(page)))
        self.end_headers()
        self.wfile.write(page)
    def do_POST(self):
        body, key = self.rfile.read(int(self.headers["content-length"])), self.path[1:]
        if key.startswith("picture/"):
            pictures[key[8:]] = body
        else:
            told[key] = json.loads(body)
        self.send_response(204)
        self.end_headers()

server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Here)
threading.Thread(target=server.serve_forever, daemon=True).start()
home = f"http://127.0.0.1:{server.server_port}/"
command = {"safari": ["safaridriver", "-p", "4571"], "firefox": ["geckodriver", "--port", "4571"], "chrome": ["chromedriver", "--port=4571"]}[browser]
if browser == "firefox" and os.environ.get("GECKOWEBDRIVER"):
    command[0] = os.path.join(os.environ["GECKOWEBDRIVER"], "geckodriver")
if browser == "chrome" and os.environ.get("CHROMEWEBDRIVER"):
    command[0] = os.path.join(os.environ["CHROMEWEBDRIVER"], "chromedriver")
driver = subprocess.Popen(command, stdout=subprocess.DEVNULL)

def ask(method, path, body=None):
    req = urllib.request.Request("http://127.0.0.1:4571" + path, None if body is None else json.dumps(body).encode(), {"content-type": "application/json"}, method=method)
    try:
        with urllib.request.urlopen(req, timeout=600) as r:
            return json.load(r)["value"]
    except urllib.error.HTTPError as e:
        raise RuntimeError(e.read().decode()[:600])

for _ in range(100):
    try:
        ask("GET", "/status")
        break
    except Exception:
        time.sleep(0.2)

caps = {"browserName": browser}
if browser == "firefox":
    caps["moz:firefoxOptions"] = {"args": ["-headless"] if sys.platform == "linux" else [], "prefs": {"media.autoplay.default": 0}}
got = ask("POST", "/session", {"capabilities": {"alwaysMatch": caps}})
session, version = got["sessionId"], got["capabilities"].get("browserVersion")
s = "/session/" + session
ask("POST", s + "/timeouts", {"script": 600000})

def measure(film, way, at):
    told.clear()
    pictures.clear()
    ask("POST", s + "/url", {"url": home + film + "/measure.html?way=" + way + "&at=" + ",".join(map(str, at))})
    end = time.time() + 180
    while "told" not in told and time.time() < end:
        time.sleep(0.1)
    return told.get("told") or {"failed": "no answer within 180 s"}

def png(path, w, h, rgba):
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    rows = b"".join(b"\0" + rgba[y * w * 4:(y + 1) * w * 4] for y in range(h))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b""))

def far(a, b):
    d = [abs(x - y) for x, y in zip(a, b)]
    return {"mean": round(sum(d) / len(d), 4), "largest": max(d), "over8": sum(v > 8 for v in d), "values": len(d)}

def beside_words(px, w):
    return b"".join(px[y * w * 4 + (w * 4 // 3 if 240 <= y < 320 else 0):(y + 1) * w * 4] for y in range(len(px) // w // 4))

report = {"browser": browser, "version": version, "system": sys.platform, "films": {}}
try:
    for name, at in times.items():
        for way in ("chip", "processor"):
            got = measure(name, way, at)
            report["about"] = got.get("about")
            by = "chip" if got.get("chip") else "processor"
            report["films"][f"{name} {way}"] = got
            print(json.dumps({"browser": browser, "version": version, "film": name, "way": way, "by": by, **{k: v for k, v in got.items() if k != "frames"}}), flush=True)
            if "failed" in got:
                wrong.append(f"{name} {way}: {got['failed']}")
                continue
            if way == "chip" and must and not got["chip"]:
                wrong.append(f"{name}: the chip did not draw, {got['why']}")
            if len(got["frames"]) != len(at):
                wrong.append(f"{name} {way}: {len(got['frames'])} of {len(at)} pictures")
            for f in got["frames"]:
                px = pictures[str(f["t"])]
                read = lambda kind: open(os.path.join(pages, f"{name}-{f['t']}-{kind}.rgba"), "rb").read()
                png(os.path.join(out, f"{browser}-{name}-{f['t']}-{way}.png"), f["w"], f["h"], px)
                want = read("program")
                if len(px) != len(want):
                    wrong.append(f"{name} {way} at {f['t']}: {f['w']} x {f['h']} is the wrong size")
                    continue
                f.update(far(px, want))
                if name == "clip":
                    f["given"] = far(beside_words(px, f["w"]), beside_words(read("given"), f["w"]))
                    good = f["given"]["largest"] <= (2 if got["planes"] else 8) and f["given"]["mean"] < 0.7 and f["mean"] < 1.2
                elif by == "chip":
                    good = f["mean"] < 0.15 and f["over8"] < f["values"] / 500
                else:
                    good = f["largest"] <= 2
                print(name, way, "by", by, "right" if good else "WRONG", json.dumps(f), flush=True)
                if not good:
                    wrong.append(f"{name} {way} at {f['t']}: {json.dumps(f)}")
finally:
    json.dump(report, open(os.path.join(out, browser + ".json"), "w"), indent=1)
    try:
        ask("DELETE", s)
    finally:
        driver.terminate()
print("\n".join(wrong) or browser + ": every picture is right", flush=True)
sys.exit(bool(wrong))
