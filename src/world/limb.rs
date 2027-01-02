use super::strand::{self, Strand};
use super::{Mat, Mesh, Num, Spin, V3, World, add, cross, dot, mul, norm, nums, sub};

const ROUND: usize = 20;
const CAP: usize = 6;
const ALONG: usize = 26;
const FIRM: f32 = 1e-3;
pub const TOLD: &str = "a limb goes from one point to another and bends on its way, like an arm from the shoulder to the hand: path=\"0 1.4 0, {1 + sin(t)} 2 0.4\". An end can sit on a thing and goes with it: path=\"#body 0.3 0.4 0, #cup\". Then it may go on: path=\"#body, #hold-1, #hold-2 at 1s, #hold-3 at 2s for 0.5s\"";
const ELASTIC: f32 = 1.35;
const STEP: f64 = 0.35;

type Frame = [Vec<Num>; 3];

#[derive(Clone)]
pub struct End {
    on: Option<String>,
    at: Vec<Num>,
    frames: Vec<Frame>,
    back: Vec<Frame>,
}

#[derive(Clone)]
struct Step {
    end: End,
    at: f64,
    long: f64,
}

#[derive(Clone)]
pub struct Limb {
    steps: Vec<Step>,
    ends: [End; 2],
    way: Option<Vec<Num>>,
    side: V3,
    asked: Option<f32>,
    loose: bool,
    long: f32,
    thick: [f32; 3],
    cuts: Vec<f32>,
    tip: Option<f32>,
    knob: Option<Knob>,
    line: Option<Strand>,
    trails: Option<Num>,
}

#[derive(Clone, Copy)]
enum Knob {
    Ball(f32),
    Shoe(V3),
}

fn apart(v: &str) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0, 0, vec![]);
    for (i, c) in v.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&v[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&v[from..]);
    out.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}

const BALL: usize = 24;

fn knob() -> impl Iterator<Item = V3> {
    (0..=BALL / 2).flat_map(|r| (0..=BALL).map(move |k| {
        let (up, out) = (r as f32 / (BALL / 2) as f32 * std::f32::consts::PI).sin_cos();
        let (s, c) = (k as f32 / BALL as f32 * std::f32::consts::TAU).sin_cos();
        [c * up, -out, -s * up]
    }))
}

fn times(film: f64) -> impl Iterator<Item = f64> {
    (0..=(film.clamp(0.0, 3600.0) * 30.0) as usize).map(|k| k as f64 / 30.0)
}

fn soft(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn home(spin: &Spin, d: V3, sc: V3) -> V3 {
    let back = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| dot(spin.turn(e), d));
    [0, 1, 2].map(|i| if sc[i].abs() > 1e-6 { back[i] / sc[i] } else { back[i] })
}

const SIDES: [V3; 14] = [[0.0, -1.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, -1.0, 0.0], [-1.0, -1.0, 0.0], [0.0, -1.0, -1.0], [0.0, -1.0, 1.0], [1.0, 0.0, -1.0], [-1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]];
const SURE: f32 = 0.5;
const CROSSES: f32 = 0.12;

impl End {
    fn read(v: &str, told: &str) -> Result<End, String> {
        let (on, rest) = match v.strip_prefix('#') {
            Some(v) => { let (id, rest) = v.split_once(char::is_whitespace).unwrap_or((v, "")); (Some(id.to_string()), rest.trim()) }
            None => (None, v),
        };
        let at = nums(if rest.is_empty() && on.is_some() { "0 0 0" } else { rest }, 3, 0.0).map_err(|m| format!("path: {m}. {told}"))?;
        Ok(End { on, at, frames: vec![], back: vec![] })
    }

    fn place(&self, t: f64) -> V3 {
        let p: V3 = [0, 1, 2].map(|i| self.at[i].at(t));
        if self.on.is_none() {
            return p;
        }
        let pose = |f: &Frame| -> [V3; 3] { [0, 1, 2].map(|k| [0, 1, 2].map(|i| f[k][i].at(t))) };
        let out = self.frames.iter().map(pose).fold(p, |p, [pos, turn, sc]| add(Spin::new(turn).turn([0, 1, 2].map(|i| p[i] * sc[i])), pos));
        self.back.iter().rev().map(pose).fold(out, |p, [pos, turn, sc]| home(&Spin::new(turn), sub(p, pos), sc))
    }
}

impl Limb {
    pub fn read(path: Option<&str>, long: Option<&str>, bend: Option<&str>, size: &str, tip: Option<&str>, end: Option<&str>, loose: bool) -> Result<(Limb, Option<V3>), String> {
        let points = apart(path.unwrap_or(""));
        let [a, b, ref more @ ..] = points[..] else { return Err(format!("needs path= with two points, it has {}: {TOLD}", points.len())) };
        let place = |v: &str| End::read(v, TOLD);
        let ends = [place(a)?, place(b)?];
        let mut steps: Vec<Step> = vec![];
        for said in more {
            let (to, when) = said.rsplit_once(" at ").ok_or(format!("path: \"{said}\" needs its time, like {said} at 1s: a limb has two points, and each further one is where its end goes then. {TOLD}"))?;
            let (at, long) = when.split_once(" for ").map_or((when, None), |(a, b)| (a, Some(b)));
            let time = |v: &str| crate::style::seconds(v.trim()).map_err(|m| format!("path: \"{said}\": {m}"));
            let (at, long) = (time(at)?, long.map(time).transpose()?.unwrap_or(STEP).max(0.01));
            if let Some(last) = steps.last().filter(|s| at < s.at) {
                return Err(format!("path: \"{said}\" comes after one at {} s. Write the times in order", last.at));
            }
            steps.push(Step { end: place(to)?, at, long });
        }
        let way = bend.map(|v| nums(v, 3, 0.0)).transpose().map_err(|m| format!("bend=\"{}\" is the side to which the elbow or knee goes, like bend=\"0 -1 0\" for down: {m}", bend.unwrap_or("")))?;
        let wide: Vec<f32> = size.split_whitespace().filter_map(|v| v.parse().ok()).filter(|v| *v > 0.0).collect();
        let thick = match wide[..] {
            _ if wide.len() != size.split_whitespace().count() => None,
            [a] => Some([a, a, a]),
            [a, b] => Some([a, (a + b) / 2.0, b]),
            [a, b, c] => Some([a, b, c]),
            _ => None,
        }.ok_or(format!("size=\"{size}\" is how thick a limb is, in units: at its start and at its end, like size=\"0.3 0.2\", or with the joint between them, size=\"0.3 0.22 0.2\""))?.map(|v| v / 2.0);
        let knob = end.map(|v| {
            let n: Vec<f32> = v.split_whitespace().filter_map(|v| v.parse().ok()).filter(|v| *v > 0.0).map(|v: f32| v / 2.0).collect();
            match n[..] {
                [a] if v.split_whitespace().count() == 1 => Ok(Knob::Ball(a)),
                [a, b, c] if v.split_whitespace().count() == 3 => Ok(Knob::Shoe([a, b, c])),
                _ => Err(format!("end=\"{v}\" is how wide the ball at the far end is, a hand, like end=\"0.25\", or a shoe: wide, high and long, like end=\"0.16 0.12 0.3\"")),
            }
        }).transpose()?;
        let asked = long.map(|v| v.trim().parse::<f32>().ok().filter(|v| *v > 0.0).ok_or(format!("long=\"{v}\" is the length of the stretched limb, in units, like long=\"1.2\""))).transpose()?;
        let mut it = Limb { steps, ends, way, side: SIDES[0], asked, loose, long: asked.unwrap_or(1.0), thick, cuts: vec![], tip: None, knob, line: None, trails: None };
        it.cuts = (0..=ALONG).map(|k| k as f32 / ALONG as f32).collect();
        let skin = it.dyed(tip)?;
        Ok((it, skin))
    }

    fn dyed(&mut self, tip: Option<&str>) -> Result<Option<V3>, String> {
        let skin = tip.map(|v| {
            let mut parts = v.split_whitespace();
            let c = parts.next().unwrap_or("");
            let from = parts.next().map_or(Some(0.55), |s| s.parse::<f32>().ok()).filter(|k| (0.0..1.0).contains(k) && parts.next().is_none());
            let c = super::colour(c).map_err(|m| format!("tip: {m}"))?;
            Ok::<_, String>((c, from.ok_or(format!("tip=\"{v}\" is the colour of the far part and where it begins, as a share of the limb, like tip=\"#c98a63 0.55\" for a sleeve that ends there"))?))
        }).transpose()?;
        if let Some((_, from)) = skin {
            self.tip = Some(from);
            let near = (0..self.cuts.len()).min_by(|a, b| (self.cuts[*a] - from).abs().total_cmp(&(self.cuts[*b] - from).abs())).unwrap_or(0);
            self.cuts[near] = from;
        }
        Ok(skin.map(|s| s.0))
    }

    pub fn strand(path: Option<&str>, bend: Option<&str>, size: &str, tip: Option<&str>, wave: Option<&str>, curl: Option<&str>) -> Result<(Limb, Option<V3>), String> {
        let points = apart(path.unwrap_or(""));
        if points.len() < 2 {
            return Err(format!("needs path= with two points or more, it has {}: {}", points.len(), strand::TOLD));
        }
        let mut all = points.iter().map(|v| End::read(v, strand::TOLD)).collect::<Result<Vec<_>, _>>()?;
        let (last, first) = (all.pop().unwrap(), all.remove(0));
        let line = Strand::read(all, size, wave, curl, last.on.is_some())?;
        let way = bend.map(|v| nums(v, 3, 0.0).map_err(|m| format!("bend=\"{v}\" is the side to which it curls, like bend=\"0 1 0\" for up: {m}"))).transpose()?;
        let cuts = (0..=strand::ROWS).map(|k| k as f32 / strand::ROWS as f32).collect();
        let mut it = Limb { steps: vec![], ends: [first, last], way, side: [0.0, 1.0, 0.0], asked: None, loose: false, long: 1.0, thick: line.ends(), cuts, tip: None, knob: None, line: Some(line), trails: None };
        let skin = it.dyed(tip)?;
        Ok((it, skin))
    }

    pub(super) fn lead(&mut self, at: Vec<Num>) {
        self.ends[1] = End { on: None, at, frames: vec![], back: vec![] };
    }

    pub(super) fn trails(&mut self, much: Num) {
        self.trails = Some(much);
    }

    pub(super) fn kind(&self) -> &'static str {
        if self.line.is_some() { "strand" } else { "limb" }
    }

    fn stops(&self, t: f64) -> Vec<V3> {
        let mid = self.line.iter().flat_map(|l| &l.mid);
        std::iter::once(&self.ends[0]).chain(mid).chain([&self.ends[1]]).map(|e| e.place(t)).collect()
    }

    pub fn moves(&self) -> bool {
        if !self.steps.is_empty() || self.line.as_ref().is_some_and(Strand::moves) {
            return true;
        }
        let ends = || self.ends.iter().chain(self.line.iter().flat_map(|l| &l.mid));
        let frames = ends().filter(|e| e.on.is_some()).flat_map(|e| e.frames.iter().chain(&e.back)).flatten().flatten();
        ends().flat_map(|e| &e.at).chain(self.way.iter().flatten()).chain(frames).any(|n| !matches!(n, Num::Still(_)))
    }

    fn reach(&self, t: f64) -> [V3; 2] {
        let [a, b] = self.wish(t);
        let Some(most) = self.asked.filter(|_| self.loose).map(|v| v * ELASTIC) else { return [a, b] };
        let d = sub(b, a);
        let far = dot(d, d).sqrt();
        [a, if far > most { add(a, mul(d, most / far)) } else { b }]
    }

    pub fn misses(&self, film: f64) -> Option<(f64, f64, f32)> {
        let most = self.asked.filter(|_| self.loose)? * ELASTIC;
        let over: Vec<(f64, f32)> = times(film).map(|t| { let [a, b] = self.wish(t); let d = sub(b, a); (t, dot(d, d).sqrt() - most) }).filter(|x| x.1 > most * 0.04).collect();
        let worst = over.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
        Some((over[0].0, worst.0, worst.1))
    }

    fn wish(&self, t: f64) -> [V3; 2] {
        let [a, mut b] = [0, 1].map(|e| self.ends[e].place(t));
        for s in self.steps.iter().take_while(|s| t > s.at) {
            let u = ((t - s.at) / s.long).min(1.0) as f32;
            let to = s.end.place(t);
            let d = sub(to, b);
            let lift = mul(self.outward(t, [0.0, 0.5, -0.85]), (u * std::f32::consts::PI).sin() * dot(d, d).sqrt() * 0.2);
            b = add(add(b, mul(d, soft(u))), lift);
        }
        [a, b]
    }

    fn ball(&self, t: f64) -> Option<(V3, [V3; 3], V3)> {
        let b = self.reach(t)[1];
        Some(match self.knob? {
            Knob::Ball(r) => (b, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [r; 3]),
            Knob::Shoe(r) => {
                let f = self.outward(t, [0.0, 0.0, 1.0]);
                let f = if f[0].abs() + f[2].abs() > 1e-3 { norm([f[0], 0.0, f[2]]) } else { [0.0, 0.0, 1.0] };
                let mut up = [0.0, 1.0, 0.0];
                let mut f = f;
                let much = self.trails.as_ref().map_or(0.0, |n| n.at(t));
                if much > 0.0 {
                    let (y, z) = (self.outward(t, [0.0, 1.0, 0.0]), self.outward(t, [0.0, 0.0, 1.0]));
                    let (s, c) = (soft((-z[1]).max(0.0) * 1.2) * std::f32::consts::FRAC_PI_2).sin_cos();
                    let (own, top) = (sub(mul(z, c), mul(y, s)), add(mul(y, c), mul(z, s)));
                    f = norm(add(mul(f, 1.0 - much), mul(own, much)));
                    up = add(mul(up, 1.0 - much), mul(top, much));
                    up = norm(sub(up, mul(f, dot(up, f))));
                }
                (add(b, add(mul(up, -0.35 * r[1]), mul(f, 0.31 * r[2]))), [cross(up, f), up, f], r)
            }
        })
    }

    fn outward(&self, t: f64, v: V3) -> V3 {
        let e = &self.ends[0];
        let turned = |v: V3, f: &Frame| Spin::new([0, 1, 2].map(|i| f[1][i].at(t))).turn(v);
        let out = e.frames.iter().fold(v, turned);
        norm(e.back.iter().rev().fold(out, |v, f| home(&Spin::new([0, 1, 2].map(|i| f[1][i].at(t))), v, [1.0; 3])))
    }

    fn lines(&self, film: f64) -> Vec<(f64, V3)> {
        times(film).filter_map(|t| {
            let [a, b] = self.reach(t);
            let d = sub(b, a);
            let far = dot(d, d).sqrt();
            (far > 1e-3 && far < self.long * 0.998).then(|| (t, mul(d, 1.0 / far)))
        }).collect()
    }

    fn clear(&self, lines: &[(f64, V3)], way: impl Fn(f64) -> V3) -> (f64, f32) {
        lines.iter().map(|(t, d)| {
            let c = cross(*d, self.outward(*t, way(*t)));
            (*t, dot(c, c).sqrt())
        }).fold((0.0, 1.0), |m, x| if x.1 < m.1 { x } else { m })
    }

    fn best(&self, lines: &[(f64, V3)]) -> V3 {
        let mut top = (SIDES[0], -1.0);
        for v in SIDES {
            let least = self.clear(lines, |_| v).1;
            if least > top.1 {
                top = (v, least);
            }
            if least >= SURE {
                break;
            }
        }
        top.0
    }

    pub fn flips(&self, film: f64) -> Option<(f64, V3)> {
        let way = self.way.as_ref().filter(|_| !self.loose && self.line.is_none())?;
        let lines = self.lines(film);
        let (t, least) = self.clear(&lines, |t| [0, 1, 2].map(|i| way[i].at(t)));
        (least < CROSSES).then(|| (t, self.best(&lines)))
    }

    fn fits(&mut self, film: f64) -> Result<(), String> {
        if let Some(line) = &self.line {
            let starts: Vec<(f64, V3)> = times(film).filter_map(|t| Some((t, line.starts(&self.stops(t))?))).collect();
            if self.way.as_ref().is_none_or(|way| self.clear(&starts, |t| [0, 1, 2].map(|i| way[i].at(t))).1 < CROSSES) {
                self.way = None;
                self.side = if self.clear(&starts, |_| [0.0, 1.0, 0.0]).1 >= SURE { [0.0, 1.0, 0.0] } else { self.best(&starts) };
            }
            return Ok(());
        }
        let far = |t: f64| { let [a, b] = self.reach(t); dot(sub(b, a), sub(b, a)).sqrt() };
        let (at, most) = times(film).map(|t| (t, far(t))).fold((0.0, 0.0), |m, x| if x.1 > m.1 { x } else { m });
        if let Some(own) = self.asked.filter(|v| !self.loose && v * 1.005 < most) {
            return Err(format!("long=\"{own}\" is too short: at {at:.2} s the two ends are {most:.2} apart. Use long=\"{:.2}\" or more, or let the ends stay nearer to each other", most * 1.02));
        }
        self.long = self.asked.unwrap_or((most * 1.06).max(1e-3));
        if self.way.is_some() && !self.loose {
            return Ok(());
        }
        let lines = self.lines(film);
        if self.way.as_ref().is_none_or(|way| self.clear(&lines, |t| [0, 1, 2].map(|i| way[i].at(t))).1 < CROSSES) {
            self.way = None;
            self.side = self.best(&lines);
        }
        Ok(())
    }

    fn joint(&self, t: f64) -> (V3, V3, V3, V3) {
        let [a, b] = self.reach(t);
        let said: V3 = self.way.as_ref().map_or(self.side, |w| [0, 1, 2].map(|i| w[i].at(t)));
        let way = self.outward(t, if dot(said, said) > 1e-9 { said } else { self.side });
        let d = sub(b, a);
        let far = dot(d, d).sqrt();
        let aside = |v: V3| if v[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let dir = if far > 1e-4 { mul(d, 1.0 / far) } else { norm(cross(way, aside(way))) };
        let flat = sub(way, mul(dir, dot(way, dir)));
        let out = if dot(flat, flat) > 1e-6 { norm(flat) } else { norm(cross(dir, aside(dir))) };
        let high = ((self.long / 2.0).powi(2) - (far / 2.0).powi(2)).max(0.0).sqrt();
        (a, add(mul(add(a, b), 0.5), mul(out, high)), b, norm(cross(dir, out)))
    }

    fn rings(&self, t: f64) -> Vec<(V3, V3, f32)> {
        let (a, e, b, _) = self.joint(t);
        let (one, two) = (sub(e, a), sub(b, e));
        let half = [one, two].map(|v| dot(v, v).sqrt().max(1e-6));
        let ways = [mul(one, 1.0 / half[0]), mul(two, 1.0 / half[1])];
        let whole = half[0] + half[1];
        let turn = (self.thick[1] * 1.6).min(half[0].min(half[1]) * 0.6);
        let wide = |u: f32| if u < 0.5 { self.thick[0] + (self.thick[1] - self.thick[0]) * soft(u * 2.0) } else { self.thick[1] + (self.thick[2] - self.thick[1]) * soft(u * 2.0 - 1.0) };
        let mut out: Vec<(V3, V3, f32)> = vec![];
        for k in 0..CAP {
            let x = k as f32 / CAP as f32 * std::f32::consts::FRAC_PI_2;
            out.push((sub(a, mul(ways[0], self.thick[0] * x.cos())), ways[0], self.thick[0] * x.sin()));
        }
        for u in &self.cuts {
            let s = u * whole - half[0];
            let (p, w) = if s <= -turn {
                (add(e, mul(ways[0], s)), ways[0])
            } else if s >= turn {
                (add(e, mul(ways[1], s)), ways[1])
            } else {
                let k = (s / turn + 1.0) / 2.0;
                let (from, to) = (sub(e, mul(ways[0], turn)), add(e, mul(ways[1], turn)));
                let w = add(mul(ways[0], 1.0 - k), mul(ways[1], k));
                (add(add(mul(from, (1.0 - k) * (1.0 - k)), mul(e, 2.0 * k * (1.0 - k))), mul(to, k * k)), if dot(w, w) > 1e-8 { norm(w) } else { ways[1] })
            };
            out.push((p, w, wide(*u)));
        }
        for k in 1..=CAP {
            let x = k as f32 / CAP as f32 * std::f32::consts::FRAC_PI_2;
            out.push((add(b, mul(ways[1], self.thick[2] * x.sin())), ways[1], self.thick[2] * x.cos()));
        }
        out
    }

    fn hoops(&self, t: f64) -> Vec<(V3, V3, f32, V3)> {
        let Some(line) = &self.line else {
            let side = self.joint(t).3;
            return self.rings(t).into_iter().map(|(p, w, r)| (p, w, r, side)).collect();
        };
        let said: V3 = self.way.as_ref().map_or(self.side, |w| [0, 1, 2].map(|i| w[i].at(t)));
        let mid = line.line(&self.stops(t), self.outward(t, said), t, self.ends[1].on.is_some());
        let round = |k: usize| (k as f32 / CAP as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        let (a, b) = (mid[0], mid[mid.len() - 1]);
        let near = (0..CAP).map(|k| { let (s, c) = round(k); (sub(a.0, mul(a.1, a.2 * c)), a.1, a.2 * s, a.3) });
        let far = (1..=CAP).map(|k| { let (s, c) = round(k); (add(b.0, mul(b.1, b.2 * s)), b.1, b.2 * c, b.3) });
        near.chain(mid.iter().copied()).chain(far).collect()
    }

    pub fn spine(&self, t: f64) -> Vec<(V3, f32, bool)> {
        let all = self.hoops(t);
        let far = |k: usize| self.tip.is_some_and(|from| self.cuts.get(k).is_none_or(|u| *u >= from - 1e-6));
        all[CAP..all.len() - CAP].iter().enumerate().map(|(k, (p, _, r, _))| (*p, *r, far(k))).collect()
    }

    pub fn seen(&mut self, pixels: f32) {
        if let Some(line) = &mut self.line {
            line.seen(pixels);
        }
    }

    fn far(&self, ring: usize) -> bool {
        self.tip.is_some_and(|from| ring >= CAP && self.cuts.get(ring - CAP).is_none_or(|u| *u >= from - 1e-6))
    }

    fn drawn(&self) -> (usize, Vec<usize>) {
        let all = 0..CAP * 2 + self.cuts.len();
        let Some(line) = &self.line else { return (ROUND, all.collect()) };
        let calm = line.calm();
        (line.sides(), all.filter(|i| !calm || i % 2 == 0 || self.far(*i) && !self.far(i - 1)).collect())
    }

    pub fn bend(&self, t: f64) -> (Vec<V3>, Vec<V3>) {
        let rings = self.hoops(t);
        let last = rings.len() - 1;
        let (sides, drawn) = self.drawn();
        let (mut pos, mut nor) = (Vec::with_capacity(drawn.len() * (sides + 1)), Vec::with_capacity(drawn.len() * (sides + 1)));
        for i in drawn {
            let (p, w, r, side) = &rings[i];
            let up = norm(cross(*w, *side));
            let lean = if i < CAP { -(1.0 - (r / self.thick[0]).powi(2)).max(0.0).sqrt() } else if i > last - CAP { (1.0 - (r / self.thick[2]).powi(2)).max(0.0).sqrt() } else { 0.0 };
            let out = (1.0 - lean * lean).max(0.0).sqrt();
            for k in 0..=sides {
                let (s, c) = (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                let d = add(mul(*side, c), mul(up, s));
                pos.push(add(*p, mul(d, r.max(1e-5))));
                nor.push(norm(add(mul(d, out), mul(*w, lean))));
            }
        }
        if let Some((mid, axes, r)) = self.ball(t) {
            let along = |v: V3| (0..3).fold([0.0; 3], |s, k| add(s, mul(axes[k], v[k])));
            for n in knob() {
                pos.push(add(mid, along([0, 1, 2].map(|k| n[k] * r[k]))));
                nor.push(norm(along([0, 1, 2].map(|k| n[k] / r[k]))));
            }
        }
        (pos, nor)
    }

    pub fn bulk(&self, t: f64) -> (V3, V3) {
        let ball = self.ball(t).map(|(p, _, r)| (p, [0.0; 3], r[0].max(r[1]).max(r[2])));
        self.hoops(t).into_iter().map(|(p, w, r, _)| (p, w, r)).chain(ball).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), (p, w, r)| {
            let wide = w.map(|v: f32| r * (1.0 - v * v).max(0.0).sqrt() + FIRM * r);
            ([0, 1, 2].map(|i| lo[i].min(p[i] - wide[i])), [0, 1, 2].map(|i| hi[i].max(p[i] + wide[i])))
        })
    }

    pub fn mesh(&self, skin: Option<V3>) -> Mesh {
        let (pos, nor) = self.bend(0.0);
        let (sides, drawn) = self.drawn();
        let rows = drawn.len();
        let n = sides as u32 + 1;
        let (mut tri, mut tri_mat) = (vec![], vec![]);
        for r in 0..rows - 1 {
            let far = self.far(drawn[r]);
            for k in 0..sides as u32 {
                let (a, b) = (r as u32 * n + k, r as u32 * n + k + 1);
                tri.extend([[a, b, b + n], [a, b + n, a + n]]);
                tri_mat.extend([far as u16; 2]);
            }
        }
        if self.knob.is_some() {
            let from = (rows * (sides + 1)) as u32;
            let n = BALL as u32 + 1;
            for r in 0..BALL as u32 / 2 {
                for k in 0..BALL as u32 {
                    let (a, b) = (from + r * n + k, from + r * n + k + 1);
                    tri.extend([[a, b, b + n], [a, b + n, a + n]]);
                    tri_mat.extend([self.tip.is_some() as u16; 2]);
                }
            }
        }
        let uv = (0..pos.len()).map(|i| [(i % n as usize) as f32 / sides as f32, (i / n as usize) as f32 / (rows - 1) as f32]).collect();
        let mats = std::iter::once(Mat::plain([0.6; 3])).chain(skin.map(Mat::plain)).collect();
        Mesh { uv, pos, nor, tri, mats, tri_mat }
    }
}

impl World {
    pub fn misses(&self, film: f64) -> Vec<(String, f64, f64, f32)> {
        self.things.iter().enumerate().filter_map(|(who, th)| {
            let (from, t, by) = th.limb.as_ref()?.misses(film)?;
            let name = self.props.iter().find(|p| p.named && p.who == [who])?.name.trim_start_matches('#').to_string();
            Some((name, from, t, by))
        }).collect()
    }

    pub fn flips(&self, film: f64) -> Vec<(String, f64, V3)> {
        self.things.iter().enumerate().filter_map(|(who, th)| {
            let (t, v) = th.limb.as_ref()?.flips(film)?;
            let name = self.props.iter().find(|p| p.named && p.who == [who]).map_or("<mesh shape=\"limb\">".to_string(), |p| format!("#{}", p.name.trim_start_matches('#')));
            Some((name, t, v))
        }).collect()
    }

    pub(super) fn ties(&mut self, film: f64) -> Result<(), String> {
        for who in 0..self.things.len() {
            let Some(mut l) = self.things[who].limb.clone() else { continue };
            let name = self.props.iter().filter(|p| p.named && p.who == [who]).map(|p| p.name.clone()).next();
            let kind = l.kind();
            let place = name.map_or(format!("<mesh shape=\"{kind}\">"), |n| format!("<mesh shape=\"{kind}\" id=\"{}\">", n.trim_start_matches('#')));
            if self.things[who].ask.as_ref().is_some_and(crate::physics::Ask::moves) {
                return Err(format!("{place} can't fall: its path says where both ends are. Let the thing at its end fall, like path=\"0 3 0, #ball\""));
            }
            let group = |g: &usize| -> Frame { let g = &self.groups[*g]; [g.pos.clone(), g.turn.clone(), g.scale.clone()] };
            let thing = |k: usize| -> Frame { let th = &self.things[k]; [th.pos.clone(), th.turn.clone(), th.scale.clone()] };
            let mine = self.things[who].inside.clone();
            for e in l.ends.iter_mut().chain(l.line.iter_mut().flat_map(|s| &mut s.mid)).chain(l.steps.iter_mut().map(|s| &mut s.end)) {
                let Some(id) = &e.on else { continue };
                let (frames, chain) = if let Some(g) = self.groups.iter().position(|g| g.id.as_ref() == Some(id)) {
                    let inside = self.things.iter().find_map(|th| th.inside.iter().position(|k| *k == g).map(|i| th.inside[i..].to_vec())).unwrap_or(vec![g]);
                    (vec![], inside)
                } else if let Some(k) = self.props.iter().find(|p| p.named && p.name.trim_start_matches('#') == id && p.who.len() == 1).map(|p| p.who[0]) {
                    if self.things[k].limb.is_some() {
                        return Err(format!("{place} path: #{id} is a limb too, and a limb has no place of its own. Let both start from the same thing, or give the second the same formula"));
                    }
                    (vec![thing(k)], self.things[k].inside.clone())
                } else {
                    let known: Vec<String> = self.props.iter().filter(|p| p.named && !p.who.contains(&who)).map(|p| format!("#{}", p.name.trim_start_matches('#'))).collect();
                    let near = crate::known::closest(&format!("#{id}"), &known.iter().map(String::as_str).collect::<Vec<_>>()).map(|k| format!(". Did you mean {k}?"));
                    return Err(format!("{place} path: #{id} is not a thing in this world{}", near.unwrap_or(if known.is_empty() { ": nothing here has an id".into() } else { format!(". Known: {}", known.into_iter().take(8).collect::<Vec<_>>().join(", ")) })));
                };
                let shared = chain.iter().rev().zip(mine.iter().rev()).take_while(|(a, b)| a == b).count();
                let (chain, out) = (&chain[..chain.len() - shared], &mine[..mine.len() - shared]);
                if chain.iter().chain(out).any(|g| self.groups[*g].float) {
                    return Err(format!("{place} path: #{id} and this limb are not in the same floating group, and a limb can't follow the sea from outside. Put both into it"));
                }
                e.frames = frames.into_iter().chain(chain.iter().map(group)).collect();
                e.back = std::iter::once(thing(who)).chain(out.iter().map(group)).collect();
            }
            l.fits(film).map_err(|m| format!("{place} {m}"))?;
            let (pos, nor) = l.bend(0.0);
            let th = &mut self.things[who];
            (th.mesh.pos, th.mesh.nor, th.limb) = (pos, nor, Some(l));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limb(path: &str, long: Option<&str>, bend: &str) -> Limb {
        let (mut l, _) = Limb::read(Some(path), long, Some(bend), "0.3 0.2", Some("#c98a63 0.55"), Some("0.3"), false).unwrap();
        l.fits(4.0).unwrap();
        l
    }

    fn far(a: V3, b: V3) -> f32 {
        dot(sub(a, b), sub(a, b)).sqrt()
    }

    #[test]
    fn a_limb_keeps_its_length_reaches_both_ends_and_bends_to_the_side_it_is_told() {
        let l = limb("0 2 0, {1 + 0.4*sin(t*3)} {2 + 0.8*cos(t*3)} 0.3", Some("1.9"), "0 -1 0");
        for k in 0..120 {
            let t = k as f64 / 30.0;
            let (a, e, b, _) = l.joint(t);
            assert!((far(a, e) - 0.95).abs() < 1e-3 && (far(e, b) - 0.95).abs() < 1e-3, "{t}: {} {}", far(a, e), far(e, b));
            assert!(e[1] < (a[1] + b[1]) / 2.0, "the elbow hangs down at {t}");
            let (pos, nor) = l.bend(t);
            assert!(pos.iter().all(|p| p.iter().all(|v| v.is_finite())) && nor.iter().all(|n| (dot(*n, *n) - 1.0).abs() < 1e-3));
            assert!([a, b].iter().all(|q| pos.iter().map(|p| far(*p, *q)).fold(f32::MAX, f32::min) < 0.16));
            let (lo, hi) = l.bulk(t);
            assert!(pos.iter().all(|p| (0..3).all(|i| p[i] >= lo[i] - 1e-3 && p[i] <= hi[i] + 1e-3)));
        }
    }

    #[test]
    fn the_joint_of_a_limb_never_jumps_to_the_other_side() {
        let steps = |l: &Limb| {
            (0..120).map(|k| {
                let [(a, e, b, _), (c, f, d, _)] = [k, k + 1].map(|k| l.joint(k as f64 / 30.0));
                far(e, f) / far(a, c).max(far(b, d)).max(0.005)
            }).fold(0.0, f32::max)
        };
        let made = |path: &str, long: &str, bend: Option<&str>| {
            let mut l = Limb::read(Some(path), Some(long), bend, "0.16 0.11", None, None, false).unwrap().0;
            l.fits(4.0).unwrap();
            l
        };
        for (path, long) in [
            ("0.34 1.7 0, {0.34 + 0.02*sin(t*3)} 0.95 {0.45*sin(t*3)}", "0.9"),
            ("0.14 0.75 0, 0.14 0.08 {0.3*sin(t*3)}", "0.8"),
            ("0 1 0, {0.7*cos(t*2)} {1 + 0.7*sin(t*2)} 0", "0.9"),
            ("0 1 0, {0.6*sin(t*2)} 1 {0.6*cos(t*2)}", "0.9"),
        ] {
            let l = made(path, long, None);
            assert!(steps(&l) < 3.0, "{path}: {} {:?}", steps(&l), l.side);
            assert!(l.flips(4.0).is_none());
        }
        let l = made("0.34 1.7 0, 0.34 0.95 {0.45*sin(t*3)}", "0.9", Some("0 -1 0"));
        let (_, [x, y, z]) = l.flips(4.0).unwrap();
        assert!(steps(&l) > 3.0);
        let l = made("0.34 1.7 0, 0.34 0.95 {0.45*sin(t*3)}", "0.9", Some(&format!("{x} {y} {z}")));
        assert!(l.flips(4.0).is_none() && steps(&l) < 3.0);
    }

    #[test]
    fn the_end_of_a_limb_goes_from_place_to_place_at_its_times_and_rests_there() {
        let l = limb("0 2 0, 0.5 1 0, 0.5 1.5 0 at 1s, {0.2*t} 1 0 at 2s for 0.5s", Some("2.4"), "0 -1 0");
        for (t, want) in [(0.0, [0.5, 1.0, 0.0]), (1.0, [0.5, 1.0, 0.0]), (1.4, [0.5, 1.5, 0.0]), (2.0, [0.5, 1.5, 0.0]), (2.6, [0.52, 1.0, 0.0]), (3.0, [0.6, 1.0, 0.0])] {
            assert!(far(l.reach(t)[1], want) < 1e-4, "{t}: {:?}", l.reach(t)[1]);
        }
        assert!(l.reach(1.17)[1][2] < -0.02 && l.moves());
        for (path, say) in [("0 0 0, 1 0 0, 2 0 0", "needs its time"), ("0 0 0, 1 0 0, 2 0 0 at 2s, 1 1 0 at 1s", "in order"), ("0 0 0, 1 0 0, 2 0 0 at soon", "soon")] {
            assert!(Limb::read(Some(path), None, None, "0.2", None, None, false).err().unwrap().contains(say), "{path}");
        }
    }

    #[test]
    fn a_strand_is_closed_looks_outwards_and_stays_in_its_box() {
        let (mut l, skin) = Limb::strand(Some("0 0.5 0, 0.6 {0.8 + 0.3*sin(t*2)} 0.2, 1.4 0.3 0.6"), None, "0.3 0.2 0.05", Some("#c98a63 0.5"), Some("0.1 1.5 0.5"), Some("{0.6*t}")).unwrap();
        l.fits(3.0).unwrap();
        assert!(l.moves() && skin.is_some() && l.flips(3.0).is_none() && l.misses(3.0).is_none());
        let m = l.mesh(skin);
        assert!(m.tri_mat.contains(&0) && m.tri_mat.contains(&1));
        for k in 0..30 {
            let (pos, nor) = l.bend(k as f64 / 15.0);
            assert_eq!(pos.len(), m.pos.len());
            let (lo, hi) = l.bulk(k as f64 / 15.0);
            assert!(pos.iter().all(|p| (0..3).all(|i| p[i] >= lo[i] - 1e-3 && p[i] <= hi[i] + 1e-3)));
            let inwards = m.tri.iter().filter(|t| {
                let [a, b, c] = t.map(|k| pos[k as usize]);
                let n = cross(sub(b, a), sub(c, a));
                dot(n, n) > 1e-12 && dot(n, nor[t[0] as usize]) <= 0.0
            }).count();
            assert_eq!(inwards, 0, "{k}");
            let spine = l.spine(k as f64 / 15.0);
            assert!(spine.len() == strand::ROWS + 1 && far(spine[0].0, [0.0, 0.5, 0.0]) < 1e-5 && spine[0].1 == 0.15);
        }
        assert!(Limb::strand(Some("0 0 0"), None, "0.2", None, None, None).err().unwrap().contains("two points or more"));
    }

    #[test]
    fn a_thin_strand_has_few_faces_and_is_as_closed_as_a_thick_one() {
        let made = |size: &str, tip: Option<&str>, curl: Option<&str>| {
            let (mut l, skin) = Limb::strand(Some("0 0.5 0, 0.6 0.8 0.2, 1.4 0.3 0.6, 1 0.2 1"), None, size, tip, Some("0.05 1.2 0.5"), curl).unwrap();
            l.fits(2.0).unwrap();
            (l.mesh(skin), l)
        };
        let (thick, thin, rolled) = (made("0.4 0.1", None, None).0, made("0.065", None, None).0, made("0.065", None, Some("0.8")).0);
        assert!(thin.tri.len() * 3 < thick.tri.len() && rolled.tri.len() > thin.tri.len() * 3 / 2, "{} {} {}", thin.tri.len(), rolled.tri.len(), thick.tri.len());
        for from in ["0.5", "0.5125", "0.33"] {
            let (m, l) = made("0.065", Some(&format!("#c98a63 {from}")), None);
            let (pos, nor) = l.bend(0.7);
            assert!(pos.len() == m.pos.len() && m.uv.len() == pos.len());
            let share = m.tri_mat.iter().filter(|k| **k == 1).count() as f32 / m.tri_mat.len() as f32;
            assert!((share - (1.0 - from.parse::<f32>().unwrap())).abs() < 0.05, "{from}: {share}");
            for t in &m.tri {
                let [a, b, c] = t.map(|k| pos[k as usize]);
                let n = cross(sub(b, a), sub(c, a));
                assert!(dot(n, n) < 1e-14 || dot(n, nor[t[0] as usize]) > 0.0);
            }
            let out = l.hoops(0.7).iter().map(|(p, _, r, _)| pos.iter().map(|q| far(*p, *q)).fold(f32::MAX, f32::min) - r).fold(0.0, f32::max);
            assert!(out < 0.03, "{out}");
        }
    }

    #[test]
    fn a_strand_gets_its_sides_from_how_large_it_looks() {
        let sides = |k: f32, near: f32, size: f32| {
            let n = |v: f32| v * k;
            let html = format!(r##"<world camera="0 {} {}" look="0 {} 0"><mesh shape="strand" path="{} {} 0, 0 {} 0, {} {} 0" size="{}" color="#c33"></mesh></world>"##, n(1.0), n(near), n(1.0), n(-1.0), n(1.0), n(1.3), n(1.0), n(1.0), n(size));
            let page = scraper::Html::parse_fragment(&html);
            let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
            let w = super::super::read(e, std::path::Path::new("."), 2.0, (1080, 1080, 30.0), &[]).unwrap();
            let th = &w.things[0];
            let (sides, rows) = th.limb.as_ref().unwrap().drawn();
            assert!(th.mesh.tri.len() == (rows.len() - 1) * sides * 2 && th.mesh.pos.len() == rows.len() * (sides + 1) && th.mesh.uv.len() == th.mesh.pos.len());
            assert!(th.mesh.mats[0].color[0] > th.mesh.mats[0].color[1] * 2.0, "the colour stays");
            sides
        };
        let by_distance = [40.0, 10.0, 2.4, 1.2, 0.3].map(|near| sides(1.0, near, 0.07));
        assert_eq!(by_distance, [10, 10, 14, 20, 28]);
        assert_eq!([8.0, 1.2].map(|near| sides(0.05, near, 0.07)), [8.0, 1.2].map(|near| sides(1.0, near, 0.07)));
        assert_eq!(sides(1.0, 40.0, 0.4), 10);
        assert_eq!(sides(0.05, 4.0, 0.4), sides(1.0, 4.0, 0.4));
    }

    #[test]
    fn the_skin_of_a_limb_looks_outwards_and_changes_colour_where_it_is_told() {
        let l = limb("0 2 0, 1.2 1.6 0.3", Some("1.6"), "0 -1 0");
        let m = l.mesh(Some([0.5; 3]));
        for t in &m.tri {
            let [a, b, c] = t.map(|k| m.pos[k as usize]);
            let n = cross(sub(b, a), sub(c, a));
            if dot(n, n) > 1e-12 {
                assert!(dot(n, m.nor[t[0] as usize]) > 0.0, "{t:?}");
            }
        }
        assert!(m.mats.len() == 2 && m.tri_mat.contains(&0) && m.tri_mat.contains(&1));
    }

    #[test]
    fn a_limb_folded_onto_one_point_or_along_its_own_side_is_still_whole() {
        for (path, bend) in [("0 1 0, 0 1 0", "0 -1 0"), ("0 2 0, 0 1 0", "0 -1 0"), ("0 0 0, {t - 2} 0 0", "1 0 0"), ("0 0 0, 1 0 0", "0 0 0")] {
            let l = limb(path, Some("2.2"), bend);
            for k in 0..40 {
                assert!(l.bend(k as f64 / 10.0).0.iter().flatten().all(|v| v.is_finite()), "{path}");
            }
        }
    }
}
