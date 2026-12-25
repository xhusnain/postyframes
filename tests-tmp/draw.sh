set -e
mkdir -p seen
P=target/release/postyframes
for f in boot-old boot-new bootc-old bootc-new; do
  $P check tests-tmp/$f.html > seen/$f.txt || true
  for t in 0.5 1.5 2.5 3.5 4.5 5.5; do $P still tests-tmp/$f.html --at $t --big -o seen/$f-$t.png; done
done
for f in kettle-old kettle-new; do
  $P check tests-tmp/$f.html > seen/$f.txt || true
  for t in 0.4 1.5 2.8 3.0 3.3 6.0 7.5; do $P still tests-tmp/$f.html --at $t --big -o seen/$f-$t.png; done
done
