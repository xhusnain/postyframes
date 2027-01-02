import http.server, json, os, subprocess, sys, threading, time, urllib.request
pages = os.path.abspath(sys.argv[1])
told = []
PAGE = """<!doctype html><meta charset="utf-8"><body><postyframes-film id="film" style="width:640px"></postyframes-film><script type="module">
const out = {};
const ways = {
  data: async (c, o) => c.getContext('2d', o).getImageData(0, 0, c.width, c.height).data,
  bitmap: async (c) => { const b = await createImageBitmap(c); const n = document.createElement('canvas'); n.width = c.width; n.height = c.height; const x = n.getContext('2d', {willReadFrequently: true}); x.drawImage(b, 0, 0); return x.getImageData(0, 0, c.width, c.height).data; },
  off: async (c) => { const n = new OffscreenCanvas(c.width, c.height); const x = n.getContext('2d', {willReadFrequently: true}); x.drawImage(c, 0, 0); return x.getImageData(0, 0, c.width, c.height).data; },
  png: async (c) => new Uint8Array(await (await new Promise((g) => c.toBlob(g, 'image/png'))).arrayBuffer()),
  url: async (c) => c.toDataURL('image/png'),
  frame: async (c) => { const f = new VideoFrame(c, {timestamp: 0}); const b = new Uint8Array(f.allocationSize()); await f.copyTo(b); const s = f.format; f.close(); return {length: b.length, 0: s + ' ' + b.slice(0, 8)}; },
  gl: async (c) => { const g = document.createElement('canvas').getContext('webgl2'); const t = g.createTexture(); g.bindTexture(g.TEXTURE_2D, t); g.texImage2D(g.TEXTURE_2D, 0, g.RGBA, g.RGBA, g.UNSIGNED_BYTE, c); const f = g.createFramebuffer(); g.bindFramebuffer(g.FRAMEBUFFER, f); g.framebufferTexture2D(g.FRAMEBUFFER, g.COLOR_ATTACHMENT0, g.TEXTURE_2D, t, 0); const b = new Uint8Array(c.width * c.height * 4); g.readPixels(0, 0, c.width, c.height, g.RGBA, g.UNSIGNED_BYTE, b); return b; },
};
const all = async (c, o) => { const r = {size: [c.width, c.height]}; for (const [k, f] of Object.entries(ways)) { try { const v = await f(c, o); r[k] = 'ok ' + v.length + ' first ' + (typeof v === 'string' ? v.slice(0, 30) : Array.from({length: 8}, (_, i) => v[i])); } catch (e) { r[k] = 'FAILED ' + e; } } return r; };
const plain = (o, put) => { const c = document.createElement('canvas'); c.width = 640; c.height = 360; const x = c.getContext('2d', o); if (put) x.putImageData(new ImageData(new Uint8ClampedArray(640 * 360 * 4).fill(200), 640, 360), 0, 0); else { x.fillStyle = '#c86432'; x.fillRect(0, 0, 640, 360); } return c; };
try {
  out.agent = navigator.userAgent;
  out.gpu = navigator.gpu ? String(await navigator.gpu.requestAdapter()) : 'none';
  out.fill = await all(plain());
  out.put = await all(plain(undefined, true));
  out.often = await all(plain({willReadFrequently: true}, true), {willReadFrequently: true});
  const m = await import('./postyframes.js');
  const film = document.getElementById('film');
  let hooked = 0;
  const chip = m.Engine.prototype.chip;
  m.Engine.prototype.chip = function () { hooked++; out.sameEngine = true; return chip.call(this); };
  film.src = '.';
  await film.ready;
  const p = await film.picture(0.5);
  out.picture = [p.width, p.height, ...p.data.slice(0, 8)];
  await new Promise((g, b) => { film.addEventListener('seeked', g, {once: true}); film.addEventListener('error', (e) => b(e.detail), {once: true}); film.currentTime = 0.5; });
  out.hooked = hooked;
  out.film = await all(film.shadowRoot.getElementById('c'));
} catch (e) { out.failed = String(e) + ' ' + e.stack; }
await fetch('/told', {method: 'POST', body: JSON.stringify(out)});
</script>"""

class Here(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript", ".m4a": "audio/mp4"}
    def __init__(self, *a):
        super().__init__(*a, directory=pages)
    def log_message(self, *a):
        pass
    def do_GET(self):
        if self.path.endswith("/probe.html"):
            b = PAGE.encode()
            self.send_response(200)
            self.send_header("content-type", "text/html")
            self.send_header("content-length", str(len(b)))
            self.end_headers()
            self.wfile.write(b)
        else:
            super().do_GET()
    def do_POST(self):
        told.append(json.loads(self.rfile.read(int(self.headers["content-length"]))))
        self.send_response(204)
        self.end_headers()

server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Here)
threading.Thread(target=server.serve_forever, daemon=True).start()

def tool(name, kept):
    return os.path.join(os.environ[kept], name) if os.environ.get(kept) else name

for browser in sys.argv[2:]:
    command = {"safari": ["safaridriver", "-p", "4571"], "firefox": [tool("geckodriver", "GECKOWEBDRIVER"), "--port", "4571"], "chrome": [tool("chromedriver", "CHROMEWEBDRIVER"), "--port=4571"]}[browser]
    driver = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    def ask(method, path, body=None):
        req = urllib.request.Request("http://127.0.0.1:4571" + path, None if body is None else json.dumps(body).encode(), {"content-type": "application/json"}, method=method)
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                return json.load(r)["value"]
        except urllib.error.HTTPError as e:
            raise RuntimeError(e.read().decode()[:600])
    try:
        time.sleep(3)
        caps = {"browserName": browser}
        if sys.platform == "linux":
            if browser == "firefox":
                caps["moz:firefoxOptions"] = {"args": ["-headless"]}
            if browser == "chrome":
                caps["goog:chromeOptions"] = {"args": ["--headless=new", "--no-sandbox", "--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-webgpu-adapter=swiftshader"]}
        s = ask("POST", "/session", {"capabilities": {"alwaysMatch": caps}})
        told.clear()
        for name in ["glass"]:
            ask("POST", f"/session/{s['sessionId']}/url", {"url": f"http://127.0.0.1:{server.server_port}/{name}/probe.html"})
            end = time.time() + 90
            while not told and time.time() < end:
                time.sleep(0.5)
            print(browser, s["capabilities"].get("browserVersion"), json.dumps(told.pop(), indent=1) if told else "no answer", flush=True)
        ask("DELETE", f"/session/{s['sessionId']}")
    except Exception as e:
        print(browser, "FAILED", repr(e)[:800], flush=True)
    driver.terminate()
    driver.wait()
