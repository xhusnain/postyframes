use rayon::prelude::*;
use super::{cross, dot, mul, sub, V3, World};
use std::{borrow::Cow, collections::BTreeMap, sync::Mutex};

const CELLS: usize = 40;
const PACE: f64 = 0.25;
const HOLDS: f64 = 0.5;
const APART: f32 = 0.004;
const DEEP: f32 = 0.05;
const SWALLOWED: f32 = 0.9;
const SEEN: f32 = 0.02;
const STEP: f64 = 0.05;
const MOMENTS: usize = 60;
const INSIDE: f32 = 0.5;
const MOST: [usize; 2] = [120, 40];

pub(super) type Bounds = (V3, V3);
type Spans = Vec<Vec<(f32, f32)>>;

pub(super) struct Wall<'a> {
    pub who: usize,
    pub tri: Cow<'a, [[V3; 3]]>,
    pub around: Bounds,
}

pub(super) struct Still {
    held: Vec<bool>,
    known: Vec<bool>,
    walls: Vec<Option<Wall<'static>>>,
    bulks: Mutex<BTreeMap<Vec<usize>, f32>>,
}

pub struct Clash {
    pub from: f64,
    pub to: f64,
    pub touch: f64,
    pub a: String,
    pub b: String,
    pub part: f32,
    pub deep: f32,
    pub lets: Vec<(String, f32, f32)>,
    pub wall: Option<bool>,
}

fn frame(c: &[V3; 8]) -> Option<[V3; 3]> {
    let e = [1, 2, 4].map(|k| sub(c[k], c[0]));
    let long = e.map(|v| dot(v, v).sqrt());
    let most = long.iter().fold(0.0f32, |a, b| a.max(*b));
    if most < 1e-6 {
        return None;
    }
    let thin = (0..3).find(|k| long[*k] < most * 1e-3);
    let mut e = e;
    if let Some(k) = thin {
        let n = cross(e[(k + 1) % 3], e[(k + 2) % 3]);
        let l = dot(n, n).sqrt();
        if l < 1e-9 {
            return None;
        }
        e[k] = mul(n, most / l);
    }
    let n = [cross(e[1], e[2]), cross(e[2], e[0]), cross(e[0], e[1])];
    let full = dot(e[0], n[0]);
    (full.abs() > most * most * most * 1e-7).then(|| n.map(|v| mul(v, 1.0 / full)))
}

fn seat(base: &[V3; 8], f: &[V3; 3], of: &[V3; 8]) -> [V3; 3] {
    [0, 3, 6].map(|k| { let p = sub(of[k], base[0]); [dot(p, f[0]), dot(p, f[1]), dot(p, f[2])] })
}

fn bounds<'a>(all: impl Iterator<Item = &'a V3>) -> Option<Bounds> {
    all.fold(None, |b: Option<Bounds>, p| Some(b.map_or((*p, *p), |(lo, hi)| ([0, 1, 2].map(|c| lo[c].min(p[c])), [0, 1, 2].map(|c| hi[c].max(p[c]))))))
}

fn common(a: &Bounds, b: &Bounds) -> Option<Bounds> {
    let c = ([0, 1, 2].map(|c| a.0[c].max(b.0[c])), [0, 1, 2].map(|c| a.1[c].min(b.1[c])));
    (0..3).all(|k| c.1[k] - c.0[k] > 1e-4).then_some(c)
}

fn touch(a: &Bounds, b: &Bounds) -> bool {
    (0..3).all(|c| { let by = 1e-3 * (1.0 + a.0[c].abs().max(a.1[c].abs())); a.0[c] <= b.1[c] + by && b.0[c] <= a.1[c] + by })
}

fn joined<'a>(all: impl Iterator<Item = &'a Bounds>) -> Option<Bounds> {
    all.copied().reduce(|a, b| ([0, 1, 2].map(|c| a.0[c].min(b.0[c])), [0, 1, 2].map(|c| a.1[c].max(b.1[c]))))
}

fn spans(all: &[&Wall], area: &Bounds, axis: usize) -> Spans {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let n = CELLS as f32;
    let step = [u, v].map(|c| ((area.1[c] - area.0[c]) / n).max(1e-6));
    let mut hits: Vec<BTreeMap<usize, Vec<f32>>> = vec![BTreeMap::new(); CELLS * CELLS];
    for (who, p) in all.iter().flat_map(|w| w.tri.iter().map(|p| (w.who, p))) {
        let q = p.map(|p| [(p[u] - area.0[u]) / step[0] - 0.5013, (p[v] - area.0[v]) / step[1] - 0.4987]);
        let full = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
        if full.abs() < 1e-9 {
            continue;
        }
        let range = |c: usize| {
            let (a, b) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[c]), b.max(p[c])));
            (a.ceil().max(0.0) as usize, b.floor().min(n - 1.0))
        };
        let ((x0, x1), (y0, y1)) = (range(0), range(1));
        if x1 < 0.0 || y1 < 0.0 {
            continue;
        }
        for y in y0..=y1 as usize {
            for x in x0..=x1 as usize {
                let d = [x as f32, y as f32];
                let b = ((d[0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (d[1] - q[0][1])) / full;
                let c = ((q[1][0] - q[0][0]) * (d[1] - q[0][1]) - (d[0] - q[0][0]) * (q[1][1] - q[0][1])) / full;
                if b >= 0.0 && c >= 0.0 && b + c <= 1.0 {
                    hits[y * CELLS + x].entry(who).or_default().push(p[0][axis] * (1.0 - b - c) + p[1][axis] * b + p[2][axis] * c);
                }
            }
        }
    }
    hits.into_iter().map(|cell| {
        let mut all: Vec<(f32, f32)> = cell.into_values().filter(|z| z.len() % 2 == 0).flat_map(|mut z| {
            z.sort_by(f32::total_cmp);
            z.chunks_exact(2).map(|p| (p[0], p[1])).collect::<Vec<_>>()
        }).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().fold(vec![], |mut out: Vec<(f32, f32)>, s| {
            match out.last_mut().filter(|l| l.1 >= s.0) {
                Some(l) => l.1 = l.1.max(s.1),
                None => out.push(s),
            }
            out
        })
    }).collect()
}

fn cell(area: &Bounds, axis: usize) -> f32 {
    [(axis + 1) % 3, (axis + 2) % 3].iter().map(|c| (area.1[*c] - area.0[*c]) / CELLS as f32).product()
}

fn bulk(all: &[Wall]) -> f32 {
    let Some(area) = joined(all.iter().map(|w| &w.around)) else { return 0.0 };
    spans(&all.iter().collect::<Vec<_>>(), &area, 1).iter().flatten().map(|s| s.1 - s.0).sum::<f32>() * cell(&area, 1)
}

fn shared(a: &[&Wall], b: &[&Wall], area: &Bounds) -> (f32, f32) {
    let mut deep = f32::MAX;
    let mut much = 0.0;
    for axis in 0..3 {
        let (p, q) = (spans(a, area, axis), spans(b, area, axis));
        let mut laps: Vec<f32> = p.iter().zip(&q).map(|(p, q)| p.iter().flat_map(|x| q.iter().map(move |y| (x.1.min(y.1) - x.0.max(y.0)).max(0.0))).sum()).filter(|l: &f32| *l > 0.0).collect();
        if laps.is_empty() {
            return (0.0, 0.0);
        }
        if axis == 1 {
            much = laps.iter().sum::<f32>() * cell(area, 1);
        }
        laps.sort_by(f32::total_cmp);
        deep = deep.min(laps[laps.len() * 9 / 10]);
    }
    (much, deep)
}

impl World {
    fn firm_things(&self) -> Vec<usize> {
        (0..self.things.len()).filter(|k| {
            let th = &self.things[*k];
            let clear = th.glass.is_none() && !th.mesh.mats.is_empty() && th.mesh.mats.iter().all(|m| m.alpha < 0.1);
            let supple = th.palm.is_some() || th.limb.is_some() || th.dent || th.flow.is_some() || th.weave.is_some() || th.rig.is_some() || th.figure.is_some() || th.wave.is_some() || th.sway.is_some() || th.fur.is_some() || th.bend.is_some();
            let bare = th.emit.is_some() || th.flame.is_some() || th.soft || th.letters.is_some() || th.leafy || th.liquid || th.sea.is_some() || th.ground || th.endless || !th.shadow || th.mesh.tri.is_empty();
            let ready = th.coarse || th.inside.iter().any(|g| self.groups[*g].scenery);
            !clear && !supple && !bare && !ready
        }).collect()
    }

    pub(super) fn at_rest(&self, who: &[usize]) -> Still {
        let busy = self.busy();
        let held = self.things.iter().enumerate().map(|(k, th)| !busy && self.firm(th) && !self.heats.iter().any(|h| h.me == k)).collect();
        let mut out = Still { held, known: vec![false; self.things.len()], walls: self.things.iter().map(|_| None).collect(), bulks: Mutex::default() };
        self.keep(&mut out, who);
        out
    }

    fn keep(&self, still: &mut Still, who: &[usize]) {
        let new: Vec<usize> = who.iter().copied().filter(|k| still.held[*k] && !std::mem::replace(&mut still.known[*k], true)).collect();
        let some = new.len().div_ceil(rayon::current_num_threads()).max(1);
        for w in new.par_chunks(some).flat_map_iter(|w| self.laid_out(0.0, w, true)).collect::<Vec<_>>() {
            let k = w.who;
            still.walls[k] = Some(w);
        }
    }

    pub(super) fn walls_at<'a>(&self, t: f64, who: &[usize], still: &'a mut Still) -> Vec<Wall<'a>> {
        self.keep(still, who);
        let still = &*still;
        let moving: Vec<usize> = who.iter().copied().filter(|k| !still.held[*k]).collect();
        let mut out: Vec<Wall<'a>> = if moving.is_empty() { vec![] } else { self.laid_out(t, &moving, false) };
        out.extend(who.iter().filter_map(|k| still.walls[*k].as_ref()).map(|w| Wall { who: w.who, tri: Cow::Borrowed(&w.tri), around: w.around }));
        out.sort_by_key(|w| w.who);
        out
    }

    fn laid_out(&self, t: f64, who: &[usize], faded: bool) -> Vec<Wall<'static>> {
        let mut pick = vec![false; self.things.len()];
        who.iter().for_each(|k| pick[*k] = true);
        let mut out: BTreeMap<usize, Vec<[V3; 3]>> = BTreeMap::new();
        for f in self.any_of(t, false, Some(&pick), faded).of(|_| true) {
            out.entry(f.who).or_default().push(f.p);
        }
        out.into_iter().filter_map(|(who, tri)| bounds(tri.iter().flatten()).map(|around| Wall { who, tri: Cow::Owned(tri), around })).collect()
    }

    fn boxed(&self, t: f64, who: &[usize], still: &Still, at: &[super::Pose]) -> Vec<Bounds> {
        who.iter().filter_map(|k| if still.held[*k] { still.walls[*k].as_ref().map(|w| w.around) } else { bounds(World::corners(self, *k, t, at).iter()) }).collect()
    }

    fn lap(&self, t: f64, a: &[usize], b: &[usize], still: &Still) -> (f32, f32, f32) {
        let at = self.at_all(t);
        let (one, two) = (self.boxed(t, a, still, &at), self.boxed(t, b, still, &at));
        let (Some(first), Some(second)) = (joined(one.iter()), joined(two.iter())) else { return (0.0, 0.0, 0.0) };
        let (one, two): (Vec<_>, Vec<_>) = (one.iter().filter(|x| touch(x, &second)).collect(), two.iter().filter(|x| touch(x, &first)).collect());
        if !one.iter().any(|x| two.iter().any(|y| touch(x, y))) {
            return (0.0, 0.0, 0.0);
        }
        let fades = self.fades(t);
        let moving: Vec<usize> = a.iter().chain(b).copied().filter(|k| !still.held[*k]).collect();
        let mut own: BTreeMap<usize, Wall> = if moving.is_empty() { BTreeMap::new() } else { self.laid_out(t, &moving, false).into_iter().map(|w| (w.who, w)).collect() };
        let mut of = |who: &[usize]| -> Vec<Wall> {
            who.iter().filter_map(|k| match &still.walls[*k] {
                Some(w) if still.held[*k] => (fades[*k] > 0.0).then(|| Wall { who: *k, tri: Cow::Borrowed(&w.tri), around: w.around }),
                _ => own.remove(k),
            }).collect()
        };
        let (p, q) = (of(a), of(b));
        let around = |v: &[Wall]| joined(v.iter().map(|w| &w.around));
        let Some(area) = around(&p).zip(around(&q)).and_then(|(x, y)| common(&x, &y)) else { return (0.0, 0.0, 0.0) };
        let near = |v: &[Wall]| (0..v.len()).filter(|k| touch(&v[*k].around, &area)).collect::<Vec<_>>();
        let (close, by) = (near(&p), near(&q));
        let (much, deep) = shared(&close.iter().map(|k| &p[*k]).collect::<Vec<_>>(), &by.iter().map(|k| &q[*k]).collect::<Vec<_>>(), &area);
        if much <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let weigh = |v: &[Wall]| {
            if v.iter().any(|w| !still.held[w.who]) {
                return bulk(v);
            }
            let who: Vec<usize> = v.iter().map(|w| w.who).collect();
            let known = still.bulks.lock().unwrap().get(&who).copied();
            known.unwrap_or_else(|| { let much = bulk(v); still.bulks.lock().unwrap().insert(who, much); much })
        };
        let least = weigh(&p).min(weigh(&q)).max(1e-9);
        ((much / least).min(1.0), deep, least.cbrt())
    }

    fn rigid(&self, firm: &[usize], times: &[f64], spots: &[Vec<[V3; 8]>]) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = vec![];
        let frames: Vec<Vec<Option<[V3; 3]>>> = spots.iter().map(|s| s.iter().map(frame).collect()).collect();
        for k in 0..firm.len() {
            let with = |lead: usize| {
                let Some(f) = &frames[0][lead] else { return false };
                let first = seat(&spots[0][lead], f, &spots[0][k]);
                let far = first.iter().flatten().fold(1.0f32, |a, v| a.max(v.abs()));
                (1..times.len()).all(|i| frames[i][lead].as_ref().is_some_and(|f| {
                    seat(&spots[i][lead], f, &spots[i][k]).iter().flatten().zip(first.iter().flatten()).all(|(a, b)| (a - b).abs() < far * 0.004)
                }))
            };
            match out.iter_mut().find(|g| with(g[0])) {
                Some(g) => g.push(k),
                None => out.push(vec![k]),
            }
        }
        out
    }

    pub fn stacked_glow(&self, long: f64) -> Option<(String, usize)> {
        let t = long / 2.0;
        let at = self.at_all(t);
        let round: Vec<(usize, V3, f32)> = (0..self.things.len()).filter(|k| {
            let th = &self.things[*k];
            th.emit.is_none() && th.kind.contains("sphere") && !th.mesh.mats.is_empty() && th.mesh.mats.iter().all(|m| m.glow && m.texture.is_none() && m.alpha < 0.5 && m.blend)
        }).filter_map(|k| {
            let b = bounds(World::corners(self, k, t, &at).iter())?;
            let v = sub(b.1, b.0);
            Some((k, mul(super::add(b.0, b.1), 0.5), v[0].max(v[1]).max(v[2])))
        }).collect();
        let around = |one: &(usize, V3, f32)| round.iter().filter(|o| { let v = sub(o.1, one.1); dot(v, v).sqrt() < one.2.max(o.2) * 0.2 }).count();
        round.iter().map(|o| (around(o), o)).filter(|(n, _)| *n >= 4).max_by(|x, y| x.0.cmp(&y.0).then(x.1.2.total_cmp(&y.1.2))).map(|(n, o)| (self.told(&[o.0], false), n))
    }

    pub fn striped(&self) -> Option<(String, usize)> {
        if !self.filmed || self.gentle {
            return None;
        }
        let all: Vec<usize> = (0..self.things.len()).filter(|k| {
            let th = &self.things[*k];
            th.glass.is_none() && !th.liquid && ["lathe", "cylinder", "capsule"].iter().any(|w| th.kind.contains(w)) && th.mesh.mats.iter().any(|m| m.blend && !m.glow && m.metal <= 0.0 && m.alpha > 0.3 && th.shine.unwrap_or((1.0 - m.rough) * 0.9) > 0.6)
        }).collect();
        all.first().map(|k| (self.told(&[*k], false), all.len()))
    }

    fn through_a_wall(&self, small: &[usize], large: &[usize], near: &[f64], long: f64, still: &Still) -> Option<((Option<usize>, Option<usize>), Clash)> {
        let middle = |t: f64, at: &[super::Pose]| bounds(small.iter().flat_map(|k| World::corners(self, *k, t, at)).collect::<Vec<_>>().iter());
        let (from, to) = ((near.first()? - PACE).max(0.0), (near.last()? + PACE).min(long - 0.02));
        let count = (((to - from) / STEP) as usize).clamp(2, MOMENTS);
        let times: Vec<f64> = (0..=count).map(|i| from + (to - from) * i as f64 / count as f64).collect();
        let shown = |t: f64, who: &[usize]| { let f = self.fades(t); who.iter().all(|k| f[*k] > 0.9) };
        let parts: Vec<(f32, f32)> = times.iter().map(|t| if shown(*t, small) { let l = self.lap(*t, small, large, still); (l.0, l.1) } else { (-1.0, 0.0) }).collect();
        let far = ((PACE / ((to - from) / count as f64)).ceil() as usize).max(1);
        let (i, j, into) = (0..times.len()).flat_map(|i| (1..=far * 2).map(move |d| (i, i + d))).filter(|(_, j)| *j < times.len()).find_map(|(i, j)| {
            let (x, y) = (parts[i].0, parts[j].0);
            if !(0.0..APART).contains(&x.min(y)) || x.max(y) < INSIDE { None } else { Some((i, j, y > x)) }
        })?;
        let (out, held) = if into { (i, j) } else { (j, i) };
        let boxed = |k: usize| middle(times[k], &self.at_all(times[k]));
        let (free, deep) = (boxed(out)?, boxed(held)?);
        let center = |b: &Bounds| mul(super::add(b.0, b.1), 0.5);
        let way = sub(center(&free), center(&deep));
        let gone = dot(way, way).sqrt();
        let edges = |k: usize| { let at = self.at_all(times[k]); large.iter().flat_map(|w| World::corners(self, *w, times[k], &at)).collect::<Vec<_>>() };
        let shift = edges(out).iter().zip(&edges(held)).map(|(a, b)| { let v = sub(*a, *b); dot(v, v).sqrt() }).fold(0.0, f32::max);
        let size = { let v = sub(free.1, free.0); dot(v, v).sqrt() };
        let grown = { let v = sub(deep.1, deep.0); (dot(v, v).sqrt() - size).abs() > size * 0.25 };
        if grown || shift > gone * 0.5 || gone < size * 0.25 || way[1].abs() > (way[0] * way[0] + way[2] * way[2]).sqrt() {
            return None;
        }
        let view = self.view_by(times[out], 1000, (1000.0 / self.wide).round() as usize, &Default::default());
        let seen = bounds([0, 1, 2, 3, 4, 5, 6, 7].map(|c| [0, 1, 2].map(|a| if c >> a & 1 == 0 { free.0[a] } else { free.1[a] })).iter()).and_then(|b| World::frame_of(&view, &[0, 1, 2, 3, 4, 5, 6, 7].map(|c| [0, 1, 2].map(|a| if c >> a & 1 == 0 { b.0[a] } else { b.1[a] })))).is_some_and(|b| super::keep::meets(&b.0, &[0.0, 0.0, 1.0, 1.0]) && (b.0[2] - b.0[0]).max(b.0[3] - b.0[1]) > SEEN);
        let eye = sub(view.eye, center(&free));
        if !seen || dot(eye, way) < -0.2 * gone * dot(eye, eye).sqrt() {
            return None;
        }
        let whole = |k: &usize| { let c = World::corners(self, *k, times[held], &self.at_all(times[held])); bounds(c.iter()).map_or(0.0, |b| dot(sub(b.1, b.0), sub(b.1, b.0))) };
        let main = small.iter().copied().max_by(|x, y| whole(x).total_cmp(&whole(y)));
        let at = self.at_all(times[held]);
        let body = joined(self.boxed(times[held], small, still, &at).iter())?;
        let by = |k: &usize| self.boxed(times[held], &[*k], still, &at).iter().any(|b| touch(b, &body));
        let wall = large.iter().copied().filter(by).map(|k| (self.lap(times[held], small, &[k], still).0, k)).max_by(|x, y| x.0.total_cmp(&y.0)).filter(|w| w.0 >= INSIDE)?;
        Some(((main, Some(wall.1)), Clash { from: times[i], to: times[j], touch: times[i], a: String::new(), b: String::new(), part: parts[held].0, deep: parts[held].1, lets: vec![], wall: Some(into) }))
    }

    pub fn clashes(&self, long: f64) -> Vec<Clash> {
        let firm = self.firm_things();
        let times: Vec<f64> = (0..(long / PACE).ceil() as usize).map(|k| k as f64 * PACE + 0.02).filter(|t| *t < long).collect();
        if firm.len() < 2 || times.len() < 3 {
            return vec![];
        }
        let ats: Vec<Vec<super::Pose>> = times.par_iter().map(|t| self.at_all(*t)).collect();
        let spots: Vec<Vec<[V3; 8]>> = times.iter().zip(&ats).map(|(t, at)| firm.iter().map(|k| World::corners(self, *k, *t, at)).collect()).collect();
        let parts = self.rigid(&firm, &times, &spots);
        if parts.len() < 2 {
            return vec![];
        }
        let fades: Vec<Vec<f32>> = times.iter().map(|t| self.fades(*t)).collect();
        let boxes: Vec<Vec<Option<Bounds>>> = (0..times.len()).map(|i| parts.iter().map(|p| bounds(p.iter().filter(|k| fades[i][firm[**k]] > 0.9).flat_map(|k| &spots[i][*k]))).collect()).collect();
        let near = |i: usize, a: usize, b: usize| boxes[i][a].zip(boxes[i][b]).is_some_and(|(x, y)| common(&x, &y).is_some());
        let meet = |(a, b): (usize, usize), still: &Still| {
            let both: Vec<usize> = (0..times.len()).filter(|i| boxes[*i][a].is_some() && boxes[*i][b].is_some()).collect();
            let across = |i: usize, p: usize| boxes[i][p].map_or(0.0, |b| dot(sub(b.1, b.0), sub(b.1, b.0)).sqrt());
            let sizes = |i: usize| (across(i, a).min(across(i, b)), across(i, a).max(across(i, b)));
            let uneven = |i: usize| { let (small, large) = sizes(i); small * 4.0 < large };
            if !both.iter().any(|i| near(*i, a, b)) {
                return None;
            }
            if both.iter().all(|i| uneven(*i)) {
                let (small, large) = if across(both[0], a) < across(both[0], b) { (a, b) } else { (b, a) };
                let whole = |p: usize| parts[p].iter().map(|k| firm[*k]).collect::<Vec<_>>();
                return self.through_a_wall(&whole(small), &whole(large), &both.iter().filter(|i| near(**i, a, b)).map(|i| times[*i]).collect::<Vec<_>>(), long, still);
            }
            let live = |i: usize, p: usize| parts[p].iter().map(|k| firm[*k]).filter(|k| fades[i][*k] > 0.9).collect::<Vec<_>>();
            let mut last: Option<(Vec<V3>, (f32, f32, f32))> = None;
            let mut free = None;
            let mut found: Vec<(usize, (f32, f32, f32))> = vec![];
            for i in &both {
                let got = if near(*i, a, b) {
                    let (p, q) = (live(*i, a), live(*i, b));
                    let (base, of) = (&spots[*i][parts[a][0]], &spots[*i][parts[b][0]]);
                    let pose = frame(base).map(|f| seat(base, &f, of).to_vec()).unwrap_or_default();
                    match last.as_ref().filter(|l| !pose.is_empty() && l.0.len() == pose.len() && l.0.iter().flatten().zip(pose.iter().flatten()).all(|(x, y)| (x - y).abs() < 1e-3)) {
                        Some(l) => l.1,
                        None => {
                            let got = self.lap(times[*i], &p, &q, still);
                            last = Some((pose, got));
                            got
                        }
                    }
                } else {
                    (0.0, 0.0, 0.0)
                };
                if got.0 < APART {
                    if found.is_empty() {
                        free = Some(*i);
                    }
                } else if free.is_some() {
                    found.push((*i, got));
                } else {
                    break;
                }
            }
            let Some(free) = free else { return None };
            let first = found.first().map_or(free, |f| f.0);
            let grows = |p: usize| parts[p].iter().any(|k| {
                let long = |i: usize| [1, 2, 4].map(|c| { let v = sub(spots[i][*k][c], spots[i][*k][0]); dot(v, v).sqrt() });
                let (then, now) = (long(free), long(found.last().map_or(first, |f| f.0)));
                let most = then.iter().fold(1e-6f32, |x, y| x.max(*y));
                then.iter().zip(now).any(|(x, y)| (x - y).abs() > most * 0.02)
            });
            if grows(a) || grows(b) {
                return None;
            }
            if uneven(first) {
                return None;
            }
            let small = sizes(first).0;
            let bad: Vec<&(usize, (f32, f32, f32))> = found.iter().filter(|f| f.1.0 >= DEEP && f.1.1 > (f.1.2 * 0.12).max(small * 0.03)).collect();
            let Some(worst) = bad.iter().max_by(|x, y| x.1.0.total_cmp(&y.1.0)) else { return None };
            if bad.len() as f64 * PACE < HOLDS || found.last().is_some_and(|f| f.1.0 > SWALLOWED) || worst.1.0 > SWALLOWED {
                return None;
            }
            let (p, q) = (live(worst.0, a), live(worst.0, b));
            let view = self.view_by(times[worst.0], 1000, (1000.0 / self.wide).round() as usize, &Default::default());
            let shown = |who: &[usize]| who.iter().any(|k| World::frame_of(&view, &World::corners(self, *k, times[worst.0], &ats[worst.0])).is_some_and(|b| super::keep::meets(&b.0, &[0.0, 0.0, 1.0, 1.0]) && (b.0[2] - b.0[0]).max(b.0[3] - b.0[1]) > SEEN));
            if !shown(&p) || !shown(&q) {
                return None;
            }
            let (mut lo, mut hi) = (times[free], times[found[0].0]);
            for _ in 0..5 {
                let mid = (lo + hi) / 2.0;
                if self.lap(mid, &p, &q, still).0 < APART { lo = mid } else { hi = mid }
            }
            let bigger = |who: &[usize]| {
                let size = |k: &usize| { let c = World::corners(self, *k, times[worst.0], &ats[worst.0]); bounds(c.iter()).map_or(0.0, |b| dot(sub(b.1, b.0), sub(b.1, b.0))) };
                let named = |k: &usize| self.props.iter().any(|x| x.named && x.who.len() == 1 && x.who[0] == *k);
                who.iter().copied().max_by(|x, y| (named(x), size(x)).partial_cmp(&(named(y), size(y))).unwrap_or(std::cmp::Ordering::Equal))
            };
            let who = (bigger(&p), bigger(&q));
            let end = bad.last().map_or(worst.0, |f| f.0);
            let lets = self.lets.iter().map(|(n, v)| (n.clone(), v.at(lo), v.at(times[worst.0]))).filter(|(_, x, y)| x.is_finite() && y.is_finite() && (x - y).abs() > 0.02 * x.abs().max(y.abs()).max(0.05)).collect();
            Some((who, Clash { from: times[bad[0].0] - 0.02, to: (times[end] - 0.02 + PACE).min(long), touch: lo, a: String::new(), b: String::new(), part: worst.1.0, deep: worst.1.1, lets, wall: None }))
        };
        let weigh = |(a, b): (usize, usize)| {
            let seen: Vec<usize> = (0..times.len()).filter(|i| near(*i, a, b)).collect();
            let (first, last) = (seen.first()?.saturating_sub(1), (seen.last()? + 1).min(times.len() - 1));
            let across = |i: usize, p: usize| boxes[i][p].map_or(0.0, |b| dot(sub(b.1, b.0), sub(b.1, b.0)).sqrt());
            let uneven = (0..times.len()).filter(|i| boxes[*i][a].is_some() && boxes[*i][b].is_some()).all(|i| across(i, a).min(across(i, b)) * 4.0 < across(i, a).max(across(i, b)));
            let small = if across(seen[0], a) < across(seen[0], b) { a } else { b };
            let size = across(seen[0], small);
            if uneven {
                let middles: Vec<V3> = (first..=last).filter_map(|i| boxes[i][small]).map(|b| mul(super::add(b.0, b.1), 0.5)).collect();
                let way = bounds(middles.iter()).map_or(0.0, |b| dot(sub(b.1, b.0), sub(b.1, b.0)).sqrt());
                if way < size * 0.2 {
                    return None;
                }
            }
            Some((uneven, size, (a, b)))
        };
        let all: Vec<(usize, usize)> = (0..parts.len()).flat_map(|a| (a + 1..parts.len()).map(move |b| (a, b))).collect();
        let mut weighed: Vec<(bool, f32, (usize, usize))> = all.into_par_iter().filter_map(weigh).collect();
        weighed.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.2.cmp(&y.2)));
        let pairs: Vec<(usize, usize)> = [false, true].into_iter().flat_map(|u| weighed.iter().filter(move |w| w.0 == u).take(MOST[usize::from(u)])).map(|w| w.2).collect();
        let mut used: Vec<usize> = pairs.iter().flat_map(|(a, b)| parts[*a].iter().chain(&parts[*b])).map(|k| firm[*k]).collect();
        used.sort_unstable();
        used.dedup();
        let still = self.at_rest(&used);
        let met: Vec<((Option<usize>, Option<usize>), Clash)> = pairs.into_par_iter().filter_map(|p| meet(p, &still)).collect();
        let name = |k: Option<usize>| k.map_or(String::new(), |k| self.told(&[k], false));
        let kind = |n: &str| n.split([',', '(']).nth(usize::from(n.contains('('))).unwrap_or(n).split(" in line").next().unwrap_or("").to_lowercase();
        let mut out: Vec<Clash> = met.into_iter().map(|(who, c)| Clash { a: name(who.0), b: name(who.1), ..c }).filter(|c| !(c.a.contains("sphere") && kind(&c.a) == kind(&c.b))).collect();
        out.sort_by(|x, y| x.wall.is_some().cmp(&y.wall.is_some()).then(y.part.total_cmp(&x.part)));
        out
    }
}
