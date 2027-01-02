use crate::{mouth::{Mouth, Speech}, style::Color};
use std::{
    cell::RefCell,
    f64::consts::PI,
    sync::atomic::{AtomicU64, Ordering},
};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Circle, Ellipse, Line, Point, RoundedRect, Shape, Stroke, Vec2, stroke};

mod spin;
use spin::{Facing, Spin};

pub const LOOKS: [&str; 6] = ["short", "long", "bun", "curly", "beard", "hijab"];
pub const DEEDS: [&str; 18] = ["stand", "walk", "hurry", "run", "sit", "wave", "point", "reach", "hold", "mop", "phone", "talk", "say", "cheer", "nod", "think", "twirl", "turn"];
pub const OWN: &str = "x y size does look skin hair top legs shoes apron sleeves faces head wears face";
const FACE: &str = "M-.43 -.08C-.43 -.4 -.24 -.54 0 -.54C.24 -.54 .43 -.4 .43 -.08C.43 .28 .25 .5 0 .5C-.25 .5 -.43 .28 -.43 -.08Z";
const TALL: f64 = 6.86;
const THIGH: f64 = 1.56;
const SHIN: f64 = 1.5;
const UPPER: f64 = 1.18;
const FORE: f64 = 1.02;
const ANKLE: f64 = 0.26;
const APART: f64 = 0.49;
const RAMP: f64 = 0.5;
const SIT: f64 = 0.85;
const SEAT: f64 = 1.38;
const UNDER: f64 = 0.34;
const BACK: f64 = 1.25;

type Fingers = [(f64, f64); 5];
const REST: Fingers = [(3.0, 0.29), (0.0, 0.33), (-3.0, 0.3), (-7.0, 0.24), (24.0, 0.25)];
const OPEN: Fingers = [(8.0, 0.315), (2.0, 0.35), (-5.0, 0.325), (-13.0, 0.26), (44.0, 0.27)];
const FIST: Fingers = [(2.0, 0.1), (0.0, 0.115), (-2.0, 0.1), (-5.0, 0.075), (-38.0, 0.2)];
const POINT: Fingers = [(3.0, 0.37), (0.0, 0.115), (-2.0, 0.1), (-5.0, 0.075), (-38.0, 0.2)];
const KNUCKLES: [(f64, f64, f64); 5] = [(0.135, 0.28, 0.13), (0.04, 0.3, 0.135), (-0.06, 0.295, 0.13), (-0.152, 0.265, 0.115), (0.1, 0.1, 0.16)];

#[derive(Clone, Copy)]
struct Arm {
    up: f64,
    bend: f64,
    hand: Fingers,
}

#[derive(Clone, Copy)]
struct Leg {
    hip: f64,
    knee: f64,
    foot: f64,
    toe: f64,
}

#[derive(Clone, Copy)]
struct Pose {
    hip: Point,
    lean: f64,
    view: f64,
    front: f64,
    head: f64,
    legs: [Leg; 2],
    arms: [Arm; 2],
    phone: f64,
    talk: f64,
    says: Option<Mouth>,
    stress: f64,
    lid: f64,
    breath: f64,
    sat: f64,
    hot: f64,
    drip: f64,
    curl: f64,
    wow: f64,
    t: f64,
    facing: Facing,
}

pub const WORN: [(&str, &str); 7] = [("headphones", "#2b2f3a"), ("glasses", "#2b1a14"), ("cap", "#c8421f"), ("beanie", "#3f6f8f"), ("helmet", "#f2b632"), ("chefhat", "#fffaf0"), ("strawhat", "#e8c47a")];
const EYES: [(f64, f64); 2] = [(-0.16, -0.01), (0.16, -0.01)];
pub const FACES: [(&str, f64, f64); 4] = [("calm", 0.3, 0.0), ("smile", 1.9, 0.0), ("sad", -1.3, 0.0), ("wow", 0.6, 1.0)];

#[derive(Debug)]
struct Worn {
    kind: usize,
    color: Color,
    from: f64,
    to: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Deed {
    Wave,
    Point(Point),
    Reach(Point),
    Hold,
    Mop,
    Phone,
    Talk,
    Say,
    Cheer,
    Nod,
    Think,
}

#[derive(Debug)]
struct Trip {
    start: f64,
    time: f64,
    from: f64,
    to: f64,
    steps: usize,
    run: bool,
    hurry: bool,
}

#[derive(Debug)]
struct Act {
    deed: Deed,
    start: f64,
    end: f64,
}

#[derive(Debug)]
struct Seat {
    start: f64,
    end: f64,
    high: f64,
}

#[derive(Debug)]
pub struct Person {
    id: u64,
    foot: Point,
    unit: f64,
    look: usize,
    short: bool,
    apron: bool,
    colors: [Color; 6],
    trips: Vec<Trip>,
    acts: Vec<Act>,
    turns: Vec<(f64, f64)>,
    spins: Vec<Spin>,
    seats: Vec<Seat>,
    pub deeds: Vec<(String, f64)>,
    speech: Option<Speech>,
    front: bool,
    large: f64,
    worn: Vec<Worn>,
    moods: Vec<(usize, f64)>,
}

pub struct Part {
    pub path: BezPath,
    pub fill: Option<Color>,
    pub stroke: Option<Color>,
    pub width: f64,
    pub opacity: f64,
}

pub fn soft(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

fn down(a: f64) -> Vec2 {
    Vec2::new(a.to_radians().sin(), a.to_radians().cos())
}

fn turned(p: Point, a: f64) -> Vec2 {
    let (s, c) = a.to_radians().sin_cos();
    Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

pub fn darker(c: Color, k: f64) -> Color {
    let [r, g, b, a] = c.components;
    let k = 1.0 - k as f32;
    let [r, g, b] = [r, g, b].map(|v| (v * k).min(1.0));
    Color::new([r, g, b, a])
}

pub fn shaded(c: Color, k: f64) -> Color {
    let [r, g, b, a] = c.components;
    let k = k as f32;
    Color::new([r * (1.0 - 0.5 * k), g * (1.0 - 1.1 * k), b * (1.0 - 1.5 * k), a])
}

fn area(p: &[Point]) -> f64 {
    (0..p.len()).map(|i| p[i].to_vec2().cross(p[(i + 1) % p.len()].to_vec2())).sum()
}

pub fn round(p: &[Point]) -> BezPath {
    let mut p = p.to_vec();
    if area(&p) < 0.0 {
        p.reverse();
    }
    let n = p.len();
    let mut b = BezPath::new();
    b.move_to(p[0]);
    for i in 0..n {
        let (a, s, e, z) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n], p[(i + 2) % n]);
        b.curve_to(s + (e - a) / 6.0, e - (z - s) / 6.0, e);
    }
    b.close_path();
    b
}

pub fn flat(p: &[Point]) -> BezPath {
    let mut p = p.to_vec();
    if area(&p) < 0.0 {
        p.reverse();
    }
    let mut b = BezPath::new();
    b.move_to(p[0]);
    p[1..].iter().for_each(|q| b.line_to(*q));
    b.close_path();
    b
}

fn along(b: &mut BezPath, p: &[Point]) {
    for i in 0..p.len() - 1 {
        let (a, s, e, z) = (p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(p.len() - 1)]);
        b.curve_to(s + (e - a) / 6.0, e - (z - s) / 6.0, e);
    }
}

fn svg(d: &str) -> BezPath {
    BezPath::from_svg(d).unwrap_or_default()
}

fn bone(s: Point, e: Point, w: Point, bend: f64) -> Vec<Point> {
    let (a, b) = (s.distance(e), e.distance(w));
    let r = bend * a.min(b);
    let (p, q) = (e + (s - e) * (r / a), e + (w - e) * (r / b));
    let curve = (0..12).map(|i| i as f64 / 12.0).map(|t| (p.to_vec2() * ((1.0 - t) * (1.0 - t)) + e.to_vec2() * (2.0 * t * (1.0 - t)) + q.to_vec2() * (t * t)).to_point());
    (0..8).map(|i| s.lerp(p, i as f64 / 8.0)).chain(curve).chain((0..9).map(|i| q.lerp(w, i as f64 / 8.0))).collect()
}

pub fn limb(s: Point, e: Point, w: Point, wide: &[f64], bend: f64, cut: f64, cap: bool) -> BezPath {
    member(s, e, w, wide, bend, cut, cap, 0.0)
}

pub fn member(s: Point, e: Point, w: Point, wide: &[f64], bend: f64, cut: f64, cap: bool, tip: f64) -> BezPath {
    let c = bone(s, e, w, bend);
    let mut far = vec![0.0];
    for i in 1..c.len() {
        far.push(far[i - 1] + c[i - 1].distance(c[i]));
    }
    let whole = far[c.len() - 1];
    let (mut left, mut right) = (vec![], vec![]);
    for (i, p) in c.iter().enumerate() {
        let u = far[i] / whole;
        if u > cut + 1e-6 {
            break;
        }
        let k = u * (wide.len() - 1) as f64;
        let j = (k as usize).min(wide.len() - 2);
        let half = mix(wide[j], wide[j + 1], soft(k - j as f64)) / 2.0;
        let d = c[(i + 1).min(c.len() - 1)] - c[i.saturating_sub(1)];
        let n = Vec2::new(-d.y, d.x) / d.hypot().max(1e-9);
        left.push(*p + n * half);
        right.push(*p - n * half);
    }
    let (first, start) = (right[0], left[0]);
    right.reverse();
    if cap {
        let r = first - s;
        let ahead = c[1] - s;
        let sign = if Vec2::new(-r.y, r.x).dot(ahead) > 0.0 { -1.0 } else { 1.0 };
        right.extend((1..8).map(|i| s + turned(r.to_point(), sign * 180.0 * i as f64 / 8.0)));
        right.push(start);
    }
    let mut b = BezPath::new();
    b.move_to(start);
    along(&mut b, &left);
    let end = left[left.len() - 1];
    let on = (end - left[left.len() - 2]).normalize() * (end.distance(right[0]) / 2.0 * tip);
    if tip > 0.0 { b.curve_to(end + on, right[0] + on, right[0]) } else { b.line_to(right[0]) }
    along(&mut b, &right);
    b.close_path();
    b
}

fn eased(from: Point, to: Point, give: f64) -> Point {
    let (v, full) = (to - from, (THIGH + SHIN) * 0.999);
    let (d, w) = (v.hypot(), full * give);
    let left = (full - d) / w.max(1e-9);
    if left >= 1.0 { to } else { from + v * ((full - w * (left + 1.0).max(0.0).powi(2) / 4.0) / d) }
}

fn two(from: Point, to: Point, a: f64, b: f64, side: f64) -> (f64, f64) {
    let v = to - from;
    let d = v.hypot().clamp((a - b).abs() + 0.05, (a + b) * 0.999);
    let open = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0).acos().to_degrees();
    let bend = 180.0 - ((a * a + b * b - d * d) / (2.0 * a * b)).clamp(-1.0, 1.0).acos().to_degrees();
    (v.x.atan2(v.y).to_degrees() + open * side, bend)
}

fn ankle(at: f64, tip: f64) -> Point {
    let pivot = Point::new(if tip < 0.0 { 0.3 } else { -0.2 }, 0.0);
    let v = turned(Point::new(-pivot.x, -ANKLE), -tip);
    Point::new(at + pivot.x + v.x, v.y)
}

#[derive(Clone, Copy)]
struct Foot {
    at: Point,
    tip: f64,
    toe: f64,
}

impl Trip {
    fn end(&self) -> f64 {
        self.start + self.time
    }

    fn side(&self) -> f64 {
        (self.to - self.from).signum()
    }

    fn foot(&self, ph: f64, near: bool) -> Foot {
        let (n, last) = (self.steps as i32, self.steps as i32 + 1);
        let step = (self.to - self.from).abs() / n as f64;
        let own = if near { -APART } else { APART };
        let pos = |k: i32| k.clamp(0, n) as f64 * step + if k <= 0 || k >= n { own } else { 0.0 };
        let (off, land) = if self.run { (-42.0, 6.0) } else { (-28.0, 16.0) };
        let lifts = |k: i32| match (k, self.run) {
            (1, _) => 0.2,
            (2, true) => 0.9,
            (_, true) if k == last => k as f64 - 1.15,
            (_, true) => k as f64 - 1.46,
            _ => k as f64 - 0.78,
        };
        let mine = (1..=last).filter(|k| (k % 2 == 1) == near);
        let mut down = if near { -1 } else { 0 };
        for k in mine {
            let (a, b) = (lifts(k), k as f64);
            if ph >= b {
                down = k;
                continue;
            }
            if ph <= a {
                let start = if down <= 0 { 0.0 } else { down as f64 };
                let roll = (if self.run { 0.3 } else { 0.4_f64 }).min(a - start);
                let mut tip = if a - ph < roll { off * soft(1.0 - (a - ph) / roll).powf(1.2) } else { 0.0 };
                if down > 0 && ph - start < 0.2 && tip == 0.0 {
                    tip = land * (1.0 - soft((ph - start) / 0.2));
                }
                return Foot { at: ankle(pos(down), tip), tip, toe: tip.min(0.0) };
            }
            let q = (ph - a) / (b - a);
            let set = if k == last { 0.0 } else { land };
            let (p, r) = (ankle(pos(k - 2), off), ankle(pos(k), set));
            let wave = (2.0 * PI * q).sin() * if self.run { -0.1 } else { -0.07 };
            let far = (q + wave).clamp(0.0, 1.0);
            let high = if self.run { 1.2 } else { 0.36 } * ((pos(k) - pos(k - 2)) / (2.0 * step)).clamp(0.45, 1.0) * (step / 2.6).min(1.0);
            let hump = high * (PI * if self.run { q / (q + 0.55 * (1.0 - q)) } else { q.powf(0.75) }).sin().max(0.0).powf(1.3);
            let tuck = if self.run { 30.0 * (PI * q).sin() } else { 0.0 };
            let tip = off * (1.0 - soft(q / 0.55)) + set * soft((q - 0.55) / 0.45) - tuck;
            return Foot { at: Point::new(mix(p.x, r.x, far), mix(p.y, r.y, soft(q)) - hump), tip, toe: off * (1.0 - soft(q / 0.3)) };
        }
        let since = ph - down as f64;
        let tip = if down > 0 && down < last && since < 0.2 { land * (1.0 - soft(since / 0.2)) } else { 0.0 };
        Foot { at: ankle(pos(down), tip), tip, toe: 0.0 }
    }

    fn phase(&self, t: f64) -> f64 {
        let all = (self.steps + 1) as f64;
        let u = ((t - self.start) / self.time).clamp(0.0, 1.0);
        let e = 0.12 * (4.0 / all).min(1.0);
        let z = if u < e { u * u / (2.0 * e) } else if u > 1.0 - e { 1.0 - e - (1.0 - u) * (1.0 - u) / (2.0 * e) } else { u - e / 2.0 };
        (z / (1.0 - e)).clamp(0.0, 1.0) * all
    }

    fn travelled(&self, ph: f64) -> f64 {
        let n = self.steps as f64;
        let steps = if ph <= 1.0 { ph * ph / 2.0 } else if ph < n { ph - 0.5 } else { n - (n + 1.0 - ph).powi(2) / 2.0 };
        let ahead = if self.run { 0.25 * soft(ph / 1.5).min(soft((n - ph) / 1.5)) } else { 0.0 };
        (steps + ahead).clamp(0.0, n) * (self.to - self.from).abs() / n
    }
}

fn blend(a: Arm, b: Arm, k: f64) -> Arm {
    Arm { up: mix(a.up, b.up, k), bend: mix(a.bend, b.bend, k), hand: std::array::from_fn(|i| (mix(a.hand[i].0, b.hand[i].0, k), mix(a.hand[i].1, b.hand[i].1, k))) }
}

fn sprung(p: f64) -> f64 {
    let p = soft(p) - 1.0;
    1.0 + 2.0 * p * p * p + p * p
}

impl Person {
    fn spot(&self, t: f64) -> f64 {
        self.trips.iter().rev().find(|w| t >= w.start).map_or(0.0, |w| if t >= w.end() { w.to } else { w.from + w.side() * w.travelled(w.phase(t)) })
    }

    fn side(&self, t: f64) -> f64 {
        self.turns.iter().rev().find(|w| t >= w.0).or(self.turns.first()).map_or(1.0, |w| w.1)
    }

    fn still(&self) -> [Arm; 2] {
        [Arm { up: -6.0, bend: 14.0, hand: REST }, if self.front { Arm { up: 6.0, bend: -14.0, hand: REST } } else { Arm { up: 3.0, bend: 15.0, hand: REST } }]
    }

    fn pose(&self, t: f64) -> Pose {
        let stand = self.still();
        let mut front = if self.front { 1.0 } else { 0.0 };
        let now = self.trips.iter().rev().find(|w| t >= w.start && t < w.end());
        let (mut hip, mut lean, mut view, mut arms) = (Point::new(0.0, -3.308), 0.0, 1.0, stand);
        let mut give = 0.0;
        let mut feet = [Foot { at: ankle(-APART, 0.0), tip: 0.0, toe: 0.0 }, Foot { at: ankle(APART, 0.0), tip: 0.0, toe: 0.0 }];
        if let Some(w) = now {
            let ph = w.phase(t);
            let gone = w.travelled(ph);
            let much = soft(ph.min(w.steps as f64 + 1.0 - ph).min(1.0));
            let long = ((w.to - w.from).abs() / w.steps as f64 / 2.6).clamp(0.35, 1.0);
            view = 1.0 - much * if w.run { 0.6 } else { 0.55 };
            front *= 1.0 - much;
            lean = much * if w.run { 19.0 } else if w.hurry { 13.0 } else { 3.0 };
            let high = if w.run { 0.11 * (2.0 * PI * (ph + 0.23)).cos() + 0.07 } else { -0.05 * long * (2.0 * PI * ph).cos() };
            hip = Point::new(0.0, -3.308 + 0.038 * much - high * much);
            feet = [w.foot(ph, true), w.foot(ph, false)];
            feet.iter_mut().for_each(|f| f.at.x -= gone);
            give = if w.run { 0.05 * much } else { 0.0 };
            let beat = if w.run { ph + 0.23 } else { ph };
            let sharp = |x: f64| if w.run { x * (1.4 - 0.4 * x * x) } else { x };
            let (s, l) = (-sharp((PI * beat).cos()) * much * long, -sharp((PI * (beat - 0.13)).cos()) * much * long);
            let swing = if w.run {
                [Arm { up: -30.0 - 48.0 * s, bend: 112.0 - 14.0 * l, hand: FIST }, Arm { up: -28.0 + 48.0 * s, bend: 112.0 + 14.0 * l, hand: FIST }]
            } else {
                let bent = if w.hurry { 34.0 } else { 0.0 };
                [Arm { up: -6.0 - 28.0 * s, bend: bent + 15.0 - 11.0 * l, hand: REST }, Arm { up: -4.0 + 28.0 * s, bend: bent + 15.0 + 11.0 * l, hand: REST }]
            };
            arms = std::array::from_fn(|i| {
                let arm = blend(stand[i], swing[i], much);
                if w.run { Arm { bend: mix(stand[i].bend, swing[i].bend, soft(ph.min(1.0)).powf(0.4) * soft((w.steps as f64 + 1.0 - ph).min(1.0)).powf(1.4)), ..arm } } else { arm }
            });
        }
        let (mut sat, mut dip, mut hot) = (0.0_f64, 0.0_f64, 0.0_f64);
        for s in self.seats.iter().filter(|s| t > s.start && t < s.end) {
            let k = soft((t - s.start) / SIT).min(soft((s.end - t) / SIT));
            (sat, dip) = (k, (PI * k).sin());
            hip = Point::new(mix(hip.x, if self.front { 0.0 } else { -BACK }, k), mix(hip.y, -(s.high + UNDER), soft(k)));
            view = mix(view, if self.front { 1.0 } else { 0.6 }, k);
            let rest = if self.front { [Arm { up: -14.0, bend: 46.0, hand: REST }, Arm { up: 14.0, bend: -46.0, hand: REST }] } else { [Arm { up: 9.0, bend: 62.0, hand: REST }, Arm { up: 16.0, bend: 56.0, hand: REST }] };
            arms = std::array::from_fn(|i| blend(arms[i], rest[i], k));
        }
        lean += (24.0 * dip - 3.0 * sat) * (1.0 - front);
        let swap = self.turns.iter().skip(1).map(|w| 1.0 - soft((t - w.0).abs() / 0.17)).fold(0.0, f64::max);
        view *= 1.0 - 0.6 * swap;
        let (mut head, mut phone, mut talk) = (0.0 + 5.0 * swap, 0.0_f64, 0.0_f64);
        let says = self.speech.as_ref().map(|s| self.acts.iter().filter(|a| a.deed == Deed::Say && t > a.start - 0.2 && t < a.end + 0.2).map(|_| s.at(t)).next().unwrap_or_default());
        let mut stress = 0.0_f64;
        let still = if now.is_some() { 0.0 } else { 1.0 };
        let breath = (t * 2.0 * PI / 3.6).sin();
        arms[0].up += 0.8 * breath * still;
        arms[1].up -= 0.8 * breath * still;
        for a in &self.acts {
            let (p, q) = ((t - a.start) / RAMP, (a.end - t) / RAMP);
            if p <= 0.0 || q <= 0.0 {
                continue;
            }
            let k = if q < 1.0 { soft(p).min(soft(q)) } else { sprung(p) };
            let gone = t - a.start;
            let calm = k.clamp(0.0, 1.0);
            match a.deed {
                Deed::Wave => {
                    arms[1] = blend(arms[1], Arm { up: 112.0, bend: 52.0 + 20.0 * (gone * 2.0 * PI * 1.9).sin(), hand: OPEN }, k);
                    head += 4.0 * calm;
                }
                Deed::Point(to) => {
                    let side = self.side(t);
                    let own = Point::new((to.x - self.foot.x) / self.unit * side - self.spot(t) * side, (to.y - self.foot.y) / self.unit);
                    let from = hip + Vec2::new(0.37 * view, -1.8);
                    let v = own - from;
                    arms[1] = blend(arms[1], Arm { up: v.x.atan2(v.y).to_degrees() - 5.0, bend: 10.0, hand: POINT }, k);
                    lean += 2.0 * calm;
                    head += 3.0 * calm;
                }
                Deed::Reach(to) => {
                    let side = self.side(t);
                    let own = Point::new((to.x - self.foot.x) / self.unit * side - self.spot(t) * side, (to.y - self.foot.y) / self.unit);
                    let from = hip + Vec2::new(0.37 * view, -1.8);
                    let (up, bend) = two(from, own, UPPER, FORE + 0.3, -1.0);
                    arms[1] = blend(arms[1], Arm { up, bend, hand: REST }, k);
                    head += 2.0 * calm;
                }
                Deed::Hold => {
                    for (i, x) in [-0.4, 0.37].into_iter().enumerate() {
                        let (up, bend) = two(Point::new(x * view, -1.8), Point::new(0.86, -0.98 + 0.02 * breath), UPPER, FORE, -1.0);
                        arms[i] = blend(arms[i], Arm { up, bend, hand: REST }, k);
                    }
                }
                Deed::Mop => {
                    hot = hot.max(k);
                    let wipe = (gone * 2.0 * PI * 0.8).sin();
                    let bowed = |x: f64, y: f64| {
                        let (up, across) = (Vec2::new(lean.to_radians().sin(), -lean.to_radians().cos()), Vec2::new(lean.to_radians().cos(), lean.to_radians().sin()));
                        (up * -y + across * x).to_point()
                    };
                    let (up, bend) = two(bowed(-0.4 * view, -1.8), bowed(0.5 + 0.13 * wipe, -3.02 - 0.05 * wipe), UPPER, FORE, -1.0);
                    arms[0] = blend(arms[0], Arm { up, bend, hand: REST }, k);
                    lean -= 2.0 * calm;
                    head += 7.0 * calm;
                }
                Deed::Phone => {
                    arms[0] = blend(arms[0], Arm { up: 20.0, bend: 100.0 + breath, hand: FIST }, k);
                    phone = phone.max(calm);
                    head -= 14.0 * calm;
                }
                Deed::Talk => {
                    let beat = (gone * 2.0 * PI * 0.55).sin();
                    arms[0] = blend(arms[0], Arm { up: 12.0 + 6.0 * beat, bend: 112.0 + 16.0 * beat, hand: OPEN }, k);
                    arms[1] = blend(arms[1], Arm { up: 5.0, bend: 18.0 - 4.0 * beat, hand: REST }, k);
                    talk = talk.max(calm * ((gone * 2.0 * PI * 2.2).sin().abs() * (0.62 + 0.38 * (gone * 2.0 * PI * 0.83).sin())));
                    head += 3.0 * calm * (gone * 2.0 * PI * 0.4).sin();
                }
                Deed::Say => {
                    let beat = (gone * 2.0 * PI * 0.43).sin() + 0.4 * (gone * 2.0 * PI * 0.71 + 1.0).sin();
                    let hit = self.speech.as_ref().map_or(0.0, |s| s.nod(t));
                    arms[0] = blend(arms[0], Arm { up: 12.0 + 5.0 * beat + 4.0 * hit, bend: 110.0 + 13.0 * beat + 9.0 * hit, hand: OPEN }, k);
                    arms[1] = blend(arms[1], Arm { up: 5.0, bend: 18.0 - 3.0 * beat, hand: REST }, k);
                    head += calm * (1.6 * (gone * 2.0 * PI * 0.31).sin() + 1.1 * (gone * 2.0 * PI * 0.53 + 2.0).sin() - 4.0 * hit);
                    stress = stress.max(calm * hit);
                }
                Deed::Cheer => {
                    let wag = 7.0 * (gone * 2.0 * PI * 1.7).sin();
                    arms[0] = blend(arms[0], Arm { up: -148.0 - wag, bend: -16.0, hand: OPEN }, k);
                    arms[1] = blend(arms[1], Arm { up: 146.0 + wag, bend: 16.0, hand: OPEN }, k);
                    if now.is_none() && sat <= 0.0 {
                        let hop = (gone * 2.0 * PI * 1.7).sin();
                        let up = 0.42 * hop.max(0.0) * calm;
                        hip.y += 0.17 * (-hop).max(0.0) * calm - up;
                        feet.iter_mut().for_each(|f| {
                            f.at.y -= up;
                            f.tip = -26.0 * (up / 0.2).min(1.0);
                        });
                    }
                    talk = talk.max(0.8 * calm);
                    head += 5.0 * calm;
                }
                Deed::Nod => head -= 13.0 * calm * (gone * 2.0 * PI * 1.5).sin().max(0.0),
                Deed::Think => {
                    let from = Point::new(-0.4 * view, -1.8);
                    let (up, bend) = two(from, Point::new(0.42, -2.02), UPPER, FORE, -1.0);
                    arms[0] = blend(arms[0], Arm { up, bend, hand: FIST }, k);
                    head += 6.0 * calm;
                }
            }
        }
        let joint = |near: bool| Vec2::new((if near { -0.2 } else { 0.2 }) * view, 0.0);
        for (i, f) in feet.iter().enumerate() {
            let dx = f.at.x - joint(i == 0).x;
            let most = f.at.y - (((THIGH + SHIN) * 0.992).powi(2) - dx * dx).max(0.1).sqrt();
            let (low, wide) = if now.is_some_and(|w| w.run) { (0.35, 0.3) } else { (0.65, 0.3) };
            if hip.y < most {
                hip.y = mix(hip.y, most, 1.0 - soft((-f.at.y - low) / wide));
            }
        }
        let legs = std::array::from_fn(|i| {
            let from = hip + joint(i == 0);
            let (a, k) = two(from, eased(from, feet[i].at, give), THIGH, SHIN, 1.0);
            Leg { hip: a, knee: k, foot: feet[i].tip, toe: feet[i].toe }
        });
        let gap = if self.speech.is_some() { 2.4 } else { 3.1 } + (self.id % 7) as f64 * 0.13;
        let wink = (t + gap * 0.4) % gap;
        let lid = 1.0 - (1.0 - (wink - 0.09).abs() / 0.09).max(0.0);
        let (curl, wow) = self.mood(t);
        Pose { hip, lean, view, front, head, legs, arms, phone, talk, says, stress, lid, breath: breath * still, sat, hot, drip: t * 1.3, curl, wow, t, facing: self.facing(t) }
    }

    fn mood(&self, t: f64) -> (f64, f64) {
        self.moods.iter().fold((1.0, 0.0), |was, (k, from)| {
            let much = if *from <= 0.0 { 1.0 } else { soft((t - from) / 0.35) };
            (mix(was.0, FACES[*k].1, much), mix(was.1, FACES[*k].2, much))
        })
    }

    fn worn(&self, out: &mut Vec<Part>, t: f64, x: f64, turn: Option<f64>) {
        for w in &self.worn {
            let first = out.len();
            let c = w.color;
            let (front, k) = (self.front || turn.is_some(), WORN[w.kind].0);
            let eyes = if front { EYES } else { [(x + 0.06, -0.03), (x + 0.28, -0.03)] };
            let drawn = |b: BezPath, wide: f64| stroke(b.elements().iter().copied(), &Stroke::new(wide).with_caps(Cap::Round), &Default::default(), 0.002);
            match k {
                _ if turn.is_some_and(|h| self.hat(out, k, c, h)) => {}
                "headphones" if front => {
                    fill(out, drawn(svg("M-.47 .02C-.62 -.96 .62 -.96 .47 .02"), 0.09), c);
                    for side in [-1.0, 1.0] {
                        fill(out, Ellipse::new((side * 0.49, 0.04), (0.11, 0.19), 0.0).to_path(0.002), c);
                        fill(out, Ellipse::new((side * 0.44, 0.04), (0.05, 0.15), 0.0).to_path(0.002), darker(c, -0.22));
                    }
                }
                "cap" if front => {
                    fill(out, svg("M-.5 -.2C-.54 -.62 -.28 -.82 0 -.82C.28 -.82 .54 -.62 .5 -.2C.2 -.3 -.2 -.3 -.5 -.2Z"), c);
                    fill(out, svg("M-.46 -.28C-.2 -.42 .2 -.42 .46 -.28C.5 -.2 .44 -.16 .38 -.18C.14 -.25 -.14 -.25 -.38 -.18C-.44 -.16 -.5 -.2 -.46 -.28Z"), darker(c, 0.2));
                    fill(out, Circle::new((0.0, -0.82), 0.035).to_path(0.002), darker(c, 0.2));
                }
                "headphones" => {
                    fill(out, drawn(svg("M-.27 .02C-.5 -.5 -.26 -.77 .03 -.76C.24 -.75 .38 -.62 .39 -.4"), 0.085), c);
                    fill(out, Ellipse::new((-0.27, 0.03), (0.13, 0.18), 0.0).to_path(0.002), c);
                    fill(out, Ellipse::new((-0.285, 0.03), (0.075, 0.12), 0.0).to_path(0.002), darker(c, -0.22));
                }
                "glasses" => {
                    let mut lens = BezPath::new();
                    eyes.iter().for_each(|e| lens.extend(Circle::new(*e, 0.1).to_path(0.002)));
                    fill(out, lens.clone(), Color::WHITE);
                    out.last_mut().unwrap().opacity = 0.28;
                    lens.extend(Line::new((eyes[0].0 - 0.1, eyes[0].1 - 0.01), (if front { -0.42 } else { -0.24 }, -0.02)).path_elements(0.01));
                    if front {
                        lens.extend(Line::new((eyes[0].0 + 0.1, eyes[0].1), (eyes[1].0 - 0.1, eyes[1].1)).path_elements(0.01));
                        lens.extend(Line::new((eyes[1].0 + 0.1, eyes[1].1 - 0.01), (0.42, -0.02)).path_elements(0.01));
                    }
                    fill(out, drawn(lens, 0.032), c);
                }
                "cap" => {
                    fill(out, svg("M-.45 -.16C-.5 -.58 -.22 -.79 .04 -.78C.32 -.77 .45 -.54 .43 -.27C.2 -.33 -.2 -.3 -.45 -.16Z"), c);
                    fill(out, svg("M.14 -.3C.36 -.38 .64 -.32 .78 -.17C.6 -.17 .36 -.2 .14 -.22Z"), darker(c, 0.2));
                    fill(out, Circle::new((0.02, -0.78), 0.035).to_path(0.002), darker(c, 0.2));
                }
                "beanie" => {
                    fill(out, svg("M-.45 -.2C-.52 -.66 -.22 -.88 .02 -.87C.3 -.86 .47 -.6 .43 -.24Z"), c);
                    fill(out, svg("M-.49 -.3C-.2 -.42 .2 -.44 .45 -.36C.48 -.34 .48 -.2 .45 -.18C.2 -.27 -.2 -.25 -.46 -.11C-.5 -.12 -.52 -.28 -.49 -.3Z"), darker(c, 0.16));
                }
                "helmet" => {
                    fill(out, svg("M-.48 -.2C-.5 -.64 -.22 -.86 .03 -.85C.3 -.84 .48 -.6 .46 -.26Z"), c);
                    fill(out, svg("M-.08 -.84C-.02 -.9 .1 -.9 .15 -.83L.13 -.3L-.06 -.28Z"), darker(c, -0.2));
                    fill(out, svg("M-.54 -.24C-.2 -.32 .3 -.36 .66 -.26C.68 -.22 .66 -.18 .62 -.18C.3 -.24 -.2 -.22 -.5 -.13C-.55 -.14 -.57 -.2 -.54 -.24Z"), darker(c, 0.14));
                }
                "chefhat" => {
                    fill(out, svg("M-.4 -.5C-.66 -.56 -.66 -.92 -.4 -.94C-.34 -1.16 -.1 -1.2 .04 -1.1C.2 -1.22 .46 -1.1 .46 -.94C.66 -.9 .64 -.56 .4 -.52Z"), c);
                    fill(out, svg("M-.41 -.58C-.14 -.66 .16 -.66 .41 -.6L.42 -.3C.16 -.37 -.16 -.35 -.42 -.24Z"), darker(c, 0.08));
                }
                _ => {
                    fill(out, svg("M-.36 -.34C-.38 -.72 -.24 -.84 .02 -.84C.28 -.84 .4 -.74 .38 -.38Z"), c);
                    fill(out, svg("M-.37 -.44C-.14 -.52 .18 -.52 .39 -.46L.39 -.34C.18 -.41 -.14 -.4 -.37 -.31Z"), Color::new([0.78, 0.26, 0.12, 1.0]));
                    fill(out, svg("M-.84 -.17C-.6 -.4 .56 -.5 .86 -.28C.9 -.24 .86 -.2 .8 -.21C.4 -.3 -.3 -.28 -.74 -.1C-.82 -.08 -.88 -.12 -.84 -.17Z"), darker(c, 0.1));
                }
            }
            if let Some(h) = turn.filter(|_| k == "glasses") {
                Self::glasses(&mut out[first..], h);
            }
            let come = if w.from <= 0.0 { 1.0 } else { soft((t - w.from) / 0.4) };
            let here = come * (1.0 - soft((t - w.to) / 0.4));
            if here < 1.0 {
                let to = Affine::translate((0.3 * (1.0 - here), -0.9 * (1.0 - here))) * Affine::scale(here.max(0.001));
                for q in &mut out[first..] {
                    q.path.apply_affine(to);
                }
            }
        }
    }

    pub fn parts(&self, t: f64) -> Vec<Part> {
        let p = self.pose(t);
        let side = self.side(t);
        let place = Affine::new([side * self.unit, 0.0, 0.0, self.unit, self.foot.x + self.spot(t) * self.unit, self.foot.y]);
        let mut all = self.figure(&p);
        if !self.spins.is_empty() {
            let mut turned = self.around(&p);
            spin::hide(if p.facing.round { &mut all } else { &mut turned }, p.hip);
            all.append(&mut turned);
        }
        for x in &mut all {
            x.path.apply_affine(place);
            x.width *= self.unit;
        }
        all
    }

    pub fn path(&self, t: f64, part: usize) -> BezPath {
        thread_local!(static LAST: RefCell<Vec<(u64, u64, Vec<BezPath>)>> = const { RefCell::new(vec![]) });
        LAST.with_borrow_mut(|l| {
            if let Some(x) = l.iter().find(|x| x.0 == self.id && x.1 == t.to_bits()) {
                return x.2[part].clone();
            }
            l.retain(|x| x.0 != self.id);
            if l.len() > 11 {
                l.remove(0);
            }
            let all: Vec<BezPath> = self.parts(t).into_iter().map(|x| x.path).collect();
            let one = all[part].clone();
            l.push((self.id, t.to_bits(), all));
            one
        })
    }

    pub fn palm(&self, t: f64) -> Point {
        let p = self.pose(t);
        let a = p.arms[0];
        let up = Vec2::new(p.lean.to_radians().sin(), -p.lean.to_radians().cos());
        let across = Vec2::new(p.lean.to_radians().cos(), p.lean.to_radians().sin());
        let at = p.hip + up * 1.8 - across * (0.4 * p.view) + down(a.up) * UPPER + down(a.up + a.bend) * (FORE + 0.24);
        Point::new(self.foot.x + (self.spot(t) + at.x * self.side(t)) * self.unit, self.foot.y + at.y * self.unit)
    }

    pub fn turns(&self) -> bool {
        !self.spins.is_empty()
    }

    pub fn front(&self) -> usize {
        let p = self.pose(0.0);
        let mut arm = vec![];
        self.arm(&mut arm, &p, 0, Point::ZERO, self.colors[2], self.colors[0]);
        self.figure(&p).len() - arm.len()
    }

    fn figure(&self, p: &Pose) -> Vec<Part> {
        let [skin, hair, top, legs, shoes, apron] = self.colors;
        let up = Vec2::new(p.lean.to_radians().sin(), -p.lean.to_radians().cos());
        let across = Vec2::new(p.lean.to_radians().cos(), p.lean.to_radians().sin());
        let v = p.view;
        let on = |u: f64, w: f64| p.hip + up * u + across * (w + 0.05 * (1.0 - (1.0 - v) * 1.2).max(0.0) * (PI * (u / 2.15).clamp(0.0, 1.0)).sin());
        let mut far = vec![];
        let dim = 1.0 - 0.75 * p.front;
        self.leg(&mut far, p, 1, darker(legs, 0.14 * dim), shaded(skin, 0.14 * dim), darker(shoes, 0.14 * dim));
        let lift = soft((p.arms[1].up - 35.0) / 55.0) * (1.0 - p.front);
        self.arm(&mut far, p, 1, on(1.8 - 0.03 * lift, 0.37 * v + 0.07 * lift), darker(top, 0.07 + 0.025 * dim), shaded(skin, 0.08 * dim));
        self.leg(&mut far, p, 0, legs, skin, shoes);
        let mut out = far;
        let centre = on(2.36, 0.0) + across * ((0.12 + 0.1 * (1.0 - v)) * (1.0 - 0.9 * p.front));
        let tilt = p.head - p.lean;
        let head = centre + turned(Point::new(0.0, -0.497 * self.large), -tilt);
        fill(&mut out, limb(on(1.8, 0.02), on(2.05, 0.04 * v), centre + Vec2::new(0.0, -0.12), &[0.42, 0.35, 0.34], 0.3, 1.0, true), darker(skin, 0.1));
        let z = 0.72 + 0.28 * v;
        let b = 1.0 + 0.012 * p.breath;
        let trunk = [(-0.2, -0.5 * z), (0.3, -0.47 * z), (0.85, -0.385 * z), (1.4, -0.47 * z * b), (1.78, -0.56 * z * b), (1.98, -0.5 * z), (2.12, -0.27 * z), (2.24, -0.16), (2.2, 0.03), (2.24, 0.2), (2.1, 0.31 * z), (1.96, 0.49 * z), (1.76, 0.54 * z * b), (1.4, 0.47 * z * b), (0.85, 0.37 * z), (0.3, 0.44 * z), (-0.2, 0.5 * z), (-0.27, 0.0)];
        let hem = |u: f64| if u < 0.0 { u * (1.0 - 0.75 * p.sat) } else { u };
        fill(&mut out, round(&trunk.map(|(u, w)| on(hem(u), w))), darker(top, 0.07));
        fill(&mut out, round(&[(-0.24, 0.12), (0.3, 0.26), (1.1, 0.27), (1.6, 0.38 * z), (1.4, 0.46 * z), (0.85, 0.36 * z), (0.3, 0.43 * z), (-0.2, 0.49 * z)].map(|(u, w)| on(hem(u), w))), Color::BLACK);
        out.last_mut().unwrap().opacity = 0.05;
        let mut collar = BezPath::new();
        collar.move_to(on(2.2, -0.16));
        collar.quad_to(on(2.0, 0.03), on(2.2, 0.2));
        line(&mut out, collar, darker(top, 0.2), 0.07);
        let (root, grown) = (on(1.8 - 0.03 * lift, 0.37 * v + 0.07 * lift), lift.max(0.002));
        let along = down(p.arms[1].up) * (UPPER * 0.5 * grown);
        fill(&mut out, limb(root, root + along * 0.5, root + along, &[0.5, 0.47, 0.44, 0.41, 0.36].map(|w| w * grown), 0.1, 1.0, true), darker(top, 0.07));
        if self.apron {
            let mut straps = BezPath::new();
            straps.move_to(on(1.46, -0.13));
            straps.quad_to(on(1.9, -0.18), on(2.16, -0.13));
            straps.move_to(on(1.46, 0.28));
            straps.quad_to(on(1.9, 0.26), on(2.16, 0.17));
            line(&mut out, straps, darker(apron, 0.12), 0.06);
            fill(&mut out, round(&[(1.45, -0.2), (1.5, 0.08), (1.45, 0.33), (0.72, 0.42 * z), (0.0, 0.5 * z), (-0.95, 0.46 * z), (-1.0, 0.02), (-0.95, -0.32 * z), (0.0, -0.4 * z), (0.72, -0.31)].map(|(u, w)| on(if u < 0.0 { u * (1.0 - 0.8 * p.sat) } else { u }, w))), apron);
        }
        self.head(&mut out, p, Affine::translate(head.to_vec2()) * Affine::rotate((-tilt).to_radians()) * Affine::scale(1.08 * self.large), skin, hair);
        self.arm(&mut out, p, 0, on(1.8, -0.4 * v), top, skin);
        out
    }

    fn leg(&self, out: &mut Vec<Part>, p: &Pose, i: usize, cloth: Color, skin: Color, shoe: Color) {
        let l = p.legs[i];
        let joint = p.hip + Vec2::new((if i == 0 { -0.2 } else { 0.2 }) * p.view, 0.0);
        let side = if i == 0 { -1.0 } else { 1.0 };
        let knee = joint + down(l.hip) * THIGH;
        let end = knee + down(l.hip - l.knee) * SHIN + Vec2::new(side * 0.14 * p.sat * p.front, 0.0);
        let ahead = joint.lerp(end, 0.51).lerp(joint + Vec2::new(side * 0.24, 0.42), p.sat);
        let knee = knee.lerp(ahead, p.front);
        self.trousers(out, (joint, knee, end), (l.foot, l.toe), (mix(1.0, side * 0.72, p.front), 0.0), i, [cloth, skin, shoe]);
    }

    fn trousers(&self, out: &mut Vec<Part>, (joint, knee, end): (Point, Point, Point), (foot, toe): (f64, f64), (wide, blunt): (f64, f64), i: usize, [cloth, skin, shoe]: [Color; 3]) {
        let (way, shin) = ((end - knee) / end.distance(knee).max(1e-6), end.distance(knee));
        fill(out, limb(knee + way * (shin * 0.7), knee + way * (shin * 0.85), end, &[0.26, 0.24, 0.24], 0.4, 1.0, false), skin);
        let bent = |(x, y): (f64, f64)| {
            let k = ((x - 0.24) / 0.16).clamp(0.0, 1.0);
            let r = turned(Point::new(x - 0.3, y - 0.25), toe * k);
            let q = turned(Point::new(r.x + 0.3, r.y + 0.25), -foot);
            let across = (x - 0.2) * 0.6 * foot.to_radians().cos() + (y - 0.06) * foot.to_radians().sin().abs();
            end + Vec2::new(q.x * wide + blunt * across * wide.signum(), q.y)
        };
        fill(out, round(&[(-0.2, -0.1), (-0.24, 0.08), (-0.24, 0.2), (0.0, 0.22), (0.2, 0.22), (0.4, 0.22), (0.62, 0.21), (0.64, 0.1), (0.5, 0.0), (0.3, -0.06), (0.18, -0.14), (0.0, -0.16)].map(bent)), shoe);
        let [r, g, b, _] = shoe.components;
        let sole = if r + g + b > 2.0 { darker(shoe, 0.16) } else { darker(Color::new([1.0, 0.97, 0.92, 1.0]), if i == 0 { 0.0 } else { 0.14 }) };
        fill(out, flat(&[(-0.25, 0.17), (0.0, 0.17), (0.3, 0.17), (0.46, 0.17), (0.64, 0.17), (0.64, 0.25), (0.46, 0.25), (0.3, 0.25), (0.0, 0.25), (-0.25, 0.25)].map(bent)), sole);
        fill(out, limb(joint, knee, end, &[0.58, 0.64, 0.52, 0.46, 0.42], 0.12, 1.0, true), cloth);
    }

    fn arm(&self, out: &mut Vec<Part>, p: &Pose, i: usize, s: Point, cloth: Color, skin: Color) {
        let a = p.arms[i];
        let e = s + down(a.up) * UPPER;
        let turn = a.up + a.bend;
        let w = e + down(turn) * FORE;
        self.sleeve(out, p, i, (s, e, w), turn, cloth, skin);
    }

    fn sleeve(&self, out: &mut Vec<Part>, p: &Pose, i: usize, (s, e, w): (Point, Point, Point), turn: f64, cloth: Color, skin: Color) {
        let a = p.arms[i];
        let hand = w - down(turn) * 0.02;
        if i == 0 {
            let k = p.phone.max(0.001);
            let at = Affine::translate((w + down(turn) * 0.27).to_vec2()) * Affine::rotate((24.0_f64).to_radians()) * Affine::translate((0.04, -0.2)) * Affine::scale(k);
            let mut case = at * RoundedRect::new(-0.2, -0.3, 0.2, 0.52, 0.07).to_path(0.01);
            case.close_path();
            fill(out, case, Color::new([0.106, 0.165, 0.255, 1.0]));
            fill(out, at * RoundedRect::new(-0.16, -0.25, 0.16, 0.47, 0.03).to_path(0.01), Color::new([0.835, 0.94, 0.925, 1.0]));
        }
        if self.short {
            fill(out, limb(s, e, w, &[0.4, 0.33, 0.29, 0.25, 0.2], 0.1, 1.0, true), skin);
            fill(out, limb(s, e, w, &[0.52, 0.5, 0.48, 0.46, 0.46], 0.1, 0.33, true), cloth);
        }
        let closed = 1.0 - soft((a.hand[1].1 - 0.12) / 0.12);
        let size = mix(0.86, 1.04, closed);
        let put = |x: f64, y: f64| hand + turned(Point::new(x * size * (1.0 + 0.04 * closed), y * size * (1.0 - 0.13 * closed)), -turn);
        let mut whole = round(&[(-0.11, -0.12), (-0.175, 0.05), (-0.208, 0.18), (-0.203, 0.3), (-0.06, 0.345), (0.08, 0.34), (0.19, 0.305), (0.2, 0.17), (0.17, 0.04), (0.105, -0.12)].map(|(x, y)| put(x, y)));
        let mut folds = BezPath::new();
        for (n, ((x, y, wide), (way, long))) in KNUCKLES.into_iter().zip(a.hand).enumerate() {
            let u = down(way);
            let across = Vec2::new(u.y, -u.x);
            let base = Point::new(x, y);
            let (back, tip) = (base - u * 0.03, base + u * long);
            let r = wide * 0.46;
            let (l, m) = (tip + across * r, tip - across * r);
            let [q0, q1, q2, q3, q4, q5] = [back + across * (wide / 2.0), back - across * (wide / 2.0), m, m + u * (r * 1.33), l + u * (r * 1.33), l].map(|q| put(q.x, q.y));
            let mut finger = BezPath::new();
            finger.move_to(q0);
            finger.line_to(q1);
            finger.line_to(q2);
            finger.curve_to(q3, q4, q5);
            finger.close_path();
            if finger.area() * whole.area() < 0.0 {
                finger = finger.reverse_subpaths();
            }
            whole.extend(finger);
            if n < 3 {
                let (way2, long2) = a.hand[n + 1];
                let shut = ((9.0 - (way - way2).abs()) / 5.0).clamp(0.0, 1.0);
                let curled = 1.0 - soft((long.min(long2) - 0.12) / 0.12);
                let m = Point::new(x - 0.045, mix(0.3, 0.33, curled));
                let to = m + down((way + way2) / 2.0) * (mix(long.min(long2) - 0.03, long.min(long2) - 0.03, curled) * shut).max(0.001);
                let pen = Stroke::new(0.028 * shut.max(0.01)).with_caps(Cap::Round);
                folds.extend(stroke(Line::new(put(m.x, m.y), put(to.x, to.y)).path_elements(0.01), &pen, &Default::default(), 0.002));
            }
        }
        if closed > 0.0 {
            let mut thumb = BezPath::new();
            thumb.move_to(put(0.19, 0.24));
            thumb.curve_to(put(0.12, 0.35), put(-0.1, 0.36), put(-0.11, 0.22));
            folds.extend(stroke(thumb, &Stroke::new(0.028 * closed).with_caps(Cap::Round), &Default::default(), 0.002));
        }
        fill(out, whole, skin);
        fill(out, folds, shaded(skin, 0.24));
        if !self.short {
            fill(out, limb(s, e, w, &[0.5, 0.44, 0.38, 0.33, 0.29], 0.1, 0.97, true), cloth);
        }
    }

    fn looking(&self, out: &mut Vec<Part>, p: &Pose, at: Affine, skin: Color, hair: Color) {
        let first = out.len();
        let look = LOOKS[self.look];
        let balls = |list: &[(f64, f64, f64)]| {
            let mut b = BezPath::new();
            list.iter().for_each(|c| b.extend(Circle::new((c.0, c.1), c.2).to_path(0.002)));
            b
        };
        match look {
            "long" => fill(out, svg("M0 -.66C-.42 -.66 -.6 -.3 -.57 .1C-.55 .4 -.64 .6 -.5 .7C-.3 .78 .3 .78 .5 .7C.64 .6 .55 .4 .57 .1C.6 -.3 .42 -.66 0 -.66Z"), darker(hair, 0.14)),
            "bun" => fill(out, balls(&[(0.0, -0.76, 0.23)]), darker(hair, 0.1)),
            "curly" => fill(out, balls(&[(-0.44, -0.26, 0.2), (0.44, -0.26, 0.2), (-0.5, 0.02, 0.15), (0.5, 0.02, 0.15), (-0.27, -0.5, 0.23), (0.27, -0.5, 0.23), (0.0, -0.6, 0.23)]), hair),
            "hijab" => fill(out, svg("M0 -.68C-.42 -.68 -.6 -.34 -.56 .1C-.54 .46 -.46 .74 0 .76C.46 .74 .54 .46 .56 .1C.6 -.34 .42 -.68 0 -.68Z"), hair),
            _ => {}
        }
        if look != "hijab" {
            fill(out, balls(&[(-0.43, 0.03, 0.095), (0.43, 0.03, 0.095)]), darker(skin, 0.07));
        }
        fill(out, svg(FACE), skin);
        self.features(out, p, skin, hair);
        self.fringe(out, hair);
        self.worn(out, p.t, 0.0, None);
        out[first..].iter_mut().for_each(|q| {
            q.path.apply_affine(at);
            q.width *= 1.08 * self.large;
        });
    }

    fn features(&self, out: &mut Vec<Part>, p: &Pose, skin: Color, hair: Color) {
        let ink = Color::new([0.169, 0.102, 0.078, 1.0]);
        let look = LOOKS[self.look];
        if look == "beard" {
            fill(out, svg("M-.435 -.04C-.44 .42 -.24 .61 0 .61C.24 .61 .44 .42 .435 -.04C.39 .08 .3 .13 .21 .13C.12 .11 .06 .15 0 .15C-.06 .15 -.12 .11 -.21 .13C-.3 .13 -.39 .08 -.435 -.04Z"), hair);
        }
        fill(out, { let mut b = Ellipse::new((-0.27, 0.15), (0.075, 0.05), 0.0).to_path(0.002); b.extend(Ellipse::new((0.27, 0.15), (0.075, 0.05), 0.0).to_path(0.002)); b }, Color::new([0.894, 0.341, 0.18, 1.0]));
        out.last_mut().unwrap().opacity = if look == "beard" { 0.0 } else { 0.2 };
        let lift = 0.03 * p.talk + 0.035 * p.stress + 0.07 * p.wow;
        let sad = 0.04 * (0.2 - p.curl).clamp(0.0, 1.0);
        let mut brows = BezPath::new();
        for side in [-1.0, 1.0] {
            brows.move_to((side * 0.23, -0.17 - lift + sad));
            brows.quad_to((side * 0.16, -0.215 - lift), (side * 0.09, -0.175 - lift - sad));
        }
        line(out, brows, if look == "hijab" { ink } else { darker(hair, 0.15) }, 0.04);
        let high = 0.058 * (p.lid * (1.0 - 0.45 * p.hot)).max(0.16);
        let mut eyes = BezPath::new();
        EYES.iter().for_each(|e| eyes.extend(Ellipse::new(*e, (0.043, high), 0.0).to_path(0.002)));
        fill(out, eyes, ink);
        line(out, svg("M-.035 .09Q0 .125 .035 .09"), darker(skin, 0.28), 0.032);
        let light = look == "beard" && hair.components[..3].iter().sum::<f32>() < 1.2;
        let lip = if light { Color::new([0.93, 0.8, 0.75, 1.0]) } else { ink };
        let y = if look == "beard" { 0.27 } else { 0.23 };
        if let Some(m) = p.says {
            speaking(out, m, Point::new(0.0, y), skin, lip);
        }
        let hidden = if p.says.is_some() { 0.0 } else { 1.0 };
        let (m, curl, w) = (p.talk.max(p.wow * 0.85), p.curl - 1.4 * p.hot, 0.12 + 0.05 * (p.curl - 1.0).max(0.0));
        let mut open = BezPath::new();
        open.move_to((-w, y));
        open.quad_to((0.0, y + mix(0.1, 0.02, m) * curl), (w, y));
        open.quad_to((w * 0.7, y + mix(0.05 * curl, 0.2, m)), (0.0, y + mix(0.052 * curl, 0.21, m)));
        open.quad_to((-w * 0.7, y + mix(0.05 * curl, 0.2, m)), (-w, y));
        open.close_path();
        fill(out, open, ink);
        out.last_mut().unwrap().opacity = hidden;
        let mut smile = BezPath::new();
        smile.move_to((-w - 0.01, y));
        smile.quad_to((0.0, y + mix(0.11, 0.02, m) * curl), (w + 0.01, y));
        line(out, smile, lip, 0.036);
        out.last_mut().unwrap().opacity = hidden;
    }

    fn fringe(&self, out: &mut Vec<Part>, hair: Color) {
        let balls = |list: &[(f64, f64, f64)]| {
            let mut b = BezPath::new();
            list.iter().for_each(|c| b.extend(Circle::new((c.0, c.1), c.2).to_path(0.002)));
            b
        };
        match LOOKS[self.look] {
            "short" | "beard" => fill(out, svg("M-.46 .0C-.54 -.42 -.32 -.69 .02 -.69C.36 -.69 .54 -.42 .46 .0C.43 -.12 .41 -.2 .35 -.28C.15 -.21 -.1 -.25 -.25 -.37C-.34 -.28 -.43 -.14 -.46 .0Z"), hair),
            "long" | "bun" => fill(out, svg("M0 -.63C-.36 -.65 -.55 -.36 -.47 .1C-.43 -.1 -.28 -.24 -.06 -.42C.1 -.28 .36 -.2 .47 .1C.55 -.36 .36 -.65 0 -.63Z"), hair),
            "curly" => fill(out, balls(&[(-0.3, -0.36, 0.14), (-0.1, -0.43, 0.14), (0.11, -0.43, 0.14), (0.31, -0.36, 0.14)]), hair),
            _ => fill(out, svg("M-.45 .0C-.48 -.62 .48 -.62 .45 .0C.4 -.46 -.4 -.46 -.45 .0Z"), darker(hair, 0.12)),
        }
    }

    fn head(&self, all: &mut Vec<Part>, p: &Pose, at: Affine, skin: Color, hair: Color) {
        if self.front {
            return self.looking(all, p, at, skin, hair);
        }
        let first = all.len();
        let ink = Color::new([0.169, 0.102, 0.078, 1.0]);
        let x = 0.04 + 0.05 * (1.0 - p.view);
        let out = all;
        let look = LOOKS[self.look];
        let balls = |list: &[(f64, f64, f64)]| {
            let mut b = BezPath::new();
            list.iter().for_each(|c| b.extend(Circle::new((c.0, c.1), c.2).to_path(0.002)));
            b
        };
        match look {
            "long" => fill(out, round(&[(-0.02, -0.56), (-0.36, -0.44), (-0.47, -0.1), (-0.46, 0.3), (-0.48, 0.62), (-0.32, 0.76), (-0.06, 0.7), (0.06, 0.45), (0.2, 0.0)].map(Point::from)), darker(hair, 0.12)),
            "bun" => fill(out, balls(&[(-0.3, -0.58, 0.21)]), hair),
            "curly" => fill(out, balls(&[(-0.34, -0.34, 0.22), (-0.42, -0.06, 0.2), (-0.36, 0.18, 0.16), (-0.12, -0.52, 0.23), (0.14, -0.55, 0.2), (0.32, -0.4, 0.15)]), hair),
            "hijab" => fill(out, round(&[(-0.02, -0.62), (-0.4, -0.44), (-0.48, -0.05), (-0.44, 0.36), (-0.5, 0.62), (-0.2, 0.82), (0.24, 0.78), (0.34, 0.55), (0.4, 0.2), (0.42, -0.3), (0.24, -0.58)].map(Point::from)), hair),
            _ => {}
        }
        fill(out, svg("M-.35 -.1C-.37 -.42 -.2 -.52 .02 -.52C.27 -.52 .38 -.36 .385 -.14C.39 -.02 .39 .1 .36 .22C.32 .4 .22 .5 .1 .5C-.06 .5 -.2 .36 -.28 .2C-.33 .1 -.345 0 -.35 -.1Z"), skin);
        if look == "beard" {
            fill(out, svg("M-.27 .06C-.26 .3 -.12 .5 .1 .53C.24 .53 .34 .42 .375 .2C.33 .16 .26 .15 .2 .15C.12 .15 .06 .16 .0 .2C-.1 .22 -.2 .16 -.22 .04Z"), hair);
        }
        fill(out, Ellipse::new((x - 0.04, 0.13), (0.07, 0.045), 0.0).to_path(0.002), Color::new([0.894, 0.341, 0.18, 1.0]));
        out.last_mut().unwrap().opacity = if look == "beard" { 0.0 } else { 0.16 };
        if look != "hijab" {
            fill(out, round(&[(-0.21, -0.06), (-0.29, -0.1), (-0.34, -0.02), (-0.31, 0.1), (-0.23, 0.14), (-0.18, 0.06)].map(Point::from)), skin);
            line(out, svg("M-.28 -.02Q-.23 .0 -.25 .07"), darker(skin, 0.14), 0.03);
        }
        let lift = 0.03 * p.talk + 0.035 * p.stress + 0.07 * p.wow;
        let shift = |b: BezPath, dy: f64| Affine::translate((x, dy)) * b;
        line(out, shift(svg("M-.01 -.15Q.06 -.19 .13 -.155M.23 -.155Q.29 -.185 .335 -.145"), -lift), if matches!(look, "beard" | "hijab") { ink } else { hair }, 0.04);
        let mut eyes = Ellipse::new((x + 0.06, -0.03), (0.033, 0.046 * (p.lid * (1.0 - 0.45 * p.hot)).max(0.18)), 0.0).to_path(0.002);
        eyes.extend(Ellipse::new((x + 0.28, -0.03), (0.033, 0.046 * (p.lid * (1.0 - 0.45 * p.hot)).max(0.18)), 0.0).to_path(0.002));
        fill(out, eyes, ink);
        line(out, shift(svg("M.19 0Q.25 .09 .17 .11"), 0.0), darker(skin, 0.28), 0.035);
        let light = look == "beard" && hair.components[..3].iter().sum::<f32>() < 1.2;
        let lip = if light { Color::new([0.93, 0.8, 0.75, 1.0]) } else { ink };
        let (y, m) = (0.21 + if look == "beard" { 0.04 } else { 0.0 }, p.talk);
        let m = m.max(p.wow * 0.85);
        let grin = 0.055 * (p.curl - 1.0).max(0.0);
        if let Some(m) = p.says {
            speaking(out, m, Point::new(x + 0.16, y), skin, lip);
        }
        let hidden = if p.says.is_some() { 0.0 } else { 1.0 };
        let curl = p.curl - 1.4 * p.hot;
        let mut open = BezPath::new();
        open.move_to((x + 0.06 - grin, y));
        open.quad_to((x + 0.16, y + mix(0.11, 0.04, m) * curl), (x + 0.26 + grin, y - 0.005));
        open.quad_to((x + 0.24, y + mix(0.05 * curl, 0.21, m)), (x + 0.15, y + mix(0.052 * curl, 0.22, m)));
        open.quad_to((x + 0.07, y + mix(0.05 * curl, 0.19, m)), (x + 0.06 - grin, y));
        open.close_path();
        fill(out, open, ink);
        out.last_mut().unwrap().opacity = hidden;
        let mut smile = BezPath::new();
        smile.move_to((x + 0.05 - grin, y + 0.01));
        smile.quad_to((x + 0.16, y + mix(0.11, 0.04, m) * curl), (x + 0.27 + grin, y));
        line(out, smile, lip, 0.035);
        out.last_mut().unwrap().opacity = hidden;
        let mut drops = BezPath::new();
        for i in 0..3 {
            let gone = (p.drip + i as f64 / 3.0).rem_euclid(1.0);
            let big = (PI * gone).sin().max(0.0) * p.hot;
            let at = Point::new(-0.5 - 0.3 * gone + 0.06 * i as f64, -0.5 + 0.75 * gone * gone);
            drops.extend(Affine::translate(at.to_vec2()) * Affine::scale(big.max(0.001)) * svg("M0 -.13C.03 -.06 .07 -.02 .07 .03A.07 .07 0 0 1 -.07 .03C-.07 -.02 -.03 -.06 0 -.13Z"));
        }
        fill(out, drops, Color::from_rgb8(0x5b, 0xb4, 0xe0));
        match look {
            "short" => fill(out, svg("M-.36 .04C-.46 -.2 -.42 -.52 -.14 -.62C.1 -.7 .36 -.62 .41 -.38C.42 -.32 .4 -.27 .385 -.24C.3 -.34 .16 -.36 .0 -.33C-.12 -.31 -.18 -.22 -.19 -.08C-.22 -.12 -.3 -.12 -.3 -.02C-.3 .02 -.31 .06 -.33 .1Z"), hair),
            "long" | "bun" => fill(out, svg("M-.37 .06C-.45 -.24 -.38 -.52 -.12 -.6C.14 -.68 .38 -.54 .4 -.26C.3 -.28 .16 -.36 .08 -.48C.0 -.32 -.14 -.2 -.2 -.12C-.24 -.04 -.3 -.06 -.32 .02Z"), hair),
            "curly" => fill(out, balls(&[(-0.2, -0.4, 0.17), (0.02, -0.46, 0.16), (0.22, -0.42, 0.13), (-0.3, -0.22, 0.13)]), hair),
            "hijab" => fill(out, svg("M.0 -.64C-.4 -.6 -.5 -.2 -.44 .2C-.42 .5 -.3 .66 .04 .66C.24 .66 .36 .52 .38 .3C.3 .44 .2 .47 .1 .47C-.1 .47 -.2 .26 -.22 .0C-.22 -.26 -.08 -.42 .12 -.42C.26 -.42 .36 -.34 .39 -.2C.44 -.44 .28 -.66 .0 -.64Z"), darker(hair, 0.08)),
            _ => {}
        }
        self.worn(out, p.t, x, None);
        out[first..].iter_mut().for_each(|q| {
            q.path.apply_affine(at);
            q.width *= 1.08 * self.large;
        });
    }
}

fn speaking(out: &mut Vec<Part>, m: Mouth, at: Point, skin: Color, lip: Color) {
    let rest = 1.0 - (m.open * 7.0 + m.shut + m.bite + m.wide.abs()).min(1.0);
    let w = 0.12 * (1.0 + 0.32 * m.wide * (1.0 - 0.8 * m.shut));
    let h = 0.24 * m.open * (1.0 - 0.18 * m.wide.max(0.0));
    let round = (-m.wide).max(0.0) * (1.0 - m.shut);
    let up = h * (0.1 + 0.42 * round);
    let sag = 0.03 * rest + 0.004 + 0.012 * m.shut;
    let y = at.y + 0.022 - 0.008 * m.shut;
    let p = |dx: f64, dy: f64| Point::new(at.x + dx * w, y + dy);
    let edge = -0.012 - 0.018 * rest - 0.008 * m.shut;
    let top = |b: &mut BezPath| b.curve_to(p(-0.62 - 0.2 * round, sag - up * 1.33), p(0.62 + 0.2 * round, sag - up * 1.33), p(1.0, edge));
    let mut hole = BezPath::new();
    hole.move_to(p(-1.0, edge));
    top(&mut hole);
    hole.curve_to(p(0.86, sag + (h - up) * 1.33), p(-0.86, sag + (h - up) * 1.33), p(-1.0, edge));
    hole.close_path();
    fill(out, hole, Color::new([0.27, 0.07, 0.08, 1.0]));
    let mut tongue = BezPath::new();
    let low = sag + (h - up) * 0.93;
    let high = low - (h - up) * (0.4 + 0.45 * m.tongue) * ((m.open - 0.22) * 5.0).clamp(0.0, 1.0);
    tongue.move_to(p(-0.55, low - (low - high) * 0.35));
    tongue.curve_to(p(-0.35, high), p(0.35, high), p(0.55, low - (low - high) * 0.35));
    tongue.curve_to(p(0.35, low * 1.02), p(-0.35, low * 1.02), p(-0.55, low - (low - high) * 0.35));
    tongue.close_path();
    fill(out, tongue, Color::new([0.86, 0.38, 0.38, 1.0]));
    let tall = (0.045 * (1.0 - 0.7 * round)).min(h * 0.5).max(0.034 * m.bite);
    let mut teeth = BezPath::new();
    teeth.move_to(p(-0.8, edge * 0.5 - up * 0.42));
    teeth.curve_to(p(-0.5, sag - up * 1.05), p(0.5, sag - up * 1.05), p(0.8, edge * 0.5 - up * 0.42));
    teeth.curve_to(p(0.55, sag - up * 0.95 + tall * 1.25), p(-0.55, sag - up * 0.95 + tall * 1.25), p(-0.8, edge * 0.5 - up * 0.42));
    teeth.close_path();
    fill(out, teeth, Color::new([0.98, 0.97, 0.94, 1.0]));
    let mut above = BezPath::new();
    above.move_to(p(-1.0, edge));
    top(&mut above);
    line(out, above, lip, 0.032 + 0.01 * m.shut);
    let mut under = BezPath::new();
    under.move_to(p(-0.42, sag + (h - up) + 0.045 - 0.02 * m.bite));
    under.quad_to(p(0.0, sag + (h - up) + 0.062 - 0.02 * m.bite), p(0.42, sag + (h - up) + 0.045 - 0.02 * m.bite));
    line(out, under, darker(skin, 0.2), 0.024);
}

pub fn fill(out: &mut Vec<Part>, path: BezPath, c: Color) {
    out.push(Part { path, fill: Some(c), stroke: None, width: 0.0, opacity: 1.0 });
}

pub fn line(out: &mut Vec<Part>, path: BezPath, c: Color, width: f64) {
    out.push(Part { path, fill: None, stroke: Some(c), width, opacity: 1.0 });
}

pub fn meant(word: &str) -> bool {
    ["person", "people", "human", "man", "woman", "girl", "boy", "character", "customer", "worker", "runner", "walker", "somebody"].contains(&word.to_lowercase().as_str())
}

pub fn told() -> String {
    format!(
        "A drawn person who moves by themselves: <person id=\"ana\" look=\"bun\" x=\"300\" y=\"900\" size=\"600\" does=\"walk 700 at 0.5s, wave, talk at 5s for 2s\"/> inside an <svg>.\n\
        say: like talk, but the mouth follows the words of the <voice> in this scene, sound by sound, until they end; `for 2s` when somebody else speaks after them.\n\
        x and y are the ground between the feet, size is the height. Two people next to each other need about a third of size between them, an arm that points or waves as much again.\n\
        does: {}. Split with commas. `at 2s`, or words of the voice, says when; without it, it begins when the one before is over. `for 1.5s` says how long.\n\
        sit: on something behind them, a bench or a chair; the seat is 0.2 of the size high, `sit 150` says another height, and its middle is 0.18 of the size behind x. Written first and without a second, they sit from the start. They stay there, also while they wave or talk, until `stand` or the next way. mop: wipe the brow, hot or tired. reach 800 420: the hand goes exactly there, as far as the arm is long. hold: both hands in front of the chest.\n\
        Shapes inside lie in the hand that is nearer to you and go with it, 0 0 is the palm: <person does=\"walk 900\"><thing name=\"bag\" x=\"0\" y=\"60\" size=\"150\"/></person>. With `hold` they are carried in both hands.\n\
        walk 700, hurry 700, run 700: the x where they stop; hurry leans forward with quick steps. The steps, the time and the side they face follow from the way. point 800 420: the x and y they point at. phone, talk, think, point, reach, hold and mop go on until the next one, stand ends them.\n\
        look: {}. skin: 1, light, to 6, dark, or a colour. hair (the scarf of hijab too), top, legs, shoes, apron: colours. sleeves=\"short\". faces=\"left\". faces=\"you\" looks at the viewer, also while sitting, with a large friendly head (head=\"1.55\", 1 is grown-up): best for a playful film, close to us or sitting side by side.\n\
        wears=\"headphones until 5s, glasses\": {}, each with a colour if you like; it goes with the head. face=\"calm, smile at 3s\": {}.\n\
        twirl: once round on the toes, arms and hair flying, with side and back; `twirl 2 for 2s` is two rounds. turn: half round, then we see the back; the next `turn` brings the face again. From behind they can only stand, twirl and turn.\n\
        They breathe and blink while they stand.",
        DEEDS.join(", "),
        LOOKS.join(", "),
        WORN.map(|k| k.0).join(", "),
        FACES.map(|k| k.0).join(", ")
    )
}

pub fn number(v: &str, k: &str) -> Result<f64, String> {
    let read = v.trim().trim_end_matches("px").parse::<f64>().ok().filter(|x| x.is_finite());
    if read.is_some_and(|x| x.abs() > 100_000.0) {
        return Err(format!("{k}=\"{v}\" is far outside every picture, 100000 is the most"));
    }
    read.ok_or(if v.contains('{') { format!("{k}=\"{v}\": a person moves with does=\"walk 600 at 1s\", not with a formula") } else { format!("{k}=\"{v}\" is not a number") })
}

pub fn tone(v: &str) -> Result<Color, String> {
    const SKINS: [&str; 6] = ["#f6d3bd", "#e8b496", "#cf9270", "#ad7452", "#86553a", "#5c3a2a"];
    let named = v.trim().parse::<usize>().ok().and_then(|n| SKINS.get(n.wrapping_sub(1)));
    crate::style::color(named.copied().unwrap_or(v)).map_err(|m| format!("skin: {m}. Or a number from 1, light, to 6, dark"))
}

pub struct Said<'a> {
    pub deed: &'a str,
    pub name: &'a str,
    pub rest: Vec<&'a str>,
    pub late: Option<&'a str>,
    pub long: Option<f64>,
}

pub fn said(does: &str) -> Result<Vec<Said<'_>>, String> {
    does.split([',', ';']).map(str::trim).filter(|d| !d.is_empty()).map(|deed| {
        let (head, late) = deed.split_once(" at ").map_or((deed, None), |(h, w)| (h.trim(), Some(w.trim())));
        let (late, after) = late.and_then(|w| w.rsplit_once(" for ")).map_or((late, None), |(w, l)| (Some(w.trim()), Some(l)));
        let (head, long) = head.split_once(" for ").map_or((head, after), |(h, l)| (h.trim(), Some(l)));
        let long = long.map(|l| crate::style::seconds(l.trim()).ok().filter(|s| *s > 0.0).ok_or(format!("\"{deed}\": after `for` comes a time like 2s"))).transpose()?;
        let mut words = head.split_whitespace();
        let name = words.next().unwrap_or("");
        Ok(Said { deed, name, rest: words.filter(|w| *w != "to").collect(), late, long })
    }).collect()
}

pub fn read(get: &dyn Fn(&str) -> Option<String>, when: &mut dyn FnMut(&str) -> Result<f64, String>, words: &Speech) -> Result<Person, String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let foot = Point::new(number(&get("x").ok_or("<person> needs x and y: the point on the ground between the feet")?, "x")?, number(&get("y").ok_or("<person> needs x and y: the point on the ground between the feet")?, "y")?);
    let size = number(&get("size").unwrap_or("600".into()), "size")?;
    if size <= 0.0 {
        return Err(format!("size=\"{size}\": the height of a person is more than 0"));
    }
    let front = get("faces").is_some_and(|f| f.trim() == "you");
    let large = get("head").map_or(Ok(if front { 1.55 } else { 1.0 }), |v| number(&v, "head"))?;
    if !(0.8..=2.2).contains(&large) {
        return Err(format!("head=\"{large}\": how large the head is, from 0.8 to 2.2. 1 is a grown person, 1.5 a friendly cartoon"));
    }
    let unit = size / (TALL + 1.1 * (large - 1.0));
    let look = get("look").unwrap_or("short".into());
    let look = LOOKS.iter().position(|l| *l == look.trim()).ok_or(format!("look=\"{look}\" is not known. There are: {}", LOOKS.join(", ")))?;
    const USUAL: [[&str; 5]; 6] = [
        ["#cf9270", "#3a2218", "#e4572e", "#1b2a41", "#fff3d6"],
        ["#f6d3bd", "#a94f24", "#2aa7a0", "#1b2a41", "#e4572e"],
        ["#5c3a2a", "#140c08", "#fff3d6", "#e4572e", "#1b2a41"],
        ["#86553a", "#1e120d", "#f5b841", "#2aa7a0", "#e4572e"],
        ["#ad7452", "#2b1a14", "#fff3d6", "#7d5730", "#1b2a41"],
        ["#e8b496", "#7a3b52", "#5b6ee1", "#1b2a41", "#fff3d6"],
    ];
    let color = |k: &str, usual: &str| {
        let v = get(k).unwrap_or(usual.into());
        if k == "skin" { tone(&v) } else { crate::style::color(&v).map_err(|m| format!("{k}: {m}")) }
    };
    let u = USUAL[look];
    let colors = [color("skin", u[0])?, color("hair", u[1])?, color("top", u[2])?, color("legs", u[3])?, color("shoes", u[4])?, color("apron", "#e4572e")?];
    let short = match get("sleeves").as_deref().map(str::trim) {
        None | Some("long") => false,
        Some("short") => true,
        Some(v) => return Err(format!("sleeves=\"{v}\": write long or short")),
    };
    let faces = match get("faces").as_deref().map(str::trim) {
        None => None,
        Some("right") => Some(1.0),
        Some("left") => Some(-1.0),
        Some("you") => None,
        Some(v) => return Err(format!("faces=\"{v}\": write left, right or you")),
    };
    let (mut trips, mut acts, mut turns, mut seats): (Vec<Trip>, Vec<Act>, Vec<(f64, f64)>, Vec<Seat>) = (vec![], vec![], vec![], vec![]);
    let mut spins: Vec<Spin> = vec![];
    let (mut spot, mut free, mut open) = (0.0, 0.0_f64, None::<usize>);
    let does = get("does").unwrap_or("stand".into());
    let mut deeds: Vec<(String, f64)> = vec![];
    for Said { deed, name, rest, late, long } in said(&does)? {
        let told = late.map(&mut *when).transpose()?;
        let mut start = told.unwrap_or(free);
        let numbers = |n: usize, how: &str| {
            let v: Vec<f64> = rest.iter().filter_map(|w| number(w, name).ok()).collect();
            if v.len() == n && rest.len() == n { Ok(v) } else { Err(format!("\"{deed}\" can't be read. {how}")) }
        };
        if !DEEDS.contains(&name) {
            let near = crate::known::closest(name, &DEEDS).map_or(String::new(), |k| format!(" Did you mean {k}?"));
            return Err(format!("does=\"{deed}\": a person can't {name}.{near} There are: {}. More than one goes with commas: does=\"walk 600 at 0.5s, wave at 3s\"", DEEDS.join(", ")));
        }
        if let Some((before, _)) = deeds.last().filter(|b| start < b.1 - 1e-6 && name != "nod") {
            return Err(format!("\"{deed}\" starts at {start:.2}s, before \"{before}\" which is written before it. Write them in the order they happen"));
        }
        if name != "nod" {
            deeds.push((deed.to_string(), start));
        }
        let away = spins.last().map_or(0.0, |s| s.from + s.by);
        if let Some(s) = spins.last().filter(|s| start < s.end - 1e-6) {
            return Err(format!("\"{deed}\" starts at {start:.2}s, but they are still turning until {:.2}s. Start it then", s.end));
        }
        if away % 360.0 != 0.0 && !matches!(name, "turn" | "twirl" | "stand" | "nod") {
            return Err(format!("\"{deed}\": they turn their back to us since {:.2}s, and from behind a person can only stand, twirl and turn. Write `turn` before it, then they face us again", spins.last().map_or(0.0, |s| s.start)));
        }
        if matches!(name, "twirl" | "turn") {
            let twirl = name == "twirl";
            let rounds = if rest.is_empty() { 1.0 } else { numbers(if twirl { 1 } else { 0 }, if twirl { "Write `twirl`, or `twirl 2` for two rounds" } else { "Write `turn`: half round, so that we see the back. The next `turn` brings the face again" })?[0] };
            if !(1.0..=6.0).contains(&rounds) || rounds.fract() != 0.0 {
                return Err(format!("\"{deed}\": a twirl has 1 to 6 whole rounds"));
            }
            if let Some(w) = trips.last().filter(|w: &&Trip| start < w.end() - 1e-6) {
                return Err(format!("\"{deed}\" starts at {start:.2}s, but they are still on their way until {:.2}s. Start it then", w.end()));
            }
            if seats.last().is_some_and(|s: &Seat| start < s.end - 1e-6) {
                return Err(format!("\"{deed}\": they sit. Let them get up first: `stand, {name}`"));
            }
            let (time, least) = (long.unwrap_or(if twirl { 0.5 + 0.65 * rounds } else { 0.7 }), if twirl { 0.4 * rounds } else { 0.3 });
            if time < least {
                return Err(format!("\"{deed}\" is too fast to be seen. `for {least:.1}s` or more"));
            }
            acts.iter_mut().for_each(|a| a.end = a.end.min(start + RAMP));
            open = None;
            spins.push(Spin { start, end: start + time, from: away, by: if twirl { 360.0 * rounds } else { 180.0 }, twirl });
            free = start + time;
            continue;
        }
        if let Some(s) = seats.last_mut().filter(|s: &&mut Seat| s.end.is_infinite() && matches!(name, "walk" | "hurry" | "run" | "stand" | "sit")) {
            if name == "sit" {
                return Err(format!("\"{deed}\": they sit already, since {:.2}s", s.start));
            }
            let up = match told {
                Some(t) if name != "stand" => t,
                _ => start + SIT,
            };
            if up - SIT < s.start + SIT - 1e-6 {
                return Err(format!("\"{deed}\" comes too early: they need {SIT}s to sit down and {SIT}s to get up again. Start it at {:.2}s or later", s.start + SIT * if name == "stand" { 1.0 } else { 2.0 }));
            }
            s.end = up;
            if name != "stand" {
                start = up;
            }
        }
        if name == "sit" {
            let high = if rest.is_empty() { SEAT } else { numbers(1, "Write `sit`, or `sit 150`: how high the seat is above their feet")?[0] / unit };
            if !(0.5..=2.2).contains(&high) {
                return Err(format!("\"{deed}\": a seat for somebody {size:.0} high is between {:.0} and {:.0} high", 0.5 * unit, 2.2 * unit));
            }
            if let Some(w) = trips.last().filter(|w: &&Trip| start < w.end() - 1e-6) {
                return Err(format!("\"{deed}\" starts at {start:.2}s, but they are still on their way until {:.2}s. Start it then", w.end()));
            }
            if told.is_none() && deeds.len() == 1 {
                seats.push(Seat { start: -SIT, end: f64::INFINITY, high });
                free = long.unwrap_or(0.0);
                continue;
            }
            seats.push(Seat { start, end: f64::INFINITY, high });
            free = start + long.unwrap_or(0.0).max(SIT);
            continue;
        }
        if matches!(name, "walk" | "hurry" | "run") {
            let to = (numbers(1, &format!("Write `{name} 600`: the x where they stop"))?[0] - foot.x) / unit;
            let (run, hurry, far) = (name == "run", name == "hurry", (to - spot).abs());
            if far < 0.4 {
                return Err(format!("\"{deed}\": they stand there already, at x {:.0}", foot.x + spot * unit));
            }
            if let Some(w) = trips.last().filter(|w: &&Trip| start < w.end() - 1e-6) {
                return Err(format!("\"{deed}\" starts at {start:.2}s, but they are still on their way until {:.2}s. Start it then, or give the way before it less time: `for 1.5s`", w.end()));
            }
            let (stride, beat, least) = if run { (4.0, 0.34, 0.2) } else if hurry { (2.7, 0.4, 0.25) } else { (2.6, 0.5, 0.29) };
            let mut steps = (far / stride).round().max(1.0);
            if steps > 200.0 {
                return Err(format!("\"{deed}\" is a way of more than 200 steps for somebody {size:.0} high. Check the x and the size"));
            }
            if let Some(l) = long {
                steps = steps.max((l / if run { 0.42 } else if hurry { 0.46 } else { 0.64 } - 1.0).round().min(60.0));
                if l / (steps + 1.0) < least {
                    let need = least * (steps + 1.0);
                    return Err(format!("\"{deed}\": {:.0} units in {l}s is too fast to {name} at this size. {}`for {:.1}s` or more", far * unit, if run { "Give it " } else { "Write run, or give it " }, need + 0.05));
                }
            }
            let time = long.unwrap_or((steps + 1.0) * beat);
            let widest = if run { 3.5 } else { 2.9 };
            while far / steps > widest && time / (steps + 2.0) >= least {
                steps += 1.0;
            }
            let way = (to - spot).signum();
            if let Some(a) = open.map(|a| &mut acts[a]).filter(|a: &&mut Act| matches!(a.deed, Deed::Point(p) | Deed::Reach(p) if ((p.x - foot.x) / unit - to) * way < 0.0)) {
                a.end = a.end.min(start + RAMP);
            }
            turns.push((start, way));
            trips.push(Trip { start, time, from: spot, to, steps: steps as usize, run, hurry });
            (spot, free) = (to, start + time);
            continue;
        }
        let (what, usual) = match name {
            "wave" => (Deed::Wave, Some(2.0)),
            "point" | "reach" => {
                let p = numbers(2, &format!("Write `{name} 800 420`: the x and y they {name} {}", if name == "point" { "at" } else { "to" }))?;
                if let Some(w) = trips.last().filter(|w: &&Trip| start < w.end()) {
                    let now = foot.x + (w.from + w.side() * w.travelled(w.phase(long.map_or(w.end(), |l| w.end().min(start + l))))) * unit;
                    if (p[0] - now) * w.side() < 0.0 {
                        return Err(format!("\"{deed}\": they pass that place on their way and it lies behind them before they stop at {:.2}s. Point then, or at something further on", w.end()));
                    }
                } else {
                    turns.push((start, if p[0] >= foot.x + spot * unit { 1.0 } else { -1.0 }));
                }
                let to = Point::new(p[0], p[1]);
                (if name == "point" { Deed::Point(to) } else { Deed::Reach(to) }, None)
            }
            "hold" => (Deed::Hold, None),
            "mop" => (Deed::Mop, Some(2.4)),
            "phone" => (Deed::Phone, None),
            "talk" => (Deed::Talk, None),
            "say" => {
                let to = start + long.unwrap_or(f64::INFINITY);
                let last = words.bits.iter().filter(|b| b.sound != '-' && b.to > start && b.from < to).map(|b| b.to).fold(0.0, f64::max);
                if last <= 0.0 {
                    return Err(format!("\"{deed}\": nobody speaks {}. The mouth follows the words of a <voice> in this scene. Without a voice write talk", if long.is_some() { format!("from {start:.2} to {to:.2}s") } else { format!("after {start:.2}s") }));
                }
                (Deed::Say, Some((last - start).max(RAMP) + 0.35))
            }
            "cheer" => (Deed::Cheer, Some(2.35)),
            "nod" => (Deed::Nod, Some(1.4)),
            "think" => (Deed::Think, None),
            _ => {
                if let Some(a) = open.take() {
                    let a: &mut Act = &mut acts[a];
                    a.end = a.end.min(start + RAMP);
                }
                free = (start + long.unwrap_or(0.0)).max(seats.last().map_or(0.0, |s| if s.end.is_finite() { s.end } else { 0.0 }));
                continue;
            }
        };
        if !matches!(name, "point" | "reach") && !rest.is_empty() {
            return Err(format!("\"{deed}\" can't be read: after {name} comes only `at 2s` and `for 1.5s`"));
        }
        if let Some(a) = open.filter(|_| name != "nod") {
            acts[a].end = acts[a].end.min(start + RAMP);
        }
        let end = long.or(usual).map_or(f64::INFINITY, |l| start + l);
        acts.push(Act { deed: what, start, end });
        if name != "nod" {
            open = Some(acts.len() - 1);
        }
        free = if end.is_finite() { end } else { start + RAMP };
    }
    turns.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(f) = faces {
        turns.insert(0, (f64::NEG_INFINITY, f));
    }
    turns.dedup_by(|b, a| a.1 == b.1);
    let mut worn = vec![];
    for w in get("wears").unwrap_or_default().split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let (head, to) = w.split_once(" until ").map_or((w, None), |(a, b)| (a, Some(b.trim())));
        let (head, from) = head.split_once(" at ").map_or((head, None), |(a, b)| (a, Some(b.trim())));
        let mut all = head.split_whitespace();
        let name = all.next().unwrap_or("");
        let kind = WORN.iter().position(|k| k.0 == name).ok_or(format!("wears=\"{w}\": there is no {name}. There are: {}. With a colour and times: wears=\"headphones #2b2f3a until 5s\"", WORN.map(|k| k.0).join(", ")))?;
        let color = crate::style::color(all.next().unwrap_or(WORN[kind].1)).map_err(|m| format!("wears: {m}"))?;
        worn.push(Worn { kind, color, from: from.map(&mut *when).transpose()?.unwrap_or(f64::NEG_INFINITY), to: to.map(&mut *when).transpose()?.unwrap_or(f64::INFINITY) });
    }
    let mut moods: Vec<(usize, f64)> = vec![];
    for f in get("face").unwrap_or_default().split(',').map(str::trim).filter(|f| !f.is_empty()) {
        let (name, at) = f.split_once(" at ").map_or((f, None), |(a, b)| (a.trim(), Some(b.trim())));
        let kind = FACES.iter().position(|k| k.0 == name).ok_or(format!("face=\"{f}\": there is no {name}. There are: {}. In turn: face=\"calm, smile at 3s\"", FACES.map(|k| k.0).join(", ")))?;
        let at = at.map(&mut *when).transpose()?.unwrap_or(f64::NEG_INFINITY);
        if moods.last().is_some_and(|m| at <= m.1) {
            return Err(format!("face=\"{f}\" has to come after the face before it: face=\"calm, smile at 3s\""));
        }
        moods.push((kind, at));
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    Ok(Person { id, foot, unit, look, short, apron: get("apron").is_some(), colors, speech: acts.iter().any(|a| a.deed == Deed::Say).then(|| words.clone()), trips, acts, turns, spins, seats, deeds, front, large, worn, moods })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(does: &str) -> Person {
        read(&|k| match k {
            "x" => Some("100".into()),
            "y" => Some("900".into()),
            "size" => Some("686".into()),
            "does" => Some(does.into()),
            _ => None,
        }, &mut |w| crate::style::seconds(w), &Speech::new(&[("Maybe".into(), 1.0, 1.5), ("a".into(), 1.5, 1.6), ("map".into(), 1.6, 2.0)], "en"))
        .unwrap()
    }

    #[test]
    fn who_walks_one_way_never_looks_the_other() {
        for does in ["walk 1500 at 0s, point 1600 300 at 1s", "point 700 300, walk 1500 at 1s", "point 1500 200 at 0.5s, walk 600 at 2s", "point -300 200 at 0.5s, walk 900 at 2s", "walk 900 at 0.5s, stand, point 100 200"] {
            let p = who(does);
            for k in 0..900 {
                let t = k as f64 / 60.0;
                if let Some(w) = p.trips.iter().find(|w| t > w.start && t < w.end()) {
                    assert_eq!(p.side(t), w.side(), "{does} at {t:.2}");
                }
            }
        }
    }

    fn joints(p: &Person, t: f64) -> Vec<Point> {
        let q = p.pose(t);
        let at = Vec2::new(p.spot(t) * p.side(t), 0.0);
        let mut out = vec![q.hip + at];
        for i in 0..2 {
            let hip = q.hip + Vec2::new((if i == 0 { -0.2 } else { 0.2 }) * q.view, 0.0);
            let knee = hip + down(q.legs[i].hip) * THIGH;
            out.extend([knee + at, knee + down(q.legs[i].hip - q.legs[i].knee) * SHIN + at]);
            let elbow = q.hip + down(q.arms[i].up) * UPPER;
            out.extend([elbow + at, elbow + down(q.arms[i].up + q.arms[i].bend) * FORE + at]);
        }
        out
    }

    #[test]
    fn no_joint_ever_jumps_and_no_planted_foot_slides() {
        for does in ["walk 900 at 0.5s, wave, talk for 2s", "run 1500 at 0.3s, cheer, think", "run 900", "run 400", "run 1700 at 0.5s", "walk 400 for 3s", "phone, walk 700 at 1s", "point 700 300 at 1s, nod, stand", "walk 260", "walk 700, sit, talk for 2s, walk 1300", "sit 110 at 0.2s, mop, stand", "sit, mop, walk 900", "hurry 800, mop at 0s, walk 1300", "hold, walk 700 at 1s, reach 800 500, stand"] {
            let p = who(does);
            let step = 1.0 / 480.0;
            let mut was = joints(&p, 0.0);
            for k in 1..(9.0 / step) as usize {
                let now = joints(&p, k as f64 * step);
                for (n, (a, b)) in was.iter().zip(&now).enumerate() {
                    assert!(a.distance(*b) < 40.0 * step, "{does}: joint {n} jumps {:.3} at {:.3} s", a.distance(*b), k as f64 * step);
                }
                was = now;
            }
            for w in &p.trips {
                for near in [true, false] {
                    let mut last: Option<Foot> = None;
                    for k in 0..=2000 {
                        let f = w.foot((w.steps + 1) as f64 * k as f64 / 2000.0, near);
                        if let Some(l) = last.filter(|l| l.tip.abs() < 1e-9 && f.tip.abs() < 1e-9 && l.at.y > -ANKLE - 1e-6 && f.at.y > -ANKLE - 1e-6) {
                            assert!(l.at.distance(f.at) < 1e-6, "{does}: a foot slides at step {k}");
                        }
                        last = Some(f);
                    }
                }
            }
        }
    }

    #[test]
    fn a_short_way_is_gone_in_steps_of_a_natural_length_and_takes_no_longer() {
        for (does, widest, time) in [("run 700 at 0.2s", 3.5, 2.0), ("walk 700 at 0.2s", 2.9, 3.0)] {
            let p = who(does);
            let w = &p.trips[0];
            let far = (w.to - w.from).abs();
            assert!(far / w.steps as f64 <= widest, "{does}: {} steps for {far:.1}", w.steps);
            assert!(w.time < time, "{does}: {:.2}", w.time);
        }
    }

    #[test]
    fn who_says_something_closes_the_lips_on_m_b_and_p() {
        let p = who("say at 0.8s");
        let mouth = |t: f64| p.pose(t).says.unwrap();
        for t in [1.0, 1.6] {
            assert!(mouth(t).shut > 0.95 && mouth(t).open < 0.02, "{t}: {:?}", mouth(t));
        }
        assert!((0..20).any(|i| mouth(1.6 + i as f64 * 0.02).open > 0.35) && mouth(2.6).open < 0.01 && mouth(0.4).open < 0.01);
        assert!(who("talk").pose(1.0).says.is_none());
    }

    #[test]
    fn who_twirls_shows_the_back_and_comes_round_without_a_jump() {
        for (look, faces) in LOOKS.into_iter().flat_map(|l| [(l, "you"), (l, "left")]) {
            let p = read(&|k| match k {
                "x" | "y" => Some("0".into()),
                "size" => Some("686".into()),
                "look" => Some(look.into()),
                "faces" => Some(faces.into()),
                "wears" => Some("cap, glasses, headphones".into()),
                "does" => Some("wave at 0s for 1s, twirl at 1s, turn at 3s, stand, turn at 5s, wave".into()),
                _ => None,
            }, &mut |w| crate::style::seconds(w), &Speech::new(&[], "en")).unwrap();
            let round = |t: f64| p.pose(t).facing.round;
            assert!(!round(0.9) && round(1.6) && !round(2.5) && round(4.5) && !round(6.0), "{look} {faces}");
            let wide = |t: f64| {
                let r = p.parts(t).iter().filter(|x| x.path.bounding_box().area() > 1.0).map(|x| x.path.bounding_box()).reduce(|a, b| a.union(b)).unwrap();
                (r.width(), r.height())
            };
            for k in 0..30 {
                let (w, h) = wide(3.0 + k as f64 / 30.0);
                assert!(w > 100.0 && h > 620.0, "{look} {faces}: {w:.0} x {h:.0} at {k}");
            }
            let hue = |t: f64, c: Color| p.parts(t).iter().filter(|x| x.fill == Some(c) && x.path.bounding_box().area() > 1.0).count();
            let ink = Color::new([0.169, 0.102, 0.078, 1.0]);
            assert!(hue(0.5, ink) > 0 && hue(4.5, ink) == 0, "{look} {faces}: the back of a head has no eyes");
            assert!(look != "curly" || hue(4.5, p.colors[1]) == 2, "{faces}: curls cover the back of the head");
            if faces == "you" {
                let box_of = |t: f64| p.parts(t).iter().filter(|x| x.opacity > 0.5 && x.path.bounding_box().area() > 1.0).map(|x| x.path.bounding_box()).reduce(|a, b| a.union(b)).unwrap();
                let (a, b) = (box_of(2.9999), box_of(3.01));
                assert!((a.x0 - b.x0).abs() < 9.0 && (a.x1 - b.x1).abs() < 9.0 && (a.y0 - b.y0).abs() < 9.0, "{look}: {a:?} {b:?}");
            }
        }
        for (does, want) in [("turn at 0s, walk 900", "turn their back"), ("walk 900 at 0s, twirl at 0.5s", "still on their way"), ("sit, twirl", "they sit"), ("twirl at 0s, wave at 0.3s", "still turning"), ("twirl 9", "1 to 6"), ("twirl for 0.1s", "too fast"), ("turn left", "half round")] {
            let said = read(&|k| match k { "x" | "y" => Some("0".into()), "does" => Some(does.into()), _ => None }, &mut |w| crate::style::seconds(w), &Speech::new(&[], "en")).unwrap_err();
            assert!(said.contains(want), "{does}: {said}");
        }
    }

    #[test]
    fn who_sits_keeps_the_feet_still_and_who_reaches_gets_there() {
        let p = who("sit at 1s, wave at 3s, stand at 6s");
        let foot = |t: f64, i: usize| {
            let q = p.pose(t);
            let hip = q.hip + Vec2::new((if i == 0 { -0.2 } else { 0.2 }) * q.view, 0.0);
            hip + down(q.legs[i].hip) * THIGH + down(q.legs[i].hip - q.legs[i].knee) * SHIN
        };
        for k in 0..480 {
            for i in 0..2 {
                assert!(foot(k as f64 / 60.0, i).distance(foot(0.0, i)) < 0.02, "foot {i} at {:.2}: {:?} {:?}", k as f64 / 60.0, foot(k as f64 / 60.0, i), foot(0.0, i));
            }
        }
        assert!((p.pose(4.0).hip.y + SEAT + UNDER).abs() < 1e-6 && p.pose(0.5).hip.y < -3.2 && p.pose(7.0).hip.y < -3.2);
        let p = who("reach 240 560 at 0s");
        let q = p.pose(2.0);
        let a = q.arms[1];
        let hand = q.hip + Vec2::new(0.37 * q.view, -1.8) + down(a.up) * UPPER + down(a.up + a.bend) * (FORE + 0.3);
        assert!((hand.x * 100.0 + 100.0 - 240.0).abs() < 8.0 && (hand.y * 100.0 + 900.0 - 560.0).abs() < 8.0, "{hand:?}");
    }

    #[test]
    fn every_person_is_made_of_the_same_parts_at_every_moment() {
        for look in LOOKS {
            let p = read(&|k| match k {
                "x" | "y" => Some("0".into()),
                "look" => Some(look.into()),
                "does" => Some("walk 900, sit, mop, wave, say at 9s, stand at 11s, twirl, turn".into()),
                _ => None,
            }, &mut |w| crate::style::seconds(w), &Speech::new(&[("Hello".into(), 9.5, 10.0)], "en")).unwrap();
            let n = p.parts(0.0).len();
            for k in 0..80 {
                let all = p.parts(k as f64 * 0.2);
                assert_eq!(all.len(), n);
                assert!(all.iter().all(|x| (x.path.elements().len() > 1 || x.stroke.is_some()) && x.path.is_finite()), "{look} at {k}");
            }
        }
    }
}
