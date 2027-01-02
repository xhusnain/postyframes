import http.server, os, re, sys, functools, json, base64
W = sys.argv[1]
class H(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript", ".wasm": "application/wasm", ".m4a": "audio/mp4"}
    def log_message(self, *a): pass
    def end_headers(self):
        self.send_header("Cache-Control", "no-store"); super().end_headers()
    def do_POST(self):
        name = re.sub(r"[^\w.-]", "", self.path.split("/")[-1])
        d = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        for k, v in d.pop("shots", {}).items():
            open(f"{W}/shots/{name}-{k}.png", "wb").write(base64.b64decode(v.split(",")[1]))
        open(f"{W}/shots/{name}.json", "w").write(json.dumps(d, indent=1))
        self.send_response(204); self.end_headers()
    def do_GET(self):
        m = re.match(r"bytes=(\d*)-(\d*)$", self.headers.get("Range") or "")
        p = self.translate_path(self.path)
        if not m or not os.path.isfile(p): return super().do_GET()
        b = open(p, "rb").read(); n = len(b)
        a = int(m[1]) if m[1] else n - int(m[2]); z = min(int(m[2]), n - 1) if m[1] and m[2] else n - 1
        self.send_response(206)
        self.send_header("Content-Type", self.guess_type(p)); self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Range", f"bytes {a}-{z}/{n}"); self.send_header("Content-Length", str(z - a + 1)); self.end_headers()
        self.wfile.write(b[a:z + 1])
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(H, directory=W + "/film"))
open(W + "/port", "w").write(str(s.server_address[1]))
s.serve_forever()
