use super::{Pose, V3, World, cross, dot, sub};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const PACE: f64 = 0.8;
const MANY: usize = 900;
const TOUCH: f32 = 0.08;
const REACH: f32 = 0.35;
const SLACK: f32 = 1e-4;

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

fn between(p: &[V3; 3], q: &[V3; 3], best: &mut Option<(f32, V3)>, least: &mut f32) {
    const SIDES: [(usize, usize); 3] = [(0, 1), (1, 2), (2, 0)];
    let mut keep = |d: V3| {
        let far = dot(d, d).sqrt();
        if far < *least {
            *least = far;
            *best = Some((far, d));
        }
    };
    if SIDES.iter().any(|(x, y)| pierces(p[*x], p[*y], q) || pierces(q[*x], q[*y], p)) {
        keep([0.0; 3]);
        return;
    }
    p.iter().for_each(|v| keep(sub(closest(*v, q), *v)));
    q.iter().for_each(|v| keep(sub(*v, closest(*v, p))));
    SIDES.iter().for_each(|(a, b)| SIDES.iter().for_each(|(c, d)| keep(bridge(p[*a], p[*b], q[*c], q[*d]))));
}

struct Hive {
    faces: Vec<[V3; 3]>,
    boxes: Vec<Bounds>,
    cells: Vec<(Bounds, usize, usize, Option<(usize, usize)>)>,
}

impl Hive {
    fn new(faces: Vec<[V3; 3]>) -> Hive {
        let mut h = Hive { cells: Vec::with_capacity(faces.len()), boxes: vec![], faces };
        if !h.faces.is_empty() {
            h.split(0, h.faces.len());
        }
        h.boxes = h.faces.iter().map(held).collect();
        h
    }

    fn split(&mut self, from: usize, to: usize) -> usize {
        let Some(all) = self.faces[from..to].iter().map(held).reduce(|a, b| join(a, &b)) else { return 0 };
        let me = self.cells.len();
        self.cells.push((all, from, to, None));
        if to - from > 4 {
            let axis = (0..3).max_by(|a, b| (all.1[*a] - all.0[*a]).total_cmp(&(all.1[*b] - all.0[*b]))).unwrap_or(0);
            let middle = |f: &[V3; 3]| f[0][axis] + f[1][axis] + f[2][axis];
            let half = (to - from) / 2;
            self.faces[from..to].select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
            let (a, b) = (self.split(from, from + half), self.split(from + half, to));
            self.cells[me].3 = Some((a, b));
        }
        me
    }

    fn gap(&self, other: &Hive, limit: f32, enough: f32) -> Option<(f32, V3)> {
        let (mut best, mut least) = (None, limit);
        self.walk(other, &mut least, |i, j, least| {
            self.pairs(other, i, j, &mut best, least);
            *least <= enough
        });
        best
    }

    fn touches(&self, other: &Hive, enough: f32) -> bool {
        let (mut best, mut least) = (None, enough.next_up());
        self.walk(other, &mut least, |i, j, least| {
            self.pairs(other, i, j, &mut best, least);
            *least <= enough
        })
    }

    fn pairs(&self, other: &Hive, i: usize, j: usize, best: &mut Option<(f32, V3)>, least: &mut f32) {
        let (a, b) = (&self.cells[i], &other.cells[j]);
        for (p, held) in self.faces[a.1..a.2].iter().zip(&self.boxes[a.1..a.2]) {
            if room(held, &b.0) > *least + SLACK {
                continue;
            }
            for (q, its) in other.faces[b.1..b.2].iter().zip(&other.boxes[b.1..b.2]) {
                if room(held, its) <= *least + SLACK {
                    between(p, q, best, least);
                }
            }
        }
    }

    fn walk(&self, other: &Hive, least: &mut f32, mut leaves: impl FnMut(usize, usize, &mut f32) -> bool) -> bool {
        if self.cells.is_empty() || other.cells.is_empty() {
            return false;
        }
        let mut open = vec![(room(&self.cells[0].0, &other.cells[0].0), 0, 0)];
        while let Some((off, i, j)) = open.pop() {
            if off >= *least {
                continue;
            }
            let (a, b) = (&self.cells[i], &other.cells[j]);
            let pairs = match (a.3, b.3) {
                (None, None) => {
                    if leaves(i, j, least) {
                        return true;
                    }
                    continue;
                }
                (Some((x, y)), other) if other.is_none() || size(&a.0) >= size(&b.0) => [(x, j), (y, j)],
                (_, Some((x, y))) => [(i, x), (i, y)],
                (Some((x, y)), None) => [(x, j), (y, j)],
            };
            let mut next = pairs.map(|(i, j)| (room(&self.cells[i].0, &other.cells[j].0), i, j));
            next.sort_by(|a, b| b.0.total_cmp(&a.0));
            open.extend(next);
        }
        false
    }
}

#[derive(Default)]
struct Kept {
    hives: HashMap<Vec<usize>, (Option<Vec<u32>>, usize, Option<Hive>)>,
    pairs: HashMap<(usize, usize, u32), Option<(f32, V3)>>,
    made: usize,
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
    fn stamp(&self, who: &[usize], t: f64, at: &[Pose]) -> Option<Vec<u32>> {
        if self.busy() || !self.melts.is_empty() || !self.heats.is_empty() || !self.presses.is_empty() {
            return None;
        }
        let mut out = vec![];
        for k in who {
            let th = &self.things[*k];
            let shifts = th.emit.is_some() || th.flame.is_some() || th.jets.is_some() || th.flow.is_some() || th.rig.is_some() || th.wave.is_some() || th.sea.is_some() || th.sway.is_some() || th.bend.is_some()
                || th.weave.as_ref().is_some_and(|w| w.spun.is_some()) || th.palm.as_ref().is_some_and(|p| p.moves()) || th.limb.as_ref().is_some_and(|l| l.moves());
            if shifts {
                return None;
            }
            let size = th.size.as_ref().into_iter().flatten();
            out.extend(th.pos.iter().chain(&th.turn).chain(&th.scale).chain(size).map(|v| v.at(t).to_bits()));
            out.extend(th.inside.iter().flat_map(|g| at[*g].0).flatten().map(f32::to_bits));
        }
        Some(out)
    }

    fn lone(&self, t: f64, kept: &mut Kept) -> Vec<Lone> {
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
        let within = |a: &Bounds, b: &Bounds| (0..3).all(|c| { let m = (a.0[c] + a.1[c]) / 2.0; m >= b.0[c] && m <= b.1[c] });
        let mut up: Vec<usize> = (0..parts.len()).collect();
        let mut close: Vec<(f32, usize, usize)> = vec![];
        for i in 0..parts.len() {
            for j in i + 1..parts.len() {
                let (a, b) = (&parts[i], &parts[j]);
                let (small, off) = (size(&a.1).min(size(&b.1)), room(&a.1, &b.1));
                if off > small * REACH || a.2 && b.2 {
                    continue;
                }
                if !a.2 && !b.2 && (within(&a.1, &b.1) || within(&b.1, &a.1)) {
                    let (x, y) = (root(&mut up, i), root(&mut up, j));
                    up[x] = y;
                } else {
                    close.push((off / small, i, j));
                }
            }
        }
        close.retain(|c| root(&mut up, c.1) != root(&mut up, c.2));
        close.sort_by(|a, b| a.0.total_cmp(&b.0));
        let picked: BTreeSet<usize> = close.iter().flat_map(|c| [c.1, c.2]).collect();
        let fresh: Vec<(usize, Option<Vec<u32>>)> = picked.into_iter().map(|i| (i, self.stamp(&parts[i].0, t, &at))).filter(|(i, now)| now.is_none() || kept.hives.get(&parts[*i].0).is_none_or(|h| h.0 != *now)).collect();
        let mut part = vec![usize::MAX; self.things.len()];
        fresh.iter().for_each(|(i, _)| parts[*i].0.iter().for_each(|k| part[*k] = *i));
        let pick: Vec<bool> = part.iter().map(|i| *i != usize::MAX).collect();
        let mut walls: BTreeMap<usize, Vec<[V3; 3]>> = BTreeMap::new();
        if !fresh.is_empty() {
            self.set_of(t, false, Some(&pick)).iter().filter(|l| pick[l.who]).for_each(|l| walls.entry(part[l.who]).or_default().push(l.p));
        }
        let built: Vec<(usize, Option<Vec<u32>>, Option<Vec<[V3; 3]>>)> = fresh.into_iter().map(|(i, now)| (i, now, walls.remove(&i))).collect();
        let built: Vec<(usize, Option<Vec<u32>>, Option<Hive>)> = built.into_par_iter().map(|(i, now, faces)| (i, now, faces.map(Hive::new))).collect();
        for (i, now, hive) in built {
            kept.made += 1;
            kept.hives.insert(parts[i].0.clone(), (now, kept.made, hive));
        }
        let mut near: Vec<(usize, usize, f32, V3)> = vec![];
        for (_, i, j) in close {
            let (x, y) = (root(&mut up, i), root(&mut up, j));
            if x == y {
                continue;
            }
            let small = size(&parts[i].1).min(size(&parts[j].1));
            let (_, first, a) = &kept.hives[&parts[i].0];
            let (_, second, b) = &kept.hives[&parts[j].0];
            let found = *kept.pairs.entry((*first, *second, small.to_bits())).or_insert_with(|| match (a, b) {
                (Some(a), Some(b)) if a.touches(b, small * TOUCH) => Some((0.0, [0.0; 3])),
                (Some(a), Some(b)) => a.gap(b, small * REACH, small * TOUCH),
                _ => Some((0.0, [0.0; 3])),
            });
            match found {
                Some((gap, _)) if gap <= small * TOUCH => up[x] = y,
                Some((gap, way)) => near.push((i, j, gap, way)),
                None => {}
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
        let times: Vec<f64> = (0..(long / PACE).ceil() as usize).map(|k| k as f64 * PACE + 0.02).filter(|t| *t < long).take(24).collect();
        let mut kept = Kept::default();
        let all: Vec<Vec<Lone>> = times.iter().map(|t| self.lone(*t, &mut kept)).collect();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gap_between_two_parts_is_the_one_every_pair_of_faces_gives() {
        let mut seed = 7u32;
        let mut dice = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        for round in 0..40 {
            let away = round as f32 * 0.06;
            let mut cloud = |from: f32| -> Vec<[V3; 3]> {
                (0..60).map(|_| { let at = [from + dice(), dice(), dice()]; [0, 1, 2].map(|_| [at[0] + dice() * 0.2, at[1] + dice() * 0.2, at[2] + dice() * 0.2]) }).collect()
            };
            let (a, b) = (cloud(0.0), cloud(away));
            let (mut best, mut least) = (None, 9.0);
            a.iter().for_each(|p| b.iter().for_each(|q| between(p, q, &mut best, &mut least)));
            let (a, b) = (Hive::new(a), Hive::new(b));
            let least = best.map_or(9.0, |b| b.0);
            assert!(a.touches(&b, least + 0.01) && (least < 0.02 || !a.touches(&b, least - 0.01)), "{round}: {best:?}");
            let (gap, way) = a.gap(&b, 9.0, 0.0).unwrap();
            assert!((gap - best.unwrap().0).abs() < 1e-5 && (dot(way, way).sqrt() - gap).abs() < 1e-5, "{round}: {gap} {best:?}");
        }
    }
}
