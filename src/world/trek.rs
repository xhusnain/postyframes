use super::{Num, Spin, V3, World, add, dot, mul, sub};
use std::sync::Arc;

const FPS: f64 = 60.0;
const FOOT: V3 = [0.075, 0.045, 0.0];
const SEATED: f32 = 0.325;
const LEAN: f32 = 24.0;
pub const TOLD: &str = "goes=\"#step-1, #step-2 at 1.7s, #step-3 at 2.5s, sit #bike at 4s\" is where somebody stands, one after the other: on top of a thing or at a place, 1.2 0 0.5. at is when they leave for it, for 0.8s how long they take. sit before it: on its seat";

struct Ridden {
    name: &'static str,
    seat: V3,
    pedals: Option<(&'static str, [V3; 2])>,
    grips: Option<[V3; 2]>,
}

const RIDDEN: [Ridden; 1] = [Ridden { name: "bicycle", seat: [-0.41, 1.3, 0.0], pedals: Some(("crank", [[0.0, -0.15, 0.16], [0.0, 0.21, -0.16]])), grips: Some([[0.49, 1.44, 0.35], [0.49, 1.44, -0.35]]) }];

#[derive(Clone)]
enum Goal {
    On(String),
    At(V3),
}

#[derive(Clone)]
struct Said {
    to: Goal,
    sits: bool,
    at: f64,
    long: Option<f64>,
}

#[derive(Clone)]
pub struct Goes {
    tall: f32,
    stops: Vec<Said>,
    turns: bool,
    leans: bool,
    heads: bool,
    hands: [bool; 2],
}

struct Hook {
    thing: Option<usize>,
    chain: Vec<usize>,
    at: V3,
}

struct Stop {
    at: f64,
    long: f64,
    sits: bool,
    place: Hook,
    feet: Option<[Hook; 2]>,
    grips: Option<[Hook; 2]>,
    front: f32,
    floor: f32,
    beside: f32,
}

#[derive(Clone, Copy)]
struct Pose {
    at: V3,
    yaw: f32,
    feet: [V3; 2],
    seated: f32,
    lift: f32,
    swing: f32,
}

fn soft(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn part(u: f32, from: f32, to: f32) -> f32 {
    ((u - from) / (to - from)).clamp(0.0, 1.0)
}

fn mix(a: V3, b: V3, k: f32) -> V3 {
    add(a, mul(sub(b, a), k))
}

fn turn(yaw: f32, v: V3) -> V3 {
    let (s, c) = yaw.to_radians().sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}

fn toward(a: f32, b: f32, k: f32) -> f32 {
    a + ((b - a + 540.0).rem_euclid(360.0) - 180.0) * k
}

fn flat(d: V3) -> f32 {
    d[0].hypot(d[2])
}

fn arc(u: f32) -> f32 {
    (u.clamp(0.0, 1.0) * std::f32::consts::PI).sin()
}

impl Goes {
    pub fn read(text: &str, free: &str, tall: f32) -> Result<Goes, String> {
        let mut stops: Vec<Said> = vec![];
        for (i, said) in text.split(',').map(str::trim).filter(|s| !s.is_empty()).enumerate() {
            let time = |v: &str| crate::style::seconds(v.trim()).map_err(|m| format!("goes: \"{said}\": {m}"));
            let (to, when) = said.split_once(" at ").map_or((said, None), |(a, b)| (a.trim(), Some(b)));
            let (at, long) = match when {
                None if i == 0 => (0.0, None),
                None => return Err(format!("goes: \"{said}\" needs its time, like {said} at 2s: only the first place is there from the start. {TOLD}")),
                Some(w) => {
                    let (at, long) = w.split_once(" for ").map_or((w, None), |(a, b)| (a, Some(b)));
                    (if i == 0 { 0.0 } else { time(at)? }, long.map(time).transpose()?.map(|l| l.max(0.1)))
                }
            };
            if let Some(last) = stops.last().filter(|s| at <= s.at && i > 1) {
                return Err(format!("goes: \"{said}\" comes after one at {} s. Write the times in order", last.at));
            }
            let (sits, to) = to.strip_prefix("sit ").map_or((false, to), |t| (true, t.trim()));
            let to = match to.strip_prefix('#') {
                Some(id) if !id.contains(char::is_whitespace) => Goal::On(id.to_string()),
                _ => {
                    let n: Vec<f32> = to.split_whitespace().filter_map(|v| v.parse().ok()).collect();
                    let [x, y, z] = n[..] else { return Err(format!("goes: \"{said}\" is neither a thing (#step) nor a place (1.2 0 0.5). {TOLD}")) };
                    Goal::At([x, y, z])
                }
            };
            stops.push(Said { to, sits, at, long });
        }
        if stops.is_empty() {
            return Err(format!("goes is empty. {TOLD}"));
        }
        let free: Vec<&str> = free.split_whitespace().collect();
        let own = |k: &str| free.contains(&k);
        Ok(Goes { tall, stops, turns: own("turn"), leans: own("lean"), heads: own("head"), hands: [own("right-hand"), own("left-hand")] })
    }
}

impl World {
    fn group_now(&self, g: usize, t: f64) -> [V3; 3] {
        let g = &self.groups[g];
        [&g.pos, &g.turn, &g.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)))
    }

    fn hooked(&self, h: &Hook, t: f64) -> V3 {
        let own = h.thing.map_or(h.at, |k| {
            let th = &self.things[k];
            let [pos, turn, sc] = [&th.pos, &th.turn, &th.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)));
            add(Spin::new(turn).turn([0, 1, 2].map(|i| h.at[i] * sc[i])), pos)
        });
        h.chain.iter().fold(own, |p, g| { let [pos, turn, sc] = self.group_now(*g, t); add(Spin::new(turn).turn([0, 1, 2].map(|i| p[i] * sc[i])), pos) })
    }

    fn unhooked(&self, thing: Option<usize>, chain: &[usize], t: f64, p: V3) -> V3 {
        let back = |p: V3, [pos, turn, sc]: [V3; 3]| {
            let (d, spin) = (sub(p, pos), Spin::new(turn));
            let out = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| dot(spin.turn(e), d));
            [0, 1, 2].map(|i| if sc[i].abs() > 1e-6 { out[i] / sc[i] } else { out[i] })
        };
        let p = chain.iter().rev().fold(p, |p, g| back(p, self.group_now(*g, t)));
        thing.map_or(p, |k| { let th = &self.things[k]; back(p, [&th.pos, &th.turn, &th.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)))) })
    }

    fn chain_of(&self, id: &str) -> Option<(Option<usize>, Vec<usize>, Vec<usize>)> {
        if let Some(g) = self.groups.iter().position(|g| g.id.as_deref() == Some(id)) {
            let chain = self.things.iter().find_map(|th| th.inside.iter().position(|k| *k == g).map(|i| th.inside[i..].to_vec()))?;
            return Some((None, chain, (0..self.things.len()).filter(|k| self.things[*k].inside.contains(&g)).collect()));
        }
        let k = self.props.iter().find(|p| p.named && p.name.trim_start_matches('#') == id && p.who.len() == 1)?.who[0];
        Some((Some(k), self.things[k].inside.clone(), vec![k]))
    }

    fn top_of(&self, who: &[usize], t: f64) -> Option<(V3, f32)> {
        let all: Vec<[V3; 3]> = self.triangles(who, t).into_iter().map(|w| w.1).collect();
        let (lo, hi) = super::way::reach(&all.iter().flatten().copied().collect::<Vec<_>>());
        if all.is_empty() {
            return None;
        }
        let (x, z) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
        let high = all.iter().filter_map(|[a, b, c]| {
            let whole = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
            let u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / whole;
            let v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / whole;
            (whole.abs() > 1e-9 && u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001).then(|| a[1] + (b[1] - a[1]) * u + (c[1] - a[1]) * v)
        }).fold(f32::MIN, f32::max);
        Some(([x, if high > f32::MIN { high } else { hi[1] }, z], lo[1]))
    }

    fn stop_of(&self, me: &str, s: &Said, long: f64, seen: f64) -> Result<Stop, String> {
        let base = |place: Hook, floor: f32| Stop { at: s.at, long, sits: s.sits, place, feet: None, grips: None, front: 0.0, floor, beside: 0.0 };
        let id = match &s.to {
            Goal::At(p) => return Ok(base(Hook { thing: None, chain: vec![], at: *p }, 0.0)),
            Goal::On(id) => id,
        };
        let Some((thing, chain, who)) = self.chain_of(id).filter(|c| !c.2.is_empty()) else {
            let known: Vec<String> = self.props.iter().filter(|p| p.named && !p.name.trim_start_matches('#').starts_with(me)).map(|p| format!("#{}", p.name.trim_start_matches('#'))).collect();
            let near = crate::known::closest(&format!("#{id}"), &known.iter().map(String::as_str).collect::<Vec<_>>()).map_or(String::new(), |k| format!(". Did you mean {k}?"));
            return Err(format!("<person id=\"{me}\"> goes: #{id} is not a thing in this world{near}"));
        };
        let (top, low) = self.top_of(&who, seen).ok_or_else(|| format!("<person id=\"{me}\"> goes: #{id} has no surface to stand on"))?;
        let ridden = self.groups.iter().find(|g| g.id.as_ref() == Some(id)).and_then(|g| g.thing.as_deref()).and_then(|n| RIDDEN.iter().find(|r| r.name == n)).filter(|_| s.sits);
        let here = |at: V3| Hook { thing, chain: chain.clone(), at };
        let ready = self.groups.iter().find(|g| g.id.as_ref() == Some(id)).filter(|_| s.sits);
        let known = ready.and_then(|g| g.thing.as_deref()).and_then(|n| crate::things::solids().into_iter().find(|x| x.name == n)).filter(|x| x.nose || x.front != "+x").map(|x| x.front);
        let front = match known.or(ready.and_then(|g| g.front.as_deref())).unwrap_or("+z") {
            "+x" => 90.0,
            "-x" => -90.0,
            "-z" => 180.0,
            _ => 0.0,
        };
        let Some(r) = ridden else {
            return Ok(Stop { front, ..base(here(self.unhooked(thing, &chain, seen, top)), low) });
        };
        let feet = r.pedals.as_ref().and_then(|(part, at)| {
            let (_, chain, _) = self.chain_of(&format!("{id}-{part}"))?;
            Some(at.map(|at| Hook { thing: None, chain: chain.clone(), at }))
        });
        Ok(Stop { front, feet, grips: r.grips.map(|g| g.map(here)), ..base(here(r.seat), low) })
    }

    fn front_of(&self, s: &Stop, t: f64) -> f32 {
        let ahead = turn(s.front, [0.0, 0.0, 1.0]);
        let [a, b] = [[0.0; 3], ahead].map(|at| self.hooked(&Hook { thing: s.place.thing, chain: s.place.chain.clone(), at }, t));
        let d = sub(b, a);
        d[0].atan2(d[2]).to_degrees()
    }

    fn stands_at(&self, s: &Stop, t: f64, tall: f32, yaw: f32) -> Pose {
        let p = self.hooked(&s.place, t);
        let yaw = if s.sits || s.beside != 0.0 { self.front_of(s, t) } else { yaw };
        let side = |k: usize| if k == 0 { -FOOT[0] } else { FOOT[0] };
        if !s.sits {
            let feet = [0, 1].map(|k| add(p, turn(yaw, [side(k) * tall, FOOT[1] * tall, 0.0])));
            return Pose { at: p, yaw, feet, seated: 0.0, lift: 0.0, swing: 0.0 };
        }
        let down = (p[1] - 0.36 * tall).max(s.floor.min(p[1])) + FOOT[1] * tall;
        let feet = [0, 1].map(|k| s.feet.as_ref().map_or_else(|| { let f = add(p, turn(yaw, [side(k) * tall, 0.0, 0.27 * tall])); [f[0], down, f[2]] }, |f| self.hooked(&f[k], t)));
        Pose { at: [p[0], p[1] - SEATED * tall, p[2]], yaw, feet, seated: 1.0, lift: 0.0, swing: 0.0 }
    }

    fn between(&self, a: &Pose, b: &Pose, u: f32, tall: f32, strides: usize, over: bool, ways: Option<f32>) -> Pose {
        let d = sub(b.at, a.at);
        let head = ways.map_or(b.yaw, |w| if b.seated > 0.0 { toward(w, b.yaw, soft(part(u, 0.3, 1.0))) } else { w });
        let yaw = toward(a.yaw, head, soft(u / 0.35));
        let seated = a.seated + (b.seated - a.seated) * soft(u);
        if strides == 0 {
            let fly = part(u, 0.2, 0.82);
            let calm = if over { 1.0 } else { 1.0 - 0.7 * a.seated.max(b.seated) };
            let high = (0.12 * tall + d[1].abs() * 0.12 + flat(d) * 0.08) * calm * 4.0 * fly * (1.0 - fly);
            let rise = if d[1] >= 0.0 { 1.0 - (1.0 - fly).powi(2) } else { fly * fly };
            let trip = |from: V3, to: V3, k: f32| { let (k, r) = (part(u, 0.2 + k, 0.82).min(1.0), rise); [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * r + high, from[2] + (to[2] - from[2]) * k] };
            let dip = 0.075 * tall * (arc(part(u, 0.0, 0.26)) * (1.0 - a.seated) + arc(part(u, 0.78, 1.0)) * (1.0 - b.seated));
            let mut at = trip(a.at, b.at, 0.0);
            at[1] -= dip;
            let feet = [0, 1].map(|k| { let mut f = trip(a.feet[k], b.feet[k], 0.03 * k as f32); f[1] += 0.06 * tall * arc(fly); f });
            return Pose { at, yaw, feet, seated, lift: arc(part(u, 0.12, 0.88)), swing: 0.0 };
        }
        let n = strides as f32;
        let mut feet = a.feet;
        for j in 0..=strides {
            let k = j % 2;
            let v = part(u, j as f32 / (n + 1.0), (j + 1) as f32 / (n + 1.0));
            if v <= 0.0 {
                break;
            }
            let last = if j == 0 { 0.0 } else { (j as f32 - 1.0) / n };
            let next = ((j as f32 + 1.0) / n).min(1.0);
            let (over, up) = if d[1] > 0.02 { (soft(part(v, 0.15, 1.0)), soft(v * 1.6)) } else if d[1] < -0.02 { (soft(part(v, 0.0, 0.85)), soft((v - 0.375) * 1.6)) } else { (soft(v), soft(v)) };
            let (from, to) = (mix(a.feet[k], b.feet[k], last), mix(a.feet[k], b.feet[k], next));
            feet[k] = [from[0] + (to[0] - from[0]) * over, from[1] + (to[1] - from[1]) * up + 0.07 * tall * arc(v), from[2] + (to[2] - from[2]) * over];
        }
        let ease = if strides == 1 { soft(part(u, 0.1, 0.95)) } else { let r = 0.15; let w = if u < r { u * u / (2.0 * r) } else if u > 1.0 - r { 1.0 - r - (1.0 - u).powi(2) / (2.0 * r) } else { u - r / 2.0 }; w / (1.0 - r) };
        let mut at = mix(a.at, b.at, ease);
        at[1] = a.at[1] + d[1] * soft(part(u, 0.25, 0.95)) - 0.012 * tall * arc(u);
        let beat = (u * (n + 1.0) * std::f32::consts::PI).sin() * arc((u * 3.0).min(0.5).min((1.0 - u) * 3.0));
        Pose { at, yaw, feet, seated, lift: 0.0, swing: beat }
    }

    fn mounts(&self, a: &Pose, b: &Pose, u: f32, tall: f32, side: f32) -> Pose {
        let near = usize::from(side < 0.0);
        let mut at = mix(a.at, b.at, soft(part(u, 0.22, 0.85)));
        at[1] += 0.05 * tall * arc(part(u, 0.22, 1.0));
        let mut feet = a.feet;
        for (k, foot) in feet.iter_mut().enumerate() {
            let v = if k == near { part(u, 0.0, 0.34) } else { part(u, 0.3, 0.95) };
            *foot = mix(a.feet[k], b.feet[k], soft(v));
            let over = if k == near { [0.0, 0.05 * tall, 0.0] } else { add(turn(b.yaw, [0.0, 0.0, -0.26 * tall]), [0.0, 0.42 * tall, 0.0]) };
            *foot = add(*foot, mul(over, arc(v)));
        }
        Pose { at, yaw: toward(a.yaw, b.yaw, soft(u * 3.0)), feet, seated: soft(part(u, 0.3, 0.9)), lift: 0.0, swing: 0.0 }
    }

    fn lowers(&self, a: &Pose, b: &Pose, u: f32, tall: f32) -> Pose {
        let k = soft(part(u, 0.15, 1.0));
        let feet = [0, 1].map(|i| add(mix(a.feet[i], b.feet[i], soft(part(u, 0.3 * i as f32, 0.4 + 0.3 * i as f32))), [0.0, 0.025 * tall * arc(part(u, 0.3 * i as f32, 0.4 + 0.3 * i as f32)), 0.0]));
        Pose { at: mix(a.at, b.at, k), yaw: toward(a.yaw, b.yaw, k), feet, seated: k, lift: 0.0, swing: 0.0 }
    }

    fn beside(&self, s: &Stop, last: &Stop, tall: f32) -> Option<Stop> {
        let from = self.hooked(&last.place, s.at);
        let here = |at: V3| Hook { thing: s.place.thing, chain: s.place.chain.clone(), at };
        if s.grips.is_none() {
            let seat = self.hooked(&s.place, s.at);
            let high = (seat[1] - s.floor) / tall;
            if !s.sits || last.sits || !(0.1..0.5).contains(&high) || (from[1] - s.floor).abs() > 0.34 * tall {
                return None;
            }
            let mut spot = add(seat, turn(self.front_of(s, s.at), [0.0, 0.0, 0.36 * tall]));
            spot[1] = s.floor;
            return Some(Stop { at: s.at, long: 0.1, sits: false, place: here(self.unhooked(s.place.thing, &s.place.chain, s.at, spot)), feet: None, grips: None, front: s.front, floor: s.floor, beside: 1.0 });
        }
        let to = self.unhooked(s.place.thing, &s.place.chain, s.at, from);
        let side = if to[2] < -0.05 { -1.0 } else { 1.0 };
        Some(Stop { at: s.at, long: 0.1, sits: false, place: here([s.place.at[0] + 0.1, 0.0, side * 0.52]), feet: None, grips: None, front: s.front, floor: s.floor, beside: side })
    }

    fn trek(&self, goes: &Goes, own: &[Num], t: f64, stops: &[Stop]) -> Pose {
        let tall = goes.tall;
        let given = goes.turns.then(|| own[1].at(t));
        let way = |k: usize| -> f32 {
            let (a, b) = (self.hooked(&stops[k - 1].place, stops[k].at), self.hooked(&stops[k].place, stops[k].at + stops[k].long));
            let d = sub(b, a);
            if flat(d) > 0.02 * tall { d[0].atan2(d[2]).to_degrees() } else { 0.0 }
        };
        let faces = |k: usize| given.unwrap_or_else(|| if k > 0 { way(k) } else if stops.len() > 1 { way(1) } else { 0.0 });
        let now = stops.iter().rposition(|s| s.at <= t).unwrap_or(0);
        if now == 0 || t >= stops[now].at + stops[now].long {
            let rest = (t - stops[now].at - stops[now].long) as f32;
            let left = stops.get(now + 1).map(|n| (n.at - t) as f32);
            let long = left.is_none_or(|l| l + rest > 1.8);
            let yaw = if now > 0 && long && given.is_none() { toward(way(now), 0.0, soft(part(rest, 0.25, 0.95)) * left.map_or(1.0, |l| soft(part(l, 0.0, 0.6)))) } else { faces(now) };
            return self.stands_at(&stops[now], t, tall, yaw);
        }
        let s = &stops[now];
        let u = ((t - s.at) / s.long) as f32;
        let (a, b) = (self.stands_at(&stops[now - 1], t, tall, faces(now - 1)), self.stands_at(s, t, tall, faces(now)));
        if stops[now - 1].beside != 0.0 && s.sits {
            return if s.grips.is_some() { self.mounts(&a, &b, u, tall, stops[now - 1].beside) } else { self.lowers(&a, &b, u, tall) };
        }
        let mut pose = self.between(&a, &b, u, tall, self.strides_of(&stops[now - 1], s, tall), s.grips.is_some() || stops[now - 1].grips.is_some(), given.is_none().then(|| way(now)));
        if s.beside != 0.0 {
            pose.yaw = toward(pose.yaw, b.yaw, soft(part(u, 0.65, 1.0)));
        }
        pose
    }

    fn strides_of(&self, a: &Stop, b: &Stop, tall: f32) -> usize {
        let d = sub(self.hooked(&b.place, b.at + b.long), self.hooked(&a.place, b.at));
        match (flat(d) / tall, d[1] / tall) {
            _ if a.sits || b.sits => 0,
            (far, rise) if rise.abs() <= 0.03 => ((far / 0.38).ceil() as usize).max(1),
            (far, rise) if far <= 0.55 && rise.abs() <= 0.34 => 1,
            _ => 0,
        }
    }

    fn pace(&self, strides: usize, tall: f32) -> f64 {
        (tall as f64 / 1.75).sqrt() * match strides { 0 => 0.6, 1 => 0.75, n => 0.36 * (n + 1) as f64 }
    }

    pub(super) fn treks(&mut self, film: f64) -> Result<(), String> {
        for g in 0..self.groups.len() {
            let (Some(goes), Some(me)) = (self.groups[g].goes.clone(), self.groups[g].id.clone()) else { continue };
            let outer = self.things.iter().find_map(|th| th.inside.iter().position(|k| *k == g).map(|i| th.inside[i + 1..].to_vec())).unwrap_or_default();
            let mut stops: Vec<Stop> = vec![];
            for (k, s) in goes.stops.iter().enumerate() {
                let next = goes.stops.get(k + 1).map_or(film.max(s.at + 0.2), |n| n.at);
                let first = self.stop_of(&me, s, 0.6, s.at)?;
                let long = match (s.long, stops.last()) {
                    (_, None) => 0.0,
                    (Some(l), _) => l,
                    (None, Some(last)) => {
                        let n = self.strides_of(last, &first, goes.tall);
                        self.pace(n, goes.tall) * if n == 0 && s.sits { 1.5 } else { 1.0 }
                    }
                }.min((next - s.at).max(0.1));
                let mut stop = self.stop_of(&me, s, long, s.at + long)?;
                let way = stops.last().and_then(|last| { let mut b = self.beside(&stop, last, goes.tall)?; b.long = self.pace(self.strides_of(last, &b, goes.tall), goes.tall); Some(b) });
                if let Some(mut b) = way {
                    let (walk, mount) = (b.long, self.pace(0, goes.tall) * if stop.grips.is_some() { 2.0 } else { 1.5 });
                    let whole = s.long.unwrap_or(walk + mount).min((next - s.at).max(0.1));
                    b.long = whole * walk / (walk + mount);
                    (stop.at, stop.long) = (s.at + b.long, whole - b.long);
                    stops.push(b);
                }
                stops.push(stop);
            }
            let own = self.groups[g].turn.clone();
            let many = (film * FPS).ceil() as usize + 1;
            let mut rows: Vec<Vec<(f64, f32)>> = vec![Vec::with_capacity(many); 18];
            let mut last = None;
            for i in 0..many {
                let t = i as f64 / FPS;
                let mut p = self.trek(&goes, &own, t, &stops);
                if let Some(was) = last {
                    p.yaw = toward(was, p.yaw, 1.0);
                }
                last = Some(p.yaw);
                let mut out: Vec<f32> = vec![];
                let inner = |v: V3| self.unhooked(None, &outer, t, v);
                out.extend(inner(p.at));
                let ahead = sub(inner(add(p.at, turn(p.yaw, [0.0, 0.0, 1.0]))), inner(p.at));
                out.push(if outer.is_empty() { p.yaw } else { ahead[0].atan2(ahead[2]).to_degrees() });
                let bars = stops.iter().enumerate().filter_map(|(k, s)| Some((k, s.grips.as_ref()?))).find(|(k, _)| { let s = &stops[*k]; t >= s.at && stops.get(k + 1).is_none_or(|n| t < n.at + n.long) });
                out.push(if bars.is_some() { LEAN * p.seated } else { 0.0 });
                p.feet.iter().for_each(|f| out.extend(inner(*f)));
                for k in 0..2 {
                    let side = if k == 0 { -1.0 } else { 1.0 };
                    let rest = [side * (0.185 + 0.1 * p.lift), 0.37 + 0.22 * p.lift, 0.05 + 0.1 * p.swing * side + 0.16 * p.seated * (1.0 - p.lift)];
                    let rest = add(p.at, turn(p.yaw, mul(rest, goes.tall)));
                    let hand = bars.map_or(rest, |(_, g)| mix(rest, self.hooked(&g[k], t), soft(part(p.seated, 0.55, 1.0))));
                    out.extend(inner(hand));
                }
                out.push(out[4] * -0.85);
                out.into_iter().enumerate().for_each(|(c, v)| rows[c].push((t, v)));
            }
            for w in 1..many {
                let (a, b) = (rows[3][w - 1].1, rows[3][w].1);
                rows[3][w].1 = toward(a, b, 1.0);
            }
            let rows: Vec<Num> = rows.into_iter().map(|r| Num::Row(Arc::new(r), FPS)).collect();
            let three = |k: usize| rows[k..k + 3].to_vec();
            (self.groups[g].pos, self.groups[g].turn[1]) = (three(0), rows[3].clone());
            if let Some(b) = self.groups.iter_mut().find(|b| b.id.as_deref() == Some(&format!("{me}-body"))).filter(|_| !goes.leans) {
                b.turn[0] = rows[4].clone();
            }
            if let Some(b) = self.groups.iter_mut().find(|b| b.id.as_deref() == Some(&format!("{me}-head"))).filter(|_| !goes.heads && !goes.leans) {
                b.turn[0] = rows[17].clone();
            }
            for (k, part) in ["right-leg", "left-leg", "right-arm", "left-arm"].into_iter().enumerate() {
                let name = format!("{me}-{part}");
                let who = self.props.iter().find(|p| p.named && p.name.trim_start_matches('#') == name).and_then(|p| p.who.first().copied());
                if let Some(l) = who.filter(|_| k < 2 || !goes.hands[k - 2]).and_then(|w| self.things[w].limb.as_mut()) {
                    l.lead(three(5 + 3 * k));
                }
            }
        }
        Ok(())
    }
}
