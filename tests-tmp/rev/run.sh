set -u
old="$PWD/both/old"
new="$PWD/both/new"
seen="$PWD/seen"
mkdir -p "$seen/films" "$seen/parts" "$seen/drafts" "$seen/body"
report="$seen/result.txt"
: > "$report"
for f in templates/*/film.html examples/*.html tests/films/*.html tests/films/sound/film.html docs/knowledge/what-people-notice/*.html; do
  [ -f "$f" ] || continue
  n=$(echo "$f" | tr / _)
  for side in old new; do
    bin=$old
    [ $side = new ] && bin=$new
    "$bin" check "$f" 2>&1 | grep -E '^(error|warning)' > "$seen/films/$n.$side.txt"
    "$bin" sheet "$f" -o "$seen/films/$n.$side.png" > /dev/null 2>&1
  done
  if ! diff -q "$seen/films/$n.old.txt" "$seen/films/$n.new.txt" > /dev/null; then
    echo "CHECK $f" >> "$report"
    diff "$seen/films/$n.old.txt" "$seen/films/$n.new.txt" >> "$report"
  fi
  if cmp -s "$seen/films/$n.old.png" "$seen/films/$n.new.png"; then
    rm "$seen/films/$n.old.png" "$seen/films/$n.new.png"
  else
    echo "PICTURE $f" >> "$report"
  fi
  echo "seen $f" >> "$seen/films.list"
done

cd "$seen/parts"
i=0
while IFS='@' read -r head body; do
  i=$((i + 1))
  echo "<film width=\"1080\" height=\"1080\" fps=\"30\"$head><scene duration=\"3s\">$body</scene></film>" > p$i.html
  echo "p$i$head $body" >> list.txt
  for side in old new; do
    bin=$old
    [ $side = new ] && bin=$new
    "$bin" still p$i.html --at 2.8 -o p$i.$side.png > /dev/null 2>&1
    "$bin" still p$i.html --at 0.4 -o p$i.$side.early.png > /dev/null 2>&1
    "$bin" check p$i.html 2>&1 | grep -E '^(error|warning)' > p$i.$side.txt
  done
done <<'P'
 lang="de"@<bars data="Aug: 1.720 | Sep: 1.840 | Okt: 980"/>
@<bars data="Aug: 1.720 | Sep: 1.840 | Okt: 980"/>
 lang="de"@<bars data="A: 63,5 | B: 7,25 | C: 98"/>
 lang="de"@<h1 style="font-size: 200px" count-from="0" count-duration="1s">63,5 °C</h1>
 lang="de"@<ring value="8,5" of="10"/>
@<goal from="1,000" to="12,500"/>
 lang="de"@<goal from="1.000" to="12.500 €"/>
@<bars data="Germany: 5,900 | Spain: 3,100 | Malta: 980"/>
@<h1 style="font-size: 200px" count-from="1,000" count-duration="1s">$48,250</h1>
P

cd "$seen/drafts"
printf '%s\n' 'Ein Werbefilm, 30 Sekunden, 9:16. "Kalter Tee?" "Tidemug"' > de.md
printf '%s\n' 'Un film de 30 secondes, 9:16. "Encore froid ?" puis "Tidemug".' > fr.md
printf '%s\n' 'A 20 second advert in 9:16 for the Tidemug, a travel mug. It opens with the question "Cold tea again?". It holds 57 °C for 6 hours. It ends with the price, 49 euros, and the address tidemug.example.' > en.md
printf '%s\n' 'A film for a mug, 9:16. After 5 seconds the lid closes. "Hello" "Tidemug"' > after.md
for b in de fr en after; do
  for side in old new; do
    bin=$old
    [ $side = new ] && bin=$new
    mkdir -p $b.$side && cp $b.md $b.$side/
    (cd $b.$side && "$bin" start $b.md -o film.html > said.txt 2>&1; "$bin" sheet film.html -o sheet.png > /dev/null 2>&1)
  done
done

cd "$seen/body"
cat > body.html <<'P'
<film width="1920" height="1080" fps="30"><scene duration="3s"><world light="studio" camera="0 2.2 6" look="0 0.5 0">
<mesh shape="plane" size="60 1 60" color="#d8d4cc"/>
<mesh shape="body" cuts="0 0.2 0.3 0.15, 0.3 0.9 0.6 0.3, 1.1 0.8 0.5 0.25, 1.9 1 0.9 0.45, 2.6 0.7 0.8 0.4" round="0.8" color="#c33" pos="-3 0 0"/>
<mesh shape="body" cuts="0 0 0 0.4, 0.2 0.6 0.5 0.4, 1 0.9 0.8 0.5, 1.8 0.5 0.4 0.4, 2 0 0 0.4" color="#2a6" pos="0 0 0" turn="0 {t*40} 0"/>
<mesh shape="body" cuts="0 0.8 0.8 0.4, 0.5 0.8 0.8 0.4, 1 1.4 0.6 0.3" round="0" color="#36c" pos="2 0 0" surface="wood"/>
</world></scene></film>
P
"$new" check body.html > check.txt 2>&1
"$new" sheet body.html -o sheet.png > /dev/null 2>&1
"$new" still body.html --at 1 --big -o still.png > /dev/null 2>&1
cat "$report"
