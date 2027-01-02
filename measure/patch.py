import re
def put(path, pairs):
    s = open(path).read()
    for a, b in pairs:
        assert a in s, (path, a)
        s = s.replace(a, b, 1)
    open(path, 'w').write(s)
put('src/physics.rs', [
 ('        bodies::ruled(all, &self.planes, self.s.gravity, long, self.s.flat, rules)\n', '''        let shape: Vec<(String, usize, usize)> = all.iter().zip(&self.s.items).filter(|b| !b.0.fixed).map(|(b, i)| (i.ask.name(), b.parts.len(), b.parts.iter().map(|p| match p { Part::Hull(h) => h.pts.len(), _ => 1 }).sum())).collect();
        let (still, walls) = (all.iter().filter(|b| b.fixed).count(), all.iter().filter(|b| b.fixed).map(|b| b.parts.len()).sum::<usize>());
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        format!("{all:?} {long}").hash(&mut h);
        let z = std::time::Instant::now();
        let out = bodies::ruled(all, &self.planes, self.s.gravity, long, self.s.flat, rules);
        eprintln!("S {:016x} {long:.2}s ms {} still {still} walls {walls} saw [0,0,0,0,0,0] {shape:?}", h.finish(), z.elapsed().as_millis());
        out
'''),
 ('        let mark = self.mark();\n', '        let mark = self.mark();\n        eprintln!("M {:016x} {:.1}", mark.0, self.long);\n'),
])
