import re,sys
root=sys.argv[1]
def edit(path, names):
    p=root+'/'+path; s=open(p).read()
    for n in names:
        m=re.search(r'^([ \t]*)(pub(\(\w+\))? )?fn %s\b[^\n]*\{\n'%n, s, re.M)
        if not m:
            print('MISSING',path,n); continue
        s=s[:m.end()]+m.group(1)+'    let _z = crate::film::Z("%s:%s", std::time::Instant::now());\n'%(path.split('/')[-1][:-3],n)+s[m.end():]
    open(p,'w').write(s)
edit('src/alive.rs',['solid','one_ground','legible','state','quarters','covered','opening','drawn','behind','swings','start'])
edit('src/lens.rs',['read'])
edit('src/film.rs',['read','build'])
edit('src/draw.rs',['shot','measured'])
edit('src/expect.rs',['answers'])
edit('src/clear.rs',['mend','broad','close_up','firm'])
edit('src/plot.rs',['settle','renew'])
edit('src/loft.rs',['seen_at_rest','prove','freed','blocked','begun','steady','clocked','placed'])
edit('src/walkon.rs',['enter'])
edit('src/world.rs',['made','spots'])
edit('src/script.rs',['expand'])
p=root+'/src/film.rs'; s=open(p).read()
s+='''
thread_local! { static UP: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) }; }

pub struct Y(pub &'static str, pub std::time::Instant);

#[allow(non_snake_case)]
pub fn Z(name: &'static str, from: std::time::Instant) -> Y {
    UP.with(|u| u.borrow_mut().push(name));
    Y(name, from)
}

impl Drop for Y {
    fn drop(&mut self) {
        let up = UP.with(|u| { let mut u = u.borrow_mut(); u.pop(); u.join(">") });
        eprintln!("T {} {} {}", self.0, self.1.elapsed().as_micros(), up);
    }
}
'''
a=s.index('fn read(src: &str, path: &Path)')
b=s.index('\n',a)+1
s=s[:b]+'    eprintln!("R {:016x}", hash(src.as_bytes()));\n'+s[b:]
open(p,'w').write(s)

p=root+'/src/physics.rs'; s=open(p).read()
def put(a,b):
    global s
    if a not in s: print('MISSING',a)
    s=s.replace(a,b,1)
put('        bodies::ruled(all, &self.planes, self.s.gravity, long, self.s.flat, rules)\n','        let shape: Vec<(usize, usize, bool)> = all.iter().filter(|b| !b.fixed).map(|b| (b.parts.len(), b.parts.iter().map(|p| match p { crate::bodies::Part::Hull(h) => h.pts.len(), _ => 1 }).sum(), b.drive.is_some())).collect();\n        let (z, n) = (std::time::Instant::now(), all.len());\n        let out = bodies::ruled(all, &self.planes, self.s.gravity, long, self.s.flat, rules);\n        eprintln!("S {long:.1} {} {n} {shape:?} {}", z.elapsed().as_micros(), pushed);\n        out\n')
put('        let stands = goal.what == "stands";\n','        let stands = goal.what == "stands";\n        eprintln!("G {} {} {:.1}", goal.what, goal.to, self.long);\n')
put('        let mark = self.mark();\n','        let mark = self.mark();\n        eprintln!("M {:016x} {:.1}", mark.0, self.long);\n')
open(p,'w').write(s)
