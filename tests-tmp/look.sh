set -e
F="--config profile.release.lto=false --config profile.release.codegen-units=16"
cargo build --release --locked $F --bin postyframes
mkdir -p seen; cp target/release/postyframes seen-new
git fetch -q --depth 1 origin next-v0.9.36
git worktree add -q ../before FETCH_HEAD
(cd ../before && git log -1 --format=%H && CARGO_TARGET_DIR="$OLDPWD/target" cargo build --release --locked $F --bin postyframes)
cp target/release/postyframes seen-old
python3 tests-tmp/pairs.py ./seen-new pairs-new | tee seen/pairs-new.txt
python3 tests-tmp/pairs.py ./seen-old pairs-old | tail -1 | tee seen/pairs-old.txt
./seen-new render tests-tmp/photo-source.html -o source.mp4
ffmpeg -v error -y -i source.mp4 -frames:v 1 tests-tmp/photo.png
for f in words photo world; do
  for v in old new; do
    ./seen-$v check tests-tmp/$f.html > seen/$f-$v.txt 2>&1 || true
    ./seen-$v render tests-tmp/$f.html -o seen/$f-$v.mp4
    n=$(ffprobe -v error -count_frames -select_streams v -show_entries stream=nb_read_frames -of csv=p=0 seen/$f-$v.mp4 | tr -dc 0-9)
    ffmpeg -v error -y -i seen/$f-$v.mp4 -vf "select='gte(n,$((n-15)))',scale=216:-2,tile=5x3" -frames:v 1 seen/$f-$v.png
  done
  ffmpeg -v error -y -i seen/$f-old.mp4 -i seen/$f-new.mp4 -filter_complex hstack -an seen/$f-side.mp4
  ffmpeg -v error -y -sseof -0.6 -i seen/$f-side.mp4 -vf "setpts=5*PTS" seen/$f-side-slow.mp4
done
