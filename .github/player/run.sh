set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$RUNNER_TEMP/player"
mkdir -p "$work/film" "$work/shots" "$work/near" "$work/release" "$work/got"
case "$RUNNER_OS" in
  Linux) pattern='*linux-x64.tar.gz' ;;
  Windows) pattern='*windows-x64.zip' ;;
  macOS) pattern='*macos-apple.tar.gz' ;;
esac
gh release download v1.6.0 -R "$GITHUB_REPOSITORY" -p "$pattern" -p "$pattern.sha256" -D "$work/got"
(cd "$work/got" && if command -v sha256sum >/dev/null; then sha256sum -c ./*.sha256; else shasum -a 256 -c ./*.sha256; fi)
case "$RUNNER_OS" in
  Windows) 7z x -y -o"$work/release" "$work"/got/*.zip >/dev/null ;;
  *) tar -xzf "$work"/got/*.tar.gz -C "$work/release" ;;
esac
pf="$(find "$work/release" -type f \( -name postyframes -o -name postyframes.exe \) | head -1)"
"$pf" --version
cp "$here/test.html" "$work/film/test.html"
cd "$work/film"
ffmpeg -loglevel error -y -f lavfi -i testsrc2=size=640x360:rate=30:duration=5 -f lavfi -i sine=frequency=440:duration=5 -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest clip.mp4
ffmpeg -loglevel error -y -f lavfi -i sine=frequency=440:duration=5 tone.wav
cat > clip.html <<'F'
<film width="640" height="360" fps="30"><scene duration="5s" style="padding: 0px"><video src="clip.mp4" volume="1" style="position: absolute; inset: 0px; width: 640px; height: 360px"/></scene></film>
F
cat > three.html <<'F'
<film width="640" height="360" fps="30"><style>film { background: #dfe6ee }</style><scene duration="5s" style="padding: 0px"><world camera="0 2.2 6" look="0 0.6 0" light="day" style="position: absolute; inset: 0px"><mesh shape="plane" size="12 1 12" color="#e8e2d6"/><mesh shape="box" pos="-1.4 0.6 0" size="1.2" turn="0 {t*50} 0" color="#e4572e"/><mesh shape="sphere" pos="0.2 0.7 0" size="1.4" color="#c9a14a" metal="1"/><mesh shape="torus" pos="1.8 0.9 0" size="1.2" turn="{t*40} 30 0" color="#2e86ab" shine="0.8"/><mesh shape="sphere" pos="0.9 0.5 1.5" size="0.9" color="#ffffff" opacity="0.4"/></world><h1 style="position: absolute; left: 30px; top: 16px; margin: 0px; font-size: 32px; color: #1b2a41">Chip or processor</h1></scene></film>
F
for f in clip three; do "$pf" embed "$f.html" --live -o "web-$f"; done
for at in 0.5 2.5 4.2; do "$pf" still three.html --at "$at" --big -o "../shots/ref-three-$at.png"; done
for at in 0.5 1.2 2.5 3.5 4.2; do "$pf" still clip.html --at "$at" --big -o "../shots/ref-clip-$at.png"; done
for at in 0.4667 0.534 1.1667 1.234 2.4667 2.534 3.4667 3.534 4.1667 4.234; do "$pf" still clip.html --at "$at" --big -o "../near/n-$at.png"; done
python="$(command -v python3 || command -v python)"
cd "$work"
"$python" -I "$here/serve.py" "$(if [ "$RUNNER_OS" = Windows ]; then cygpath -m "$work"; else echo "$work"; fi)" &
server=$!
for i in $(seq 1 20); do [ -s port ] && break; sleep 1; done
for browser in $BROWSERS; do
  if [ "$RUNNER_OS" = Linux ]; then
    xvfb-run -a "$python" -I "$here/drive.py" "$browser" "$work" || echo "::warning::$browser did not run"
  else
    "$python" -I "$here/drive.py" "$browser" "$work" || echo "::warning::$browser did not run"
  fi
done
kill "$server"
"$python" -I "$here/compare.py" "$work"
