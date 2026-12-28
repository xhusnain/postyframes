set -u
old=$1; new=$2; part=${3:-0}; parts=${4:-1}; out=seen; mkdir -p $out
draw() { timeout 600 "$1" render "$2" -o "$3.mp4" $4 > "$3.txt" 2>&1; }
sums() { ffmpeg -v error -i "$1.mp4" -map 0:v -f framemd5 - | grep -v '^#' | awk -F, '{print $NF}' > "$1.md5"; }
moved() { paste "$1" "$2" | awk '$1!=$2' | wc -l | tr -d ' '; }
said() { grep -E '^(error|warning) ' "$1" | sort; }
told() {
  f=$1; p=$2
  comm -13 <(said "$p-old.check") <(said "$p-new.check") | sed "s#^#  NEW $f: #"
  comm -23 <(said "$p-old.check") <(said "$p-new.check") | sed "s#^#  GONE $f: #"
  x=$(tail -n 1 "$p-old.check"); y=$(tail -n 1 "$p-new.check"); [ "$x" = "$y" ] || echo "  STOP $f: check $x then $y"
  diff "$p-old.check" "$p-new.check" | grep -E '^[<>]' | grep -vE '^[<>] (error|warning) ' | head -n 8 | sed "s#^#  CHECK $f: #"
  diff "$p-old.motion" "$p-new.motion" | grep -E '^[<>]' | head -n 20 | sed "s#^#  MOTION $f: #"
}
one() {
  f=$1; how=$2; n=$(echo "$f" | tr '/' '-' | sed 's/\.html$//'); d=$(dirname "$f"); p=$out/$n
  rm -rf "$d/.postyframes"; draw "$old" "$f" "$p-old" "$how"; a=$?
  [ "$f" = tests-tmp/must-change.html ] && sed -i 's/#111111/#c00000/' "$f"
  rm -rf "$d/.postyframes"; draw "$new" "$f" "$p-new" "$how"; b=$?
  [ "$f" = tests-tmp/must-change.html ] && sed -i 's/#c00000/#111111/' "$f"
  for v in old new; do
    rm -rf "$d/.postyframes"; if [ $v = old ]; then x=$old; else x=$new; fi
    [ "$f" = tests-tmp/must-warn.html ] && { if [ $v = old ]; then sed -i 's/car horn/ding/' "$f"; else sed -i 's/make="ding"/make="car horn"/' "$f"; fi; }
    "$x" check "$f" > "$p-$v.check" 2>&1; echo "exit $?" >> "$p-$v.check"
    "$x" motion "$f" > "$p-$v.motion" 2>&1; echo "exit $?" >> "$p-$v.motion"
  done
  rm -rf "$d/.postyframes"
  sed -i -E 's/ in [0-9.]+ m?s,/,/; s#/tmp/[^ ]*##g' "$p-old.check" "$p-new.check" "$p-old.motion" "$p-new.motion"
  c=$(cmp -s "$p-old.check" "$p-new.check" && echo same || echo DIFFERENT)
  m=$(cmp -s "$p-old.motion" "$p-new.motion" && echo same || echo DIFFERENT)
  told "$f" "$p"
  if [ $a -ne 0 ] || [ $b -ne 0 ]; then
    echo "NOT-COMPARED $f render $a $b | check $c | motion $m | $(tail -n 1 "$p-new.txt" | head -c 160)"; rm -f "$p"-*.mp4; return
  fi
  sums "$p-old"; sums "$p-new"
  total=$(wc -l < "$p-old.md5" | tr -d ' '); after=$(wc -l < "$p-new.md5" | tr -d ' '); k=$(moved "$p-old.md5" "$p-new.md5")
  if [ "$k" = 0 ]; then echo "same $f frames $total | check $c | motion $m"; rm -f "$p"-*.mp4; [ $c$m = samesame ] && rm -f "$p"-*; return; fi
  draw "$old" "$f" "$p-again" "$how"; rm -rf "$d/.postyframes"; sums "$p-again"
  where=$(paste "$p-old.md5" "$p-new.md5" | awk '$1!=$2 {if (!a) a=NR; b=NR} END {print a "-" b}')
  echo "CHANGED $f frames $total then $after changed $k ($where) | old against itself $(moved "$p-old.md5" "$p-again.md5") | check $c | motion $m"
}
count=0
take() { mine=$((count % parts == part)); count=$((count + 1)); [ $mine = 1 ]; }
{
  "$old" --version; "$new" --version
  one tests-tmp/must-change.html ""
  one tests-tmp/must-warn.html ""
  for f in tests-tmp/small/*.html; do take && one "$f" ""; done
  for f in templates/*/film.html examples/*.html tests/films/*.html tests/films/sound/film.html docs/knowledge/what-people-notice/*.html; do [ -f "$f" ] && take && one "$f" "--draft"; done
} | tee $out/result.txt
grep -q '^CHANGED tests-tmp/must-change.html' $out/result.txt || { echo "the control film did not change: this comparison proves nothing"; exit 1; }
grep -q '^  NEW tests-tmp/must-warn.html: warning sound-words' $out/result.txt || { echo "the control warning is missing: the list of warnings proves nothing"; exit 1; }
