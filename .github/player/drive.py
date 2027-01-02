import json, os, shutil, subprocess, sys, threading, time, urllib.request, base64

which, work = sys.argv[1], sys.argv[2]
port = open(os.path.join(work, "port")).read()
where = os.environ.get("GECKOWEBDRIVER", "")
if which == "safari":
    program = ["safaridriver", "-p", "47613"]
else:
    found = shutil.which("geckodriver", path=where) if where else None
    program = [found or shutil.which("geckodriver"), "--port", "47613"]


def call(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    asked = urllib.request.Request("http://127.0.0.1:47613" + path, method=method, data=data, headers={"Content-Type": "application/json"})
    try:
        return json.load(urllib.request.urlopen(asked, timeout=120))["value"]
    except urllib.error.HTTPError as e:
        raise RuntimeError(e.read().decode()[:800])


driver = subprocess.Popen(program)
session = None
try:
    time.sleep(3)
    made = call("POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "safari" if which == "safari" else "firefox"}}})
    session = "/session/" + made["sessionId"]
    said = made["capabilities"]
    print(which, said.get("browserVersion"), said.get("platformName"))
    call("POST", session + "/window/rect", {"width": 900, "height": 700})
    for film in ["web-clip", "web-three"]:
        name = os.path.join(work, "shots", which + "-" + film[4:] + ".json")
        call("POST", session + "/url", {"url": f"http://127.0.0.1:{port}/test.html?f={film}&tag={which}"})
        tapped, step = False, None
        for _ in range(360):
            time.sleep(0.5)
            try:
                step = json.load(open(name))["step"]
            except (OSError, ValueError, KeyError):
                continue
            if step == "tap" and not tapped:
                tapped = True
                found = call("POST", session + "/element", {"using": "css selector", "value": "postyframes-film"})
                call("POST", session + "/element/" + list(found.values())[0] + "/click", {})
            if step in ("done", "failed"):
                break
        print(film, step)
        open(os.path.join(work, "shots", which + "-screen-" + film[4:] + ".png"), "wb").write(base64.b64decode(call("GET", session + "/screenshot")))
        if os.path.exists(name):
            told = json.load(open(name))
            told["browser"] = str(said.get("browserVersion"))
            open(name, "w").write(json.dumps(told, indent=1))
finally:
    if session:
        call("DELETE", session)
    driver.terminate()
