import base64, functools, http.server, json, os, struct, subprocess, sys, threading, time, urllib.request, zlib
browser, pages, out = sys.argv[1], os.path.abspath(sys.argv[2]), os.path.abspath(sys.argv[3])
os.makedirs(out, exist_ok=True)
times = json.load(open(os.path.join(pages, "times.json")))

class Quiet(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript", ".m4a": "audio/mp4"}
    def log_message(self, *a):
        pass

server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=pages))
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

def run(code, *args):
    return ask("POST", s + "/execute/async", {"script": "const done = arguments[arguments.length - 1]; (async (...args) => {" + code + "})(...arguments).then(done, (e) => done({failed: String(e && e.message || e) + ' ' + (e && e.stack || '')}));", "args": list(args)})

def png(path, w, h, rgba):
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    rows = b"".join(b"\0" + rgba[y * w * 4:(y + 1) * w * 4] for y in range(h))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b""))

def far(a, b):
    d = [abs(x - y) for x, y in zip(a, b)]
    return {"mean": round(sum(d) / len(d), 4), "largest": max(d), "over8": sum(v > 8 for v in d), "values": len(d), "passes": sum(d) / len(d) < 0.3 and sum(v > 8 for v in d) < len(d) / 500}

SEEK = """
const [way, times] = args;
const m = await import('./postyframes.js'), film = document.querySelector('postyframes-film');
const told = {way, runs: 0, frames: []};
const orig = m.Engine.prototype.chip;
let eng, chipped;
m.Engine.prototype.chip = function () {
  eng = this;
  return (chipped = way === 'processor' ? Promise.resolve() : orig.call(this).then(() => {
    if (!this.gpu) return;
    const desk = this.gpu, run = desk.run;
    desk.run = (...a) => { told.runs++; return run.apply(desk, a); };
  }));
};
await film.ready;
await film.picture(0);
await chipped;
const canvas = film.shadowRoot.getElementById('c');
for (const t of times) {
  const from = performance.now();
  await new Promise((g, b) => { film.addEventListener('seeked', g, {once: true}); film.addEventListener('error', (e) => b(e.detail), {once: true}); film.currentTime = t; });
  const ms = performance.now() - from;
  const px = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
  let text = '';
  for (let i = 0; i < px.length; i += 30000) text += String.fromCharCode(...px.subarray(i, i + 30000));
  told.frames.push({t, ms: Math.round(ms), w: canvas.width, h: canvas.height, px: btoa(text)});
}
told.chip = !!eng.gpu;
told.why = eng.why || null;
return told;
"""

ABOUT = """
const a = {agent: navigator.userAgent, webgpu: !!navigator.gpu, videoDecoder: !!globalThis.VideoDecoder};
if (navigator.gpu) {
  try {
    const x = await navigator.gpu.requestAdapter({powerPreference: 'high-performance'});
    a.adapter = x ? {vendor: x.info?.vendor, architecture: x.info?.architecture, device: x.info?.device, description: x.info?.description, fallback: x.info?.isFallbackAdapter ?? x.isFallbackAdapter} : null;
  } catch (e) { a.adapter = String(e.message || e); }
}
return a;
"""

PLAY = """
const film = document.querySelector('postyframes-film');
await film.ready;
film.muted = true;
await film.picture(0);
const canvas = film.shadowRoot.getElementById('c');
const code = () => {
  if (canvas.width !== 640) return null;
  const d = canvas.getContext('2d').getImageData(0, 60, 480, 1).data;
  let n = 0;
  for (let k = 0; k < 8; k++) n = n * 2 + (d[(k * 60 + 30) * 4] > 127 ? 1 : 0);
  return n;
};
const seen = [], events = [];
film.addEventListener('waiting', () => events.push('waiting'));
film.addEventListener('error', (e) => events.push('error ' + e.detail.message));
let over = false;
film.addEventListener('ended', () => { over = true; });
const from = performance.now();
await film.play();
while (!over && performance.now() - from < 20000) {
  await new Promise((g) => requestAnimationFrame(() => setTimeout(g, 0)));
  const n = code();
  if (n !== null && !film.paused) seen.push([film.currentTime, n]);
}
return {ended: over, took: performance.now() - from, seen, events};
"""

def go(name):
    ask("POST", s + "/url", {"url": home + name + "/index.html"})
    time.sleep(1)

report = {"browser": browser, "version": version, "system": sys.platform, "films": {}}
try:
    go("shadow")
    report["about"] = run(ABOUT)
    print(json.dumps({"browser": browser, "version": version, **report["about"]}), flush=True)
    for name, at in times.items():
        report["films"][name] = {}
        for way in ("chip", "processor"):
            go(name)
            told = run(SEEK, way, at)
            if "failed" in told:
                report["films"][name][way] = told
                print(name, way, "FAILED", told["failed"][:500], flush=True)
                continue
            for f in told["frames"]:
                px = base64.b64decode(f.pop("px"))
                want = open(os.path.join(pages, f"{name}-{f['t']}-program.rgba"), "rb").read()
                png(os.path.join(out, f"{browser}-{name}-{f['t']}-{way}.png"), f["w"], f["h"], px)
                f.update(far(px, want) if len(px) == len(want) else {"size": [f["w"], f["h"]]})
                if name == "clip":
                    code = lambda b: int("".join("1" if b[(60 * f["w"] + k * 60 + 30) * 4] > 127 else "0" for k in range(8)), 2)
                    f["clip_frame"], f["program_clip_frame"] = code(px), code(want)
                print(name, way, json.dumps(f), flush=True)
            del told["frames"][:0]
            report["films"][name][way] = told
            print(name, way, "by", "chip" if told["chip"] else "processor", "chip rounds", told["runs"], "why", told["why"], flush=True)
    go("clip")
    played = run(PLAY)
    if "failed" in played:
        report["play"] = played
        print("play FAILED", played["failed"][:500], flush=True)
    else:
        lag = [(t * 30 - n) * 1000 / 30 for t, n in played["seen"] if t < 3.95]
        report["play"] = {"ended": played["ended"], "seconds": round(played["took"] / 1000, 2), "samples": len(lag), "different_frames_of_120": len({n for _, n in played["seen"]}), "behind_ms_median": round(sorted(lag)[len(lag) // 2], 1) if lag else None, "behind_ms_most": round(max(lag), 1) if lag else None, "ahead_ms_most": round(-min(lag), 1) if lag else None, "over_50ms": sum(abs(v) > 50 for v in lag), "events": played["events"]}
        print("play", json.dumps(report["play"]), flush=True)
finally:
    json.dump(report, open(os.path.join(out, browser + ".json"), "w"), indent=1)
    try:
        ask("DELETE", s)
    finally:
        driver.terminate()
