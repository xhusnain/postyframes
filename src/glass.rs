use super::{V3, add, cross, dot, mul, norm, sub};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

const DEEP: usize = 9;

pub struct Side {
    pub p: [V3; 3],
    pub n: [V3; 3],
    pub who: u32,
    pub solid: bool,
}

struct Node {
    lo: V3,
    hi: V3,
    from: u32,
    count: u32,
}

pub struct Panes {
    sides: Vec<Side>,
    nodes: Vec<Node>,
    pub tiny: f32,
    key: u64,
    flat: OnceLock<(Quads, Quads)>,
}

type Quads = Vec<[f32; 4]>;
type Once<T> = Mutex<Vec<(u64, Arc<OnceLock<T>>)>>;

static PANES: Once<Arc<Panes>> = Mutex::new(vec![]);
static FALLS: Once<Option<Arc<Fall>>> = Mutex::new(vec![]);

fn once<T: Clone>(all: &Once<T>, key: u64, make: impl FnOnce() -> T) -> T {
    let Ok(mut list) = all.lock() else { return make() };
    let at = list.iter().position(|k| k.0 == key);
    let had = at.map_or_else(|| (key, Arc::default()), |i| list.remove(i));
    list.truncate(11);
    list.insert(0, had.clone());
    drop(list);
    had.1.get_or_init(make).clone()
}

#[derive(Clone, Copy)]
pub struct Way {
    pub o: V3,
    pub d: V3,
    pub left: V3,
    pub gain: V3,
    pub kind: u32,
    pub solid: bool,
    pub full: bool,
}

impl Way {
    pub fn between(w: &[Way; 4], x: f32, y: f32) -> Way {
        let mix = |k: fn(&Way) -> V3| [0, 1, 2].map(|c| (k(&w[0])[c] * (1.0 - x) + k(&w[1])[c] * x) * (1.0 - y) + (k(&w[2])[c] * (1.0 - x) + k(&w[3])[c] * x) * y);
        Way { o: mix(|w| w.o), d: norm(mix(|w| w.d)), left: mix(|w| w.left), gain: mix(|w| w.gain), kind: w[0].kind, solid: w[0].solid, full: w[0].full }
    }

    pub fn close(w: &[Way; 4]) -> bool {
        w[1..].iter().all(|v| v.kind == w[0].kind && dot(v.d, w[0].d) > 0.985)
    }
}

#[derive(Clone, Copy)]
pub struct Seen {
    pub way: Way,
    pub spot: Option<(f32, f32)>,
    pub shine: V3,
    pub pass: f32,
}

impl Seen {
    pub fn between(s: &[Seen; 4], x: f32, y: f32) -> Option<(f32, f32, V3, V3)> {
        let [Some(a), Some(b), Some(c), Some(d)] = s.map(|v| v.spot) else { return None };
        let far = |p: (f32, f32)| (p.0 - a.0).abs() + (p.1 - a.1).abs();
        if far(b).max(far(c)).max(far(d)) > 30.0 || (a.0 + d.0 - b.0 - c.0).abs() + (a.1 + d.1 - b.1 - c.1).abs() > 5.0 {
            return None;
        }
        let w = [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y];
        let sum = |k: &dyn Fn(usize) -> f32| (0..4).map(|i| w[i] * k(i)).sum::<f32>();
        let spots = [a, b, c, d];
        Some((sum(&|i| spots[i].0), sum(&|i| spots[i].1), [0, 1, 2].map(|c| sum(&|i| s[i].way.left[c] * s[i].pass)), [0, 1, 2].map(|c| sum(&|i| s[i].shine[c] + s[i].way.gain[c] * s[i].pass))))
    }
}

pub struct Kind {
    pub bend: f32,
    pub tint: V3,
    pub thick: f32,
    pub cloud: f32,
}

#[derive(Clone, Copy)]
struct Inside {
    who: u32,
    bend: f32,
    tint: V3,
    thick: f32,
    cloud: f32,
    lit: V3,
}

impl Inside {
    fn drink(&self, left: &mut V3, gain: &mut V3, t: f32) {
        if self.cloud > 0.0 {
            let stays = (-t * self.cloud / self.thick).exp();
            *gain = [0, 1, 2].map(|c| gain[c] + left[c] * self.lit[c] * (1.0 - stays));
            *left = left.map(|v| v * stays);
        }
        *left = [0, 1, 2].map(|c| left[c] * self.tint[c].max(0.004).powf(t / self.thick));
    }
}

const SPOTS: [&[usize]; 5] = [&[], &[0], &[0, 3, 1, 2], &[0, 5, 7, 4, 2, 6, 1, 3, 8], &[1, 7, 8, 14, 3, 5, 10, 12, 0, 6, 9, 15, 2, 4, 11, 13]];

pub fn spots(ss: usize, covered: impl Fn(usize) -> bool) -> Vec<usize> {
    SPOTS[ss.min(4)].iter().copied().filter(|k| covered(*k)).take(RAYS).collect()
}

const RAYS: usize = 4;

pub fn differs(a: V3, b: V3) -> bool {
    (0..3).any(|c| (a[c] - b[c]).abs() > 0.03 + 0.06 * a[c].max(b[c]))
}

impl Panes {
    pub fn of(sides: Vec<Side>) -> Arc<Panes> {
        let mut told = std::hash::DefaultHasher::new();
        for s in &sides {
            let all: [u32; 20] = std::array::from_fn(|i| match i {
                0..9 => s.p[i / 3][i % 3].to_bits(),
                9..18 => s.n[i / 3 - 3][i % 3].to_bits(),
                18 => s.who,
                _ => s.solid as u32,
            });
            all.hash(&mut told);
        }
        let key = told.finish();
        once(&PANES, key, || Arc::new(Panes::new(sides, key)))
    }

    fn new(mut sides: Vec<Side>, key: u64) -> Panes {
        let mut nodes = vec![];
        let (lo, hi) = bounds(&sides);
        let size = sub(hi, lo);
        let tiny = size.iter().cloned().fold(0.0, f32::max) * 2e-5;
        apart(&mut sides, tiny);
        let (lo, hi) = bounds(&sides);
        let n = sides.len();
        nodes.push(Node { lo, hi, from: 0, count: n as u32 });
        let mut open = vec![0usize];
        while let Some(k) = open.pop() {
            let (from, count) = (nodes[k].from as usize, nodes[k].count as usize);
            if count <= 4 {
                continue;
            }
            let part = &mut sides[from..from + count];
            let half = halved(part);
            let (a, b) = (bounds(&part[..half]), bounds(&part[half..]));
            let at = nodes.len();
            nodes.push(Node { lo: a.0, hi: a.1, from: from as u32, count: half as u32 });
            nodes.push(Node { lo: b.0, hi: b.1, from: (from + half) as u32, count: (count - half) as u32 });
            (nodes[k].from, nodes[k].count) = (at as u32, 0);
            open.extend([at, at + 1]);
        }
        Panes { sides, nodes, tiny, key, flat: OnceLock::new() }
    }

    pub fn flat(&self) -> &(Quads, Quads) {
        self.flat.get_or_init(|| {
            let four = |v: V3, k: u32| [v[0], v[1], v[2], f32::from_bits(k)];
            let sides = self.sides.iter().flat_map(|s| [four(s.p[0], s.who), four(s.p[1], s.solid as u32), four(s.p[2], 0), four(s.n[0], 0), four(s.n[1], 0), four(s.n[2], 0)]).collect();
            let boxes = self.nodes.iter().flat_map(|n| [four(n.lo, n.from), four(n.hi, n.count)]).collect();
            (sides, boxes)
        })
    }

    #[inline]
    fn meet(&self, o: V3, d: V3, solids: bool) -> Option<(f32, usize, f32, f32)> {
        let inv = d.map(|v| 1.0 / if v.abs() < 1e-12 { 1e-12 } else { v });
        let enter = |n: &Node| {
            let (mut a, mut b) = (0.0f32, f32::MAX);
            for c in 0..3 {
                let (x, y) = ((n.lo[c] - o[c]) * inv[c], (n.hi[c] - o[c]) * inv[c]);
                a = a.max(x.min(y));
                b = b.min(x.max(y));
            }
            if a <= b { a } else { f32::MAX }
        };
        let mut best: Option<(f32, usize, f32, f32)> = None;
        let mut far = f32::MAX;
        let mut stack = [(0.0f32, 0u32); 48];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let (near, k) = stack[top];
            if near >= far {
                continue;
            }
            let n = &self.nodes[k as usize];
            if n.count == 0 {
                let (a, b) = (enter(&self.nodes[n.from as usize]), enter(&self.nodes[n.from as usize + 1]));
                let (near, late) = if a <= b { ((a, n.from), (b, n.from + 1)) } else { ((b, n.from + 1), (a, n.from)) };
                for (t, k) in [late, near] {
                    if t < far && top < 48 {
                        stack[top] = (t, k);
                        top += 1;
                    }
                }
                continue;
            }
            for k in n.from as usize..(n.from + n.count) as usize {
                if !solids && self.sides[k].solid {
                    continue;
                }
                let p = &self.sides[k].p;
                let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
                let q = cross(d, e2);
                let det = dot(e1, q);
                if det.abs() < 1e-14 {
                    continue;
                }
                let s = sub(o, p[0]);
                let u = dot(s, q) / det;
                if !(-1e-5..=1.00001).contains(&u) {
                    continue;
                }
                let r = cross(s, e1);
                let v = dot(d, r) / det;
                if v < -1e-5 || u + v > 1.00001 {
                    continue;
                }
                let t = dot(e2, r) / det;
                if t > self.tiny && t < far {
                    far = t;
                    best = Some((t, k, u, v));
                }
            }
        }
        best
    }

    pub fn through(&self, eye: V3, d: V3, kinds: &dyn Fn(u32) -> Kind, lit: &dyn Fn(V3, V3, u32) -> V3, glint: &dyn Fn(V3) -> V3, stop: &dyn Fn(V3, V3, f32) -> Option<f32>) -> Option<(Way, V3, V3, u32)> {
        let (mut o, mut d) = (eye, d);
        let mut inside = [Inside { who: u32::MAX, bend: 1.0, tint: [1.0; 3], thick: 1.0, cloud: 0.0, lit: [0.0; 3] }; 6];
        let mut depth = 0usize;
        let mut left = [1.0f32; 3];
        let mut gain = [0.0f32; 3];
        let mut full = false;
        let mut first = None;
        let mut kind = 17u32;
        let mut solid = false;
        for turn in 0..DEEP {
            let Some((t, k, u, v)) = self.meet(o, d, first.is_some()) else { break };
            if self.sides[k].solid {
                if depth > 0 {
                    inside[depth - 1].drink(&mut left, &mut gain, t);
                }
                o = add(o, mul(d, t));
                solid = true;
                kind = kind.wrapping_mul(31).wrapping_add(5);
                break;
            }
            if let Some(t) = if turn > 0 { stop(o, d, t) } else { None } {
                if depth > 0 {
                    inside[depth - 1].drink(&mut left, &mut gain, t);
                }
                o = add(o, mul(d, t * 0.98 - self.tiny));
                kind = kind.wrapping_mul(31).wrapping_add(3);
                break;
            }
            let s = &self.sides[k];
            let at = add(o, mul(d, t));
            if depth > 0 {
                inside[depth - 1].drink(&mut left, &mut gain, t);
                if left.iter().all(|v| *v < 0.01) {
                    (o, full) = (at, true);
                    kind = kind.wrapping_mul(31).wrapping_add(9);
                    break;
                }
            }
            let w = 1.0 - u - v;
            let mut n = norm([0, 1, 2].map(|c| s.n[0][c] * w + s.n[1][c] * u + s.n[2][c] * v));
            let mut face = norm(cross(sub(s.p[1], s.p[0]), sub(s.p[2], s.p[0])));
            if dot(face, n) < 0.0 {
                face = mul(face, -1.0);
            }
            let entering = dot(face, d) < 0.0;
            if first.is_none() {
                first = Some((at, if entering { n } else { mul(n, -1.0) }, s.who));
            }
            if entering != (dot(n, d) < 0.0) {
                n = norm(sub(n, mul(d, dot(n, d) * 1.02)));
            }
            let now = if depth > 0 { inside[depth - 1].bend } else { 1.0 };
            let place = (0..depth).rposition(|i| inside[i].who == s.who);
            let mut after = (inside, depth);
            if entering {
                if depth < 6 {
                    let g = kinds(s.who);
                    after.0[depth] = Inside { who: s.who, bend: g.bend, tint: if g.cloud > 0.0 { [1.0; 3] } else { g.tint }, thick: g.thick, cloud: g.cloud, lit: if g.cloud > 0.0 { lit(at, n, s.who) } else { [0.0; 3] } };
                    after.1 += 1;
                }
            } else if let Some(i) = place {
                (i..depth - 1).for_each(|j| after.0[j] = after.0[j + 1]);
                after.1 -= 1;
            }
            let next = if after.1 > 0 { after.0[after.1 - 1].bend } else { 1.0 };
            let n = if entering { n } else { mul(n, -1.0) };
            let e = now / next;
            let c = -dot(n, d);
            let k2 = 1.0 - e * e * (1.0 - c * c);
            if k2 < 0.0 {
                d = norm(add(d, mul(n, 2.0 * c)));
                left = left.map(|v| v * 0.96);
                kind = kind.wrapping_mul(31).wrapping_add(7 + s.who * 4);
            } else {
                let back = add(d, mul(n, 2.0 * c));
                d = norm(add(mul(d, e), mul(n, e * c - k2.sqrt())));
                (inside, depth) = after;
                kind = kind.wrapping_mul(31).wrapping_add(s.who * 4 + entering as u32);
                if turn > 0 && (now - next).abs() > 1e-4 {
                    let r = ((now - next) / (now + next)).powi(2);
                    let r = r + (1.0 - r) * (1.0 - c.min(1.0)).powi(5);
                    if r > 0.05 {
                        let seen = glint(back);
                        gain = [0, 1, 2].map(|i| gain[i] + left[i] * seen[i] * (r - 0.05) * 0.8);
                    }
                    left = left.map(|v| v * (1.0 - r * 0.6));
                }
            }
            o = add(at, mul(d, self.tiny * 2.0));
        }
        first.map(|(at, n, who)| (Way { o, d, left, gain, kind, solid, full }, at, n, who))
    }
}

const CELLS: usize = 64;
const BEAMS: usize = 112;

pub struct Fall {
    low: [f32; 2],
    wide: [f32; 2],
    pub flat: Quads,
}

impl Fall {
    pub fn of(panes: &Panes, sun: V3, ground: f32, kinds: &dyn Fn(u32) -> Kind) -> Option<Arc<Fall>> {
        if sun[1] < 0.12 {
            return None;
        }
        let mut told = std::hash::DefaultHasher::new();
        panes.key.hash(&mut told);
        let mut last = u32::MAX;
        for who in panes.sides.iter().filter(|s| !s.solid).map(|s| s.who) {
            if who != last {
                let k = kinds(who);
                (who, k.tint.map(f32::to_bits), [k.bend, k.cloud, k.thick].map(f32::to_bits)).hash(&mut told);
                last = who;
            }
        }
        (sun.map(f32::to_bits), ground.to_bits()).hash(&mut told);
        once(&FALLS, told.finish(), || Fall::new(panes, sun, ground, kinds).map(Arc::new))
    }

    fn new(panes: &Panes, sun: V3, ground: f32, kinds: &dyn Fn(u32) -> Kind) -> Option<Fall> {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in panes.sides.iter().filter(|s| !s.solid).flat_map(|s| s.p) {
            let far = (p[1] - ground).max(0.0) / sun[1];
            for (i, c) in [0, 2].into_iter().enumerate() {
                let v = p[c] - sun[c] * far;
                (lo[i], hi[i]) = (lo[i].min(v), hi[i].max(v));
            }
        }
        if lo[0] >= hi[0] || lo[1] >= hi[1] {
            return None;
        }
        let more = (hi[0] - lo[0]).max(hi[1] - lo[1]) * 0.14;
        let low = lo.map(|v| v - more);
        let wide = [0, 1].map(|i| hi[i] - lo[i] + more * 2.0);
        let mut map = vec![[0.0f32; 4]; CELLS * CELLS];
        let share = (CELLS as f32 / BEAMS as f32).powi(2);
        let mut put = |x: f32, z: f32, c: V3| {
            let (u, v) = ((x - low[0]) / wide[0] * CELLS as f32 - 0.5, (z - low[1]) / wide[1] * CELLS as f32 - 0.5);
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (a, b) = (u.floor() + i as f32, v.floor() + j as f32);
                if a >= 0.0 && b >= 0.0 && a < CELLS as f32 && b < CELLS as f32 {
                    let k = (1.0 - (u - a).abs()) * (1.0 - (v - b).abs()) * share;
                    let to = &mut map[b as usize * CELLS + a as usize];
                    (0..3).for_each(|n| to[n] += c[n] * k);
                }
            }
        };
        let far = 1e-3 + panes.nodes[0].hi[1].max(ground) - ground;
        let way = mul(sun, -1.0);
        for j in 0..BEAMS {
            for i in 0..BEAMS {
                let (x, z) = (low[0] + wide[0] * (i as f32 + 0.5) / BEAMS as f32, low[1] + wide[1] * (j as f32 + 0.5) / BEAMS as f32);
                let from = add([x, ground, z], mul(sun, far * 1.05 / sun[1]));
                let Some((out, _, _, who)) = panes.through(from, way, kinds, &|_, _, _| [0.0; 3], &|_| [0.0; 3], &|_, _, _| None) else { continue };
                put(x, z, [-1.0; 3]);
                if out.solid {
                    continue;
                }
                let t = (ground - out.o[1]) / out.d[1];
                if out.full {
                    put(x, z, kinds(who).tint.map(|v| v * 0.2));
                } else if out.d[1] < -0.05 {
                    let t = t.max(0.0);
                    put(out.o[0] + out.d[0] * t, out.o[2] + out.d[2] * t, out.left.map(|v| v * 0.92));
                }
            }
        }
        for _ in 0..3 {
            for one in [1, CELLS] {
                let had = map.clone();
                for k in 0..CELLS * CELLS {
                    let at = k / one % CELLS;
                    let (a, b) = (if at > 0 { had[k - one] } else { [0.0; 4] }, if at + 1 < CELLS { had[k + one] } else { [0.0; 4] });
                    map[k] = [0, 1, 2, 3].map(|c| had[k][c] * 0.5 + (a[c] + b[c]) * 0.25);
                }
            }
        }
        map.insert(0, [low[0], low[1], wide[0], wide[1]]);
        Some(Fall { low, wide, flat: map })
    }

    pub fn at(&self, x: f32, z: f32) -> V3 {
        let (u, v) = ((x - self.low[0]) / self.wide[0] * CELLS as f32 - 0.5, (z - self.low[1]) / self.wide[1] * CELLS as f32 - 0.5);
        if u <= -1.0 || v <= -1.0 || u >= CELLS as f32 || v >= CELLS as f32 {
            return [0.0; 3];
        }
        let mut sum = [0.0; 3];
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (a, b) = (u.floor() + i as f32, v.floor() + j as f32);
            if a >= 0.0 && b >= 0.0 && a < CELLS as f32 && b < CELLS as f32 {
                let k = (1.0 - (u - a).abs()) * (1.0 - (v - b).abs());
                let c = self.flat[1 + b as usize * CELLS + a as usize];
                sum = [0, 1, 2].map(|n| sum[n] + c[n] * k);
            }
        }
        sum
    }
}

fn halved(part: &mut [Side]) -> usize {
    const BINS: usize = 12;
    let mid = |s: &Side, c: usize| s.p[0][c] + s.p[1][c] + s.p[2][c];
    let ends = [0, 1, 2].map(|c| part.iter().map(|s| mid(s, c)).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v))));
    let bin = |s: &Side, c: usize| (((mid(s, c) - ends[c].0) / (ends[c].1 - ends[c].0) * BINS as f32) as usize).min(BINS - 1);
    let none = ([f32::MAX; 3], [f32::MIN; 3], 0usize);
    let both = |a: (V3, V3, usize), b: (V3, V3, usize)| ([0, 1, 2].map(|c| a.0[c].min(b.0[c])), [0, 1, 2].map(|c| a.1[c].max(b.1[c])), a.2 + b.2);
    let cost = |b: &(V3, V3, usize)| {
        let d = sub(b.1, b.0);
        (d[0] * d[1] + d[1] * d[2] + d[2] * d[0]) * b.2 as f32
    };
    let mut best = (f32::MAX, 0, 0);
    for c in (0..3).filter(|c| ends[*c].1 > ends[*c].0) {
        let mut bins = [none; BINS];
        for s in part.iter() {
            let (lo, hi) = bounds(std::slice::from_ref(s));
            let to = &mut bins[bin(s, c)];
            *to = both(*to, (lo, hi, 1));
        }
        let mut after = [none; BINS];
        (0..BINS - 1).rev().for_each(|k| after[k] = both(after[k + 1], bins[k + 1]));
        let mut before = none;
        for k in 0..BINS - 1 {
            before = both(before, bins[k]);
            if before.2 > 0 && after[k].2 > 0 {
                let sum = cost(&before) + cost(&after[k]);
                if sum < best.0 {
                    best = (sum, c, k);
                }
            }
        }
    }
    if best.0 == f32::MAX {
        return part.len() / 2;
    }
    let mut left = 0;
    for i in 0..part.len() {
        if bin(&part[i], best.1) <= best.2 {
            part.swap(i, left);
            left += 1;
        }
    }
    left
}

fn apart(sides: &mut [Side], tiny: f32) {
    let mut bodies: Vec<(u32, V3, V3)> = vec![];
    for s in sides.iter() {
        let (lo, hi) = bounds(std::slice::from_ref(s));
        match bodies.iter_mut().rev().find(|b| b.0 == s.who) {
            Some(b) => (b.1, b.2) = ([0, 1, 2].map(|c| b.1[c].min(lo[c])), [0, 1, 2].map(|c| b.2[c].max(hi[c]))),
            None => bodies.push((s.who, lo, hi)),
        }
    }
    let near = |a: &(u32, V3, V3), b: &(u32, V3, V3)| (0..3).all(|c| a.1[c] <= b.2[c] + tiny * 4.0 && b.1[c] <= a.2[c] + tiny * 4.0);
    let wide: HashMap<u32, f32> = bodies.iter().enumerate().filter(|(i, a)| bodies.iter().enumerate().any(|(j, b)| j != *i && near(a, b))).map(|(i, a)| (a.0, tiny * (2.0 + 4.0 * (i % 8) as f32))).collect();
    if wide.is_empty() {
        return;
    }
    let key = |who: u32, p: V3| (who, p.map(|v| (v / tiny.max(1e-9)).round() as i64));
    let mut ways: HashMap<(u32, [i64; 3]), Vec<V3>> = HashMap::new();
    for s in sides.iter().filter(|s| wide.contains_key(&s.who)) {
        let face = cross(sub(s.p[1], s.p[0]), sub(s.p[2], s.p[0]));
        if dot(face, face) <= 0.0 {
            continue;
        }
        let face = norm(if dot(face, add(s.n[0], add(s.n[1], s.n[2]))) < 0.0 { mul(face, -1.0) } else { face });
        for p in s.p {
            let list = ways.entry(key(s.who, p)).or_default();
            if list.iter().all(|n| dot(*n, face) < 0.7) {
                list.push(face);
            }
        }
    }
    for s in sides.iter_mut() {
        let Some(far) = wide.get(&s.who) else { continue };
        for p in s.p.iter_mut() {
            let way = ways.get(&key(s.who, *p)).map_or([0.0; 3], |l| l.iter().fold([0.0; 3], |a, n| add(a, *n)));
            *p = add(*p, mul(way, *far));
        }
    }
}

fn bounds(s: &[Side]) -> (V3, V3) {
    s.iter().flat_map(|s| s.p).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|c| lo[c].min(p[c])), [0, 1, 2].map(|c| hi[c].max(p[c]))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(x: f32) -> Arc<Panes> {
        let corner = |k: usize| [x + (k & 1) as f32, 0.1 + (k >> 1 & 1) as f32, (k >> 2 & 1) as f32];
        let faces = [([0, 2, 6, 4], [-1.0, 0.0, 0.0]), ([1, 3, 7, 5], [1.0, 0.0, 0.0]), ([0, 1, 5, 4], [0.0, -1.0, 0.0]), ([2, 3, 7, 6], [0.0, 1.0, 0.0]), ([0, 1, 3, 2], [0.0, 0.0, -1.0]), ([4, 5, 7, 6], [0.0, 0.0, 1.0])];
        Panes::of(faces.iter().flat_map(|(q, n)| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]].map(|t| Side { p: t.map(corner), n: [*n; 3], who: 0, solid: false })).collect())
    }

    #[test]
    fn light_under_glass_is_kept_only_while_glass_and_light_stay_the_same() {
        let kind = |tint: V3| move |_: u32| Kind { bend: 1.5, tint, thick: 0.6, cloud: 0.0 };
        let (clear, green) = (kind([1.0; 3]), kind([0.2, 0.9, 0.3]));
        let sun = norm([0.4, 1.0, 0.1]);
        let first = Fall::of(&block(0.0), sun, 0.0, &clear).unwrap();
        assert!(Arc::ptr_eq(&block(0.0), &block(0.0)));
        assert!(Arc::ptr_eq(&first, &Fall::of(&block(0.0), sun, 0.0, &clear).unwrap()));
        let others = [
            ("the glass moved", Fall::of(&block(0.5), sun, 0.0, &clear)),
            ("the light turned", Fall::of(&block(0.0), norm([-0.4, 1.0, 0.1]), 0.0, &clear)),
            ("the table sank", Fall::of(&block(0.0), sun, -0.5, &clear)),
            ("the glass is green", Fall::of(&block(0.0), sun, 0.0, &green)),
        ];
        for (why, other) in others {
            assert!(first.flat != other.unwrap().flat, "{why}");
        }
        let made = std::sync::atomic::AtomicUsize::new(0);
        let all: Once<usize> = Mutex::new(vec![]);
        std::thread::scope(|s| (0..8).for_each(|_| {
            s.spawn(|| once(&all, 7, || {
                std::thread::sleep(std::time::Duration::from_millis(30));
                made.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            }));
        }));
        assert_eq!(made.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
