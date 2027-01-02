use super::{V3, World, cross, dot, sub};
use std::collections::BTreeMap;

const PACE: f64 = 0.5;
const MANY: usize = 900;
const TOUCH: f32 = 0.08;
const REACH: f32 = 0.35;

pub struct Apart {
    pub who: String,
    pub from_what: String,
    pub gap: f32,
    pub way: V3,
    pub from: f64,
    pub to: f64,
    pub seen: f32,
}

type Bounds = (V3, V3);

fn size(b: &Bounds) -> f32 {
    (0..3).map(|c| b.1[c] - b.0[c]).fold(0.0, f32::max)
}

fn room(a: &Bounds, b: &Bounds) -> f32 {
    (0..3).map(|c| (b.0[c] - a.1[c]).max(a.0[c] - b.1[c]).max(0.0).powi(2)).sum::<f32>().sqrt()
}

fn join(a: Bounds, b: &Bounds) -> Bounds {
    ([0, 1, 2].map(|c| a.0[c].min(b.0[c])), [0, 1, 2].map(|c| a.1[c].max(b.1[c])))
}

fn held(p: &[V3; 3]) -> Bounds {
    ([0, 1, 2].map(|c| p[0][c].min(p[1][c]).min(p[2][c])), [0, 1, 2].map(|c| p[0][c].max(p[1][c]).max(p[2][c])))
}

fn closest(p: V3, [a, b, c]: &[V3; 3]) -> V3 {
    let (ab, ac, ap) = (sub(*b, *a), sub(*c, *a), sub(p, *a));
    let along = |from: V3, way: V3, u: f32| [0, 1, 2].map(|i| from[i] + way[i] * u);
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return *a;
    }
    let bp = sub(p, *b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return *b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return along(*a, ab, d1 / (d1 - d3).max(1e-12));
    }
    let cp = sub(p, *c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return *c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return along(*a, ac, d2 / (d2 - d6).max(1e-12));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return along(*b, sub(*c, *b), (d4 - d3) / (d4 - d3 + d5 - d6).max(1e-12));
    }
    let all = (va + vb + vc).max(1e-12);
    [0, 1, 2].map(|i| a[i] + ab[i] * vb / all + ac[i] * vc / all)
}

fn pierces(a: V3, b: V3, q: &[V3; 3]) -> bool {
    let (d, e1, e2) = (sub(b, a), sub(q[1], q[0]), sub(q[2], q[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 {
        return false;
    }
    let s = sub(a, q[0]);
    let u = dot(s, p) / det;
    let w = cross(s, e1);
    let (v, t) = (dot(d, w) / det, dot(e2, w) / det);
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
}

fn bridge(a: V3, b: V3, c: V3, d: V3) -> V3 {
    let (u, v, w) = (sub(b, a), sub(d, c), sub(a, c));
    let (uu, vv, uv, uw, vw) = (dot(u, u), dot(v, v), dot(u, v), dot(u, w), dot(v, w));
    let part = |top: f32, low: f32| if low > 1e-12 { (top / low).clamp(0.0, 1.0) } else { 0.0 };
    let first = part(uv * vw - vv * uw, uu * vv - uv * uv);
    let t = part(uv * first + vw, vv);
    let s = part(uv * t - uw, uu);
    [0, 1, 2].map(|i| c[i] + v[i] * t - a[i] - u[i] * s)
}

fn between(a: &[[V3; 3]], b: &[[V3; 3]], limit: f32) -> Option<(f32, V3)> {
    let mut best: Option<(f32, V3)> = None;
    let mut least = limit * limit;
    for (from, to, sign) in [(a, b, 1.0), (b, a, -1.0)] {
        let boxes: Vec<Bounds> = to.iter().map(held).collect();
        let Some(all) = boxes.iter().copied().reduce(|x, y| join(x, &y)) else { return None };
        for tri in from.iter().filter(|t| room(&held(t), &all) < limit) {
            for (x, y) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                let edge = held(&[x, y, y]);
                for (q, bound) in to.iter().zip(&boxes) {
                    let off = room(&edge, bound);
                    if off * off >= least {
                        continue;
                    }
                    if off == 0.0 && pierces(x, y, q) {
                        return Some((0.0, [0.0; 3]));
                    }
                    let ways = [sub(closest(x, q), x), bridge(x, y, q[0], q[1]), bridge(x, y, q[1], q[2]), bridge(x, y, q[2], q[0])];
                    for d in ways {
                        if dot(d, d) < least {
                            least = dot(d, d);
                            best = Some((least.sqrt(), d.map(|v| v * sign)));
                        }
                    }
                }
            }
        }
    }
    best
}

fn root(up: &mut [usize], mut i: usize) -> usize {
    while up[i] != i {
        up[i] = up[up[i]];
        i = up[i];
    }
    i
}

struct Lone {
    who: Vec<usize>,
    near: Vec<usize>,
    gap: f32,
    way: V3,
    seen: f32,
}

impl World {
    fn lone(&self, t: f64) -> Vec<Lone> {
        let (at, fades) = (self.at_all(t), self.fades(t));
        let mut of: BTreeMap<usize, usize> = BTreeMap::new();
        let mut parts: Vec<(Vec<usize>, Bounds, bool)> = vec![];
        for (k, th) in self.things.iter().enumerate() {
            let clear = !th.mesh.mats.is_empty() && th.mesh.mats.iter().all(|m| m.alpha < 0.5) && th.glass.is_none();
            if fades[k] < 0.5 || clear || th.emit.is_some() || th.flame.is_some() || th.soft || th.letters.is_some() || th.kind == "text" || th.leafy {
                continue;
            }
            let Some(b) = self.corners(k, t, &at).iter().map(|p| (*p, *p)).reduce(|a, b| join(a, &b)).filter(|b| size(b) > 1e-4) else { continue };
            let firm = th.ground || th.endless || th.sea.is_some() || th.inside.iter().any(|g| self.groups[*g].scenery) || matches!(th.kind, "hills" | "stones" | "mountain");
            let whole = th.inside.iter().copied().find(|g| self.groups[*g].thing.is_some());
            match whole.and_then(|g| of.get(&g).copied()) {
                Some(i) => {
                    parts[i].0.push(k);
                    parts[i].1 = join(parts[i].1, &b);
                    parts[i].2 |= firm;
                }
                None => {
                    if let Some(g) = whole {
                        of.insert(g, parts.len());
                    }
                    parts.push((vec![k], b, firm));
                }
            }
        }
        if parts.len() < 2 || parts.len() > MANY {
            return vec![];
        }
        let pick: Vec<bool> = { let mut p = vec![false; self.things.len()]; parts.iter().flat_map(|x| &x.0).for_each(|k| p[*k] = true); p };
        let mut part = vec![usize::MAX; self.things.len()];
        parts.iter().enumerate().for_each(|(i, x)| x.0.iter().for_each(|k| part[*k] = i));
        let mut walls: Vec<Vec<[V3; 3]>> = vec![vec![]; parts.len()];
        self.set_of(t, false, Some(&pick)).iter().filter(|l| part[l.who] != usize::MAX).for_each(|l| walls[part[l.who]].push(l.p));
        let within = |a: &Bounds, b: &Bounds| (0..3).all(|c| { let m = (a.0[c] + a.1[c]) / 2.0; m >= b.0[c] && m <= b.1[c] });
        let mut up: Vec<usize> = (0..parts.len()).collect();
        let mut near: Vec<(usize, usize, f32, V3)> = vec![];
        for i in 0..parts.len() {
            for j in i + 1..parts.len() {
                let (a, b) = (&parts[i], &parts[j]);
                let small = size(&a.1).min(size(&b.1));
                let reach = small * REACH;
                if room(&a.1, &b.1) > reach || a.2 && b.2 || root(&mut up, i) == root(&mut up, j) {
                    continue;
                }
                let tied = !a.2 && !b.2 && (within(&a.1, &b.1) || within(&b.1, &a.1)) || walls[i].is_empty() || walls[j].is_empty();
                let found = if tied { Some((0.0, [0.0; 3])) } else { between(&walls[i], &walls[j], reach) };
                let Some((gap, way)) = found else { continue };
                if gap <= small * TOUCH {
                    let (x, y) = (root(&mut up, i), root(&mut up, j));
                    up[x] = y;
                } else {
                    near.push((i, j, gap, way));
                }
            }
        }
        let mut sets: BTreeMap<usize, (Vec<usize>, Bounds, bool)> = BTreeMap::new();
        for (i, p) in parts.iter().enumerate() {
            let r = root(&mut up, i);
            let e = sets.entry(r).or_insert((vec![], p.1, false));
            e.0.extend(&p.0);
            e.1 = join(e.1, &p.1);
            e.2 |= p.2;
        }
        let view = self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, &Default::default());
        let mut out: BTreeMap<usize, Lone> = BTreeMap::new();
        for (i, j, gap, way) in near {
            let (a, b) = (root(&mut up, i), root(&mut up, j));
            if a == b {
                continue;
            }
            let (a, b, way) = if size(&sets[&a].1) <= size(&sets[&b].1) { (a, b, way) } else { (b, a, way.map(|v| -v)) };
            let (small, large) = (&sets[&a], &sets[&b]);
            let other = if b == root(&mut up, j) { j } else { i };
            if parts[other].2 {
                continue;
            }
            if small.2 || size(&large.1) < size(&small.1) * 1.3 || gap > size(&small.1) * REACH || out.get(&a).is_some_and(|l| l.gap <= gap) {
                continue;
            }
            let corners: Vec<V3> = small.0.iter().flat_map(|k| self.corners(*k, t, &at)).collect();
            let seen = World::frame_of(&view, &corners).filter(|f| super::keep::meets(&f.0, &[0.0, 0.0, 1.0, 1.0])).map_or(0.0, |f| (f.0[2] - f.0[0]).max(f.0[3] - f.0[1])) * gap / size(&small.1);
            out.insert(a, Lone { who: small.0.clone(), near: parts[other].0.clone(), gap, way, seen });
        }
        out.into_values().collect()
    }

    pub fn strewn(&self, long: f64) -> Vec<Apart> {
        if self.things.len() > MANY * 3 {
            return vec![];
        }
        let times: Vec<f64> = (0..(long / PACE).ceil() as usize).map(|k| k as f64 * PACE + 0.02).filter(|t| *t < long).take(40).collect();
        let all: Vec<Vec<Lone>> = times.iter().map(|t| self.lone(*t)).collect();
        let mut open: Vec<(usize, usize, &Lone, f32)> = vec![];
        let mut out: Vec<(usize, usize, &Lone, f32)> = vec![];
        for (i, now) in all.iter().enumerate() {
            let (mut next, mut gone) = (vec![], vec![]);
            for (x, y, l, seen) in open.drain(..) {
                let same = |m: &&Lone| m.who == l.who && m.near == l.near && (m.gap - l.gap).abs() < l.gap * 0.12;
                match now.iter().find(same) {
                    Some(m) => next.push((x, i, l, seen.max(m.seen))),
                    None => gone.push((x, y, l, seen)),
                }
            }
            let known: Vec<&Vec<usize>> = next.iter().map(|n: &(usize, usize, &Lone, f32)| &n.2.who).collect();
            let fresh: Vec<&Lone> = now.iter().filter(|l| !known.contains(&&l.who)).collect();
            next.extend(fresh.into_iter().map(|l| (i, i, l, l.seen)));
            out.extend(gone);
            open = next;
        }
        out.extend(open);
        let mut out: Vec<Apart> = out.into_iter().filter(|r| r.1 - r.0 >= 2 && r.3 > 0.006).map(|(x, y, l, seen)| Apart { who: self.told(&l.who[..1], false), from_what: self.told(&l.near[..1], false), gap: l.gap, way: l.way, from: times[x] - 0.02, to: (times[y] - 0.02 + PACE).min(long), seen }).collect();
        out.sort_by(|a, b| b.seen.total_cmp(&a.seen));
        out
    }
}
