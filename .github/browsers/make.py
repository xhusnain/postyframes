import os, shutil, subprocess, json
root = os.getcwd()
pf = os.path.join(root, "target/release/postyframes")
src, out = os.path.join(root, "made/src"), os.path.join(root, "made/pages")
os.makedirs(src, exist_ok=True)
os.makedirs(out, exist_ok=True)
shutil.copy("templates/map-route/island.glb", src)
world = lambda light, body: f'<film width="640" height="360" fps="30"><scene duration="2s" style="padding: 0px"><world camera="0 1.8 6" look="0 0.6 0" light="{light}" style="position: absolute; inset: 0px">{body}</world></scene></film>'
ground = '<mesh shape="plane" size="30 1 30" color="#4a5a48" surface="grass"/>'
films = {
    "shadow": world("day", ground + '<mesh shape="box" size="1 1 1" pos="-1.9 0.5 0" turn="0 {t*60} 0" color="#a5502f" surface="brick"/><model src="island.glb" scale="2.4" pos="0.2 0 0" turn="0 {t*30} 0"/><mesh shape="sphere" size="1.1" pos="2.1 0.55 0.4" color="#d0d4da" metal="1" shine="0.9"/>'),
    "night": world("night", ground + '<flame pos="-1.2 0.3 0" size="0.7"/><light pos="0 4 2" to="0.6 0 0" cone="36" beam="0.5" power="2" reach="9"/><light pos="1.5 1.4 0.6" color="#ffb060" reach="5"/><mesh shape="sphere" size="0.6" pos="0.8 0.4 0" color="#ffffff"/><mesh shape="torus" size="0.9" pos="2 0.8 0" turn="{t*50} 20 0" color="#ffb040" glow/><particles pos="0 0.2 0.6" rate="30" life="1.6" speed="0 1 0" spread="0.5" size="0.06" color="#ffb040" glow/>'),
    "glass": world("studio", '<mesh shape="plane" size="30 1 30" color="#3a3340"/><mesh shape="box" size="3 1.8 0.1" pos="0 0.9 -1" color="#e86f3c"/><mesh shape="sphere" size="1.3" pos="{-1 + t*0.3} 0.7 0.4" color="#ffffff" glass/><mesh shape="sphere" size="1.1" pos="0.7 0.7 0.5" color="#cfe8ff" opacity="0.25" shine="0.95"/><mesh shape="sphere" size="0.8" pos="2 1 0" color="#ffc440" glow="soft" opacity="0.8"/>'),
    "clip": '<film width="640" height="360" fps="30"><scene duration="4s" style="padding: 0px"><video src="code.mp4" style="position: absolute; left: 0px; top: 0px; width: 640px; height: 360px"/><h1 sound="pop" style="position: absolute; left: 20px; top: 250px; margin: 0px; color: #ffffff; font-size: 40px">In step</h1></scene></film>',
}
frames = bytearray()
for n in range(120):
    row = b"".join((b"\xff\xff\xff" if n >> (7 - k) & 1 else b"\0\0\0") * 60 for k in range(8)) + b"\x30\x60\x90" * 160
    low = b"".join(bytes(((x + n * 4) % 200, 90, 140)) for x in range(640))
    frames += row * 120 + low * 240
subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "640x360", "-r", "30", "-i", "-", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "16", os.path.join(src, "code.mp4")], input=bytes(frames), check=True)
times = {"shadow": [0.2, 0.9, 1.6], "night": [0.2, 0.9, 1.6], "glass": [0.2, 0.9, 1.6], "clip": [0.5, 1.3, 2.7, 3.5]}
for name, film in films.items():
    f = os.path.join(src, name + ".html")
    open(f, "w").write(film)
    to = os.path.join(out, name)
    subprocess.run([pf, "embed", f, "--live", "-o", to], check=True)
    for t in times[name]:
        png = os.path.join(out, f"{name}-{t}-program.png")
        subprocess.run([pf, "still", f, "--at", str(t), "--big", "-o", png], check=True)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", png, "-f", "rawvideo", "-pix_fmt", "rgba", png[:-4] + ".rgba"], check=True)
json.dump(times, open(os.path.join(out, "times.json"), "w"))
