import re
def put(path, pairs):
    s = open(path).read()
    for a, b in pairs:
        assert a in s, (path, a)
        s = s.replace(a, b, 1)
    open(path, 'w').write(s)
put('src/bodies.rs', [
 ('pub struct Endless;', 'thread_local! { pub static SAW: std::cell::Cell<[u64; 6]> = const { std::cell::Cell::new([0; 6]) }; }\npub fn saw(k: usize, n: u64) { let mut s = SAW.get(); s[k] += n; SAW.set(s); }\npub struct Endless;'),
 ('        if sep > near {\n            return None;', '        if sep > near {\n            saw(0, 1);\n            return None;'),
 ('            if g > near {\n                return None;', '            if g > near {\n                saw(1, 1);\n                return None;'),
 ('        spend(tried);', '        spend(tried);\n        saw(2, tried as u64);\n        saw(3, 1);\n        saw(4, found.len() as u64);\n        saw(5, (0..real).filter(|i| live(&all, *i)).count() as u64);'),
])
put('src/physics.rs', [
 ('        bodies::ruled(all, &self.planes, self.s.gravity, long, self.s.flat, rules)\n', '''        let shape: Vec<(String, usize, usize)> = all.iter().zip(&self.s.items).filter(|b| !b.0.fixed).map(|(b, i)| (i.ask.name(), b.parts.len(), b.parts.iter().map(|p| match p { Part::Hull(h) => h.pts.len(), _ => 1 }).sum())).collect();
        let (still, walls) = (all.iter().filter(|b| b.fixed).count(), all.iter().filter(|b| b.fixed).map(|b| b.parts.len()).sum::<usize>());
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        format!("{all:?} {long}").hash(&mut h);
        bodies::SAW.set([0; 6]);
        let z = std::time::Instant::now();
        let out = bodies::ruled(all, &self.planes, self.s.gravity, long, self.s.flat, rules);
        eprintln!("S {:016x} {long:.2}s ms {} still {still} walls {walls} saw {:?} {shape:?}", h.finish(), z.elapsed().as_millis(), bodies::SAW.get());
        out
'''),
 ('        let mark = self.mark();\n', '        let mark = self.mark();\n        eprintln!("M {:016x} {:.1}", mark.0, self.long);\n'),
])
