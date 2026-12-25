set -u
old=$1; new=$2; out=seen; mkdir -p $out
ffmpeg -v error -y -f lavfi -i sine=frequency=300:duration=2 tests-tmp/talk.wav
cut() { timeout 200 "$1" render "$2" -o "$3" --draft > "$3.txt" 2>&1; }
for f in tests-tmp/must-change.html tests-tmp/plain-words.html tests-tmp/karaoke.html templates/customer-quote/film.html $(ls templates/*/film.html | grep -v customer-quote) examples/*.html scenes/*.html tests/films/lunch.html tests/films/grounds.html; do
  [ -f "$f" ] || continue
  n=$(echo "$f" | tr '/' '-' | sed 's/.html$//')
  d=$(dirname "$f"); rm -rf "$d/.postyframes"
  cut "$old" "$f" "$out/$n-old.mp4"; a=$?; rm -rf "$d/.postyframes"
  cut "$new" "$f" "$out/$n-new.mp4"; b=$?; rm -rf "$d/.postyframes"
  "$old" check "$f" > "$out/$n-old.check" 2>&1; c=$?
  "$new" check "$f" > "$out/$n-new.check" 2>&1; e=$?
  rm -rf "$d/.postyframes"
  said=$(diff -q "$out/$n-old.check" "$out/$n-new.check" > /dev/null && echo same || echo DIFFERENT)
  if [ $a -ne 0 ] || [ $b -ne 0 ]; then echo "NOT-COMPARED $f render $a $b | check $c $e $said | $(tail -1 "$out/$n-new.mp4.txt" | cut -c1-160)"; rm -f "$out/$n"-*.mp4; continue; fi
  for v in old new; do ffmpeg -v error -i "$out/$n-$v.mp4" -map 0:v -f framemd5 - | grep -v '^#' | awk -F, '{print $NF}' > "$out/$n-$v.md5"; done
  total=$(wc -l < "$out/$n-old.md5"); moved=$(paste "$out/$n-old.md5" "$out/$n-new.md5" | awk '$1!=$2' | wc -l)
  echo "$([ $moved = 0 ] && echo same || echo CHANGED) $f frames $total changed $moved | check $c $e $said"
  [ $moved = 0 ] && rm -f "$out/$n"-*
done | tee seen/result.txt
