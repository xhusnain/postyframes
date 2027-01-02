use crate::{
    people::{Part, darker, shaded, fill, line, number, said, soft, tone},
    style::Color,
};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use vello_cpu::kurbo::{Affine, BezPath, Circle, Point, RoundedRect, Shape, Vec2};

pub const DEEDS: [&str; 5] = ["tap", "swipe", "thumb", "hold", "leave"];
pub const OWN: &str = "x y size does skin sleeve from";
pub const SCREEN: (f64, f64) = (390.0, 846.0);
const COME: f64 = 0.55;
const GO: f64 = 0.45;
const TIP: Point = Point::new(-0.37, -1.02);
const POINTS: &str = "M-0.42 1.2 C-0.45 0.95 -0.5 0.8 -0.6 0.66 C-0.72 0.5 -0.84 0.36 -0.86 0.2 C-0.87 0.06 -0.72 0.02 -0.63 0.12 C-0.54 0.22 -0.47 0.29 -0.39 0.31 L-0.385 -0.99 C-0.385 -1.197 -0.115 -1.197 -0.115 -0.99 L-0.08 -0.22 C-0.04 -0.38 0.18 -0.38 0.21 -0.2 C0.26 -0.32 0.45 -0.3 0.47 -0.12 C0.52 -0.2 0.68 -0.16 0.69 0.02 C0.71 0.34 0.67 0.62 0.56 0.84 C0.49 0.97 0.45 1.05 0.44 1.2 Z";
const NAIL: &str = "M-0.325 -0.98 C-0.325 -1.09 -0.175 -1.09 -0.175 -0.98 L-0.185 -0.89 C-0.205 -0.855 -0.295 -0.855 -0.315 -0.89 Z";
const CREASES: [&str; 4] = ["M-0.08 -0.2 C-0.04 -0.08 -0.03 0.0 -0.04 0.08", "M0.21 -0.18 C0.235 -0.1 0.24 -0.02 0.23 0.05", "M0.47 -0.1 C0.485 -0.04 0.485 0.02 0.475 0.08", "M-0.39 0.31 C-0.34 0.36 -0.3 0.43 -0.285 0.52"];
const THUMB: [&str; 2] = [
    "M12.3125 5.53122C12.3125 2.63122 14.4375 1.94789 15.625 1.96872C18.0375 1.96872 18.7073 3.97771 18.9062 5.04681C19.1536 6.37617 18.9115 9.55588 18.8004 11.0156L18.7973 11.0573C18.956 11.0201 19.1274 10.9999 19.3125 10.9999H23.17C24.73 10.9999 26 12.2699 26 13.8299C26 14.636 25.7414 15.3646 25.2346 15.8807C26.2789 16.3414 27 17.3084 27 18.4237C27 19.4466 26.5373 20.3448 25.6357 20.8421C26.4591 21.353 27 22.2078 27 23.1737C27 24.2814 26.4574 25.2429 25.4024 25.7073C25.7767 26.0933 26 26.6677 26 27.5015C26 28.8805 25.0312 30.0031 23.17 30.0031H19.3125C19.2671 30.0031 19.2224 30.0021 19.1783 29.9999H16.0469C11 30 6 29 -2 29L-10 29L-10 18.2L-3 18.2C3 18.2 6.4 14.6 9.34062 12.605C10.3064 11.9608 11.215 11.3547 11.7969 10.4218C12.285 9.63906 12.3125 8.92181 12.3125 5.53122Z",
    "M19 11C17.9792 11.0312 15 11.5937 15 13.9687C15 15.2188 15.4688 15.9219 16.0313 16.3125C15.4688 16.5625 14.9688 17.4906 14.9688 18.6406C14.9688 19.9219 16.0313 20.8594 16.0313 20.8594C16.0313 20.8594 14.9688 21.8906 14.9688 23.125C14.9688 24.057 15.3774 24.7446 16.0313 25.2133C15.6771 25.413 14.9688 26.1062 14.9688 27.2812C14.9688 28.6824 16.277 29.856 18.8392 29.9611C17.5908 29.73 16.9844 28.5862 16.9844 27.5016C16.9844 27.1431 17.1185 26.5675 17.4514 26.0588H23C23.2761 26.0588 23.5 25.8349 23.5 25.5588C23.5 25.2826 23.2761 25.0588 23 25.0588H17.5889C17.1838 24.5287 16.9844 23.8413 16.9844 23.1738C16.9844 22.7584 17.1407 22.0855 17.5304 21.5H23C23.2761 21.5 23.5 21.2761 23.5 21C23.5 20.7239 23.2761 20.5 23 20.5H17.7507C17.2368 19.9509 16.9844 19.1748 16.9844 18.4238C16.9844 18.0665 17.1 17.5188 17.3803 17H23C23.2761 17 23.5 16.7761 23.5 16.5C23.5 16.2239 23.2761 16 23 16H17.8268C17.2634 15.4035 16.9844 14.5164 16.9844 13.83C16.9844 13.02 17.4266 11.2303 19.0002 11.0202L19 11Z",
];

#[derive(Clone, Debug)]
pub enum Aim {
    Spot(Point),
    Named(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Tap,
    Thumb,
    Hold,
}

#[derive(Clone, Debug)]
pub struct Stop {
    pub deed: String,
    pub at: f64,
    pub time: f64,
    pub from: Aim,
    pub to: Option<Aim>,
}

#[derive(Clone, Debug)]
pub struct Hand {
    id: u64,
    pub kind: Kind,
    pub stops: Vec<Stop>,
    pub leaves: f64,
    pub foot: Point,
    pub unit: f64,
    turn: f64,
    side: f64,
    far: f64,
    skin: Color,
    sleeve: Color,
}

fn spot(a: &Aim) -> Point {
    match a {
        Aim::Spot(p) => *p,
        Aim::Named(_) => Point::ZERO,
    }
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

struct Skin(Color, Color);

impl Skin {
    fn traced(&self, out: &mut Vec<Part>, at: Affine, shapes: &[&str]) {
        for (i, d) in shapes.iter().enumerate() {
            fill(out, at * BezPath::from_svg(d).unwrap_or_default(), if i == 0 { self.0 } else { self.1 });
        }
    }

    fn bar(&self, out: &mut Vec<Part>, (x, y): (f64, f64), to: f64, thick: f64, c: Color) {
        fill(out, RoundedRect::new(x, y - thick / 2.0, to, y + thick / 2.0, thick / 2.0).to_path(0.002), c);
    }
}

fn cuff(out: &mut Vec<Part>, at: Affine, c: Color, wide: f64) {
    let w = wide / 2.0;
    let mut arm = BezPath::new();
    arm.move_to((-w, 0.0));
    arm.curve_to((-w - 0.04, 1.0), (-w - 0.12, 2.5), (-w - 0.2, 14.0));
    arm.line_to((w + 0.2, 14.0));
    arm.curve_to((w + 0.12, 2.5), (w + 0.04, 1.0), (w, 0.0));
    arm.quad_to((0.0, 0.09), (-w, 0.0));
    arm.close_path();
    fill(out, at * arm, c);
    let mut seam = BezPath::new();
    seam.move_to((-w + 0.02, 0.26));
    seam.quad_to((0.0, 0.35), (w - 0.02, 0.26));
    line(out, at * seam, darker(c, 0.16), 0.035);
}

const FINGERS: &str = "M0.66 -0.24 L0.53 -0.24 C0.36 -0.24 0.36 0.04 0.5 0.045 C0.31 0.05 0.3 0.34 0.46 0.345 C0.33 0.35 0.33 0.62 0.5 0.625 C0.41 0.63 0.41 0.86 0.56 0.865 L0.63 0.87 L0.63 1.1 L0.77 1.1 C0.79 1 0.79 0.9 0.79 0.8 L0.8 0.0 C0.8 -0.16 0.76 -0.24 0.66 -0.24 Z";
const GAPS: [(f64, f64); 3] = [(0.5, 0.045), (0.46, 0.345), (0.5, 0.625)];
const THUMB_OVER: &str = "M-0.27 1.2 C-0.39 0.98 -0.42 0.8 -0.37 0.6 C-0.33 0.46 -0.33 0.32 -0.35 0.13 C-0.38 -0.04 -0.57 -0.05 -0.63 0.12 L-0.7 0.6 L-0.7 1.2 Z";
const THUMB_NAIL: &str = "M-0.565 0.13 C-0.565 0.01 -0.41 0.01 -0.41 0.13 L-0.415 0.21 C-0.43 0.255 -0.555 0.255 -0.565 0.21 Z";
const THUMB_JOINT: [&str; 2] = ["M-0.58 0.47 C-0.54 0.5 -0.48 0.5 -0.44 0.475", "M-0.57 0.53 C-0.54 0.55 -0.49 0.55 -0.46 0.535"];
const PALM: &str = "M-0.27 1.2 C-0.39 0.98 -0.42 0.8 -0.37 0.6 C-0.33 0.46 -0.33 0.32 -0.35 0.13 C-0.38 -0.04 -0.57 -0.05 -0.63 0.12 C-0.67 0.34 -0.82 0.56 -0.85 0.88 C-0.88 1.24 -0.72 1.5 -0.58 1.68 C-0.47 1.83 -0.43 2 -0.43 2.3 L0.43 2.3 C0.43 2 0.5 1.84 0.6 1.66 C0.72 1.44 0.79 1.2 0.79 0.84 C0.75 0.9 0.68 0.9 0.63 0.86 L0.63 1.1 C0.62 1.16 0.58 1.2 0.5 1.2 Z";

impl Hand {
    pub fn touches(&self, t: f64) -> bool {
        self.stops.iter().any(|s| t > s.at - 0.4 && t < s.at + s.time + 0.55)
    }

    fn away(&self) -> Vec2 {
        let a = self.turn.to_radians();
        Vec2::new(-a.sin() * self.side, a.cos())
    }

    fn state(&self, t: f64) -> (Point, f64, f64) {
        let away = self.away();
        let first = spot(&self.stops[0].from);
        let mut at = first + away * self.far;
        let mut lift = 0.0;
        let mut press = 0.0_f64;
        let mut free = f64::NEG_INFINITY;
        for (i, s) in self.stops.iter().enumerate() {
            let (a, b) = (spot(&s.from), s.to.as_ref().map(spot));
            let start = (s.at - 0.1 - COME).max(free);
            if t < start {
                break;
            }
            let near = soft((t - start) / (s.at - 0.1 - start).max(0.05));
            let was = at;
            at = was + (a - was) * near;
            let hop = if i == 0 { 0.0 } else { (std::f64::consts::PI * near).sin() * 0.12 };
            let down = soft((t - (s.at - 0.1)) / 0.1);
            let end = s.at + s.time;
            let up = soft((t - end - 0.08) / 0.18);
            press = down * (1.0 - up);
            lift = (0.16 + hop) * (1.0 - press);
            if let Some(b) = b {
                let q = ((t - s.at) / s.time).clamp(0.0, 1.0);
                at += (b - a) * (1.0 - (1.0 - q).powi(3)) * near;
            }
            free = end + 0.26;
        }
        if t > self.leaves {
            let q = ((t - self.leaves) / GO).min(1.0);
            at += away * (self.far * q * q);
        }
        (at, lift, press)
    }

    pub fn path(&self, t: f64, part: usize) -> BezPath {
        thread_local!(static LAST: RefCell<Vec<(u64, u64, Vec<BezPath>)>> = const { RefCell::new(vec![]) });
        LAST.with_borrow_mut(|l| {
            if let Some(x) = l.iter().find(|x| x.0 == self.id && x.1 == t.to_bits()) {
                return x.2[part].clone();
            }
            l.retain(|x| x.0 != self.id);
            if l.len() > 7 {
                l.remove(0);
            }
            let all: Vec<BezPath> = self.tapping(t).into_iter().map(|x| x.path).collect();
            let one = all[part].clone();
            l.push((self.id, t.to_bits(), all));
            one
        })
    }

    pub fn aimed(&self, find: &mut dyn FnMut(&str, f64) -> Result<Point, String>, edge: &dyn Fn(Point, Vec2) -> f64) -> Result<Hand, String> {
        let mut out = self.clone();
        static NEXT: AtomicU64 = AtomicU64::new(1 << 40);
        out.id = NEXT.fetch_add(1, Ordering::Relaxed);
        for s in &mut out.stops {
            if let Aim::Named(n) = &s.from {
                s.from = Aim::Spot(find(n, s.at)?);
            }
            if let Some(Aim::Named(n)) = &s.to {
                s.to = Some(Aim::Spot(find(n, s.at)?));
            }
        }
        let ends = [Some(&out.stops[0].from), out.stops.last().map(|s| s.to.as_ref().unwrap_or(&s.from))];
        out.far = ends.into_iter().flatten().map(|a| edge(spot(a), out.away())).fold(0.0, f64::max) + out.unit * 0.8;
        Ok(out)
    }

    pub fn tapping(&self, t: f64) -> Vec<Part> {
        let (at, lift, press) = self.state(t);
        let mut out = vec![];
        let touch = |s: &Stop| s.at + if s.to.is_some() { s.time } else { 0.0 };
        let last = self.stops.iter().rev().find(|s| t >= touch(s) && t < touch(s) + 0.5);
        let q = last.map_or(1.0, |s| (t - touch(s)) / 0.5);
        let centre = last.map_or(at, |s| spot(s.to.as_ref().unwrap_or(&s.from)));
        let (r, w) = if last.is_some() { (0.16 + 0.5 * (1.0 - (1.0 - q) * (1.0 - q)), 0.075 * (1.0 - q)) } else { (0.001, 0.0005) };
        let mut ring = Circle::new(centre, r * self.unit).to_path(0.05);
        ring.extend(Circle::new(centre, (r - w.max(0.0003)) * self.unit).to_path(0.05).reverse_subpaths());
        fill(&mut out, ring, self.sleeve);
        let from = out.len();
        self.pointing(&mut out);
        let size = self.unit * (1.0 - 0.05 * press);
        let tip = at + self.away() * (lift * self.unit);
        let place = Affine::translate(tip.to_vec2()) * Affine::scale_non_uniform(self.side * size, size) * Affine::rotate(self.turn.to_radians()) * Affine::translate(-TIP.to_vec2());
        out[from..].iter_mut().for_each(|x| {
            x.path.apply_affine(place);
            x.width *= size;
        });
        out
    }

    fn pointing(&self, out: &mut Vec<Part>) {
        let at = Affine::translate(TIP.to_vec2()) * Affine::scale(0.92) * Affine::translate((0.25, 1.145));
        fill(out, at * BezPath::from_svg(POINTS).unwrap_or_default(), self.skin);
        fill(out, at * BezPath::from_svg(NAIL).unwrap_or_default(), darker(self.skin, -0.12));
        for d in CREASES {
            line(out, at * BezPath::from_svg(d).unwrap_or_default(), shaded(self.skin, 0.24), 0.028);
        }
        cuff(out, Affine::translate((-0.13, 1.05)), self.sleeve, 0.84);
    }

    pub fn thumb(&self) -> Vec<Part> {
        let mut out = vec![];
        let s = Skin(self.skin, shaded(self.skin, 0.2));
        s.traced(&mut out, Affine::translate((0.0, -0.85)) * Affine::scale(0.068) * Affine::translate((-15.6, -1.99)), &THUMB);
        cuff(&mut out, Affine::rotate(std::f64::consts::FRAC_PI_2) * Affine::translate((0.62, 1.15)), self.sleeve, 0.78);
        self.put(out)
    }

    pub fn behind(&self) -> Vec<Part> {
        let mut out = vec![];
        fill(&mut out, RoundedRect::new(0.3, 0.8, 0.72, 1.32, 0.05).to_path(0.002), self.skin);
        fill(&mut out, RoundedRect::new(-0.62, -1.35, 0.62, 1.2, 0.17).to_path(0.002), Color::new([0.106, 0.165, 0.255, 1.0]));
        fill(&mut out, Self::glass(), Color::new([0.965, 0.97, 0.98, 1.0]));
        self.put(out)
    }

    pub fn glass() -> BezPath {
        RoundedRect::new(-0.56, -1.29, 0.56, 1.14, 0.12).to_path(0.002)
    }

    pub fn screen(&self) -> Affine {
        self.stand() * Affine::translate((-0.56, -1.29)) * Affine::scale(1.12 / SCREEN.0)
    }

    pub fn before(&self) -> Vec<Part> {
        let mut out = vec![];
        let s = Skin(self.skin, shaded(self.skin, 0.2));
        fill(&mut out, RoundedRect::new(-0.17, -1.22, 0.17, -1.145, 0.037).to_path(0.002), Color::new([0.106, 0.165, 0.255, 1.0]));
        let rows = [(-0.1, 0.46, 0.29), (0.19, 0.38, 0.3), (0.48, 0.42, 0.29), (0.75, 0.5, 0.25)];
        let fingers = BezPath::from_svg(FINGERS).unwrap_or_default();
        let shadow = BezPath::from_svg(&FINGERS.replace("L0.63 0.87 L0.63 1.1 L0.77 1.1", "L0.66 0.87 L0.77 0.87")).unwrap_or_default();
        fill(&mut out, Affine::translate((-0.03, 0.045)) * shadow, s.1);
        fill(&mut out, fingers, s.0);
        for (x, y) in GAPS {
            let mut gap = BezPath::new();
            gap.move_to((x, y));
            gap.quad_to(((x + 0.7) / 2.0, y + 0.012), (0.7, y));
            line(&mut out, gap, s.1, 0.03);
        }
        let thumb = BezPath::from_svg(THUMB_OVER).unwrap_or_default();
        fill(&mut out, Affine::translate((0.05, 0.03)) * thumb, s.1);
        fill(&mut out, BezPath::from_svg(PALM).unwrap_or_default(), s.0);
        fill(&mut out, BezPath::from_svg(THUMB_NAIL).unwrap_or_default(), darker(self.skin, -0.12));
        for d in THUMB_JOINT {
            line(&mut out, BezPath::from_svg(d).unwrap_or_default(), s.1, 0.022);
        }
        let mut fold = BezPath::new();
        fold.move_to((-0.27, 1.2));
        fold.curve_to((-0.2, 1.33), (-0.19, 1.47), (-0.25, 1.6));
        line(&mut out, fold, s.1, 0.036);
        cuff(&mut out, Affine::translate((0.0, 1.88)), self.sleeve, 0.9);
        self.put(out)
    }

    fn stand(&self) -> Affine {
        let up = if self.kind == Kind::Thumb { -0.11 } else { 0.075 };
        Affine::translate(self.foot.to_vec2() + Vec2::new(0.0, up * self.unit)) * Affine::scale_non_uniform(self.side * self.unit, self.unit) * Affine::rotate(self.turn.to_radians())
    }

    fn put(&self, mut all: Vec<Part>) -> Vec<Part> {
        let at = self.stand();
        all.iter_mut().for_each(|x| {
            x.path.apply_affine(at);
            x.width *= self.unit;
        });
        all
    }

    pub fn moves(&self) -> String {
        let (a, z) = (self.stops[0].at, self.leaves);
        let gone = if z.is_finite() { format!(" + line(t, {z}, {})^2", z + GO) } else { String::new() };
        let c = self.foot;
        match self.kind {
            Kind::Thumb => format!("translate({{{:.2}*(1 - ramp(t, {:.3}, {a:.3}){gone})}} 0) rotate({{{:.1}*(24*(1 - ramp(t, {:.3}, {a:.3})) - 9*exp(-7*max(t - {a:.3}, 0))*sin(13*max(t - {a:.3}, 0)))}} {:.2} {:.2})", -self.side * self.far, a - COME, self.side, a - 0.3, c.x - self.side * self.unit * 0.8, c.y),
            _ => format!("translate(0 {{{:.2}*(1 - ramp(t, {:.3}, {a:.3}){gone}) + {:.2}*sin(t*1.7)}})", self.far, a - COME - 0.15, self.unit * 0.012),
        }
    }
}

pub fn told() -> String {
    format!(
        "A large drawn hand for the front of the picture, inside an <svg>. It comes in from the edge of the picture by itself.\n\
        Tap: <hand does=\"tap #buy at 1.2s, tap 540 900 at 2.4s, leave at 3.4s\" size=\"500\" skin=\"3\" sleeve=\"#e4572e\"/>. The fingertip touches the middle of #buy, or the point x y, exactly at that second, and a ring spreads. Let what happens begin at the same second. swipe 800 900 200 900 at 2s for 0.4s draws the finger along; two #ids work too.\n\
        Praise: <hand does=\"thumb at 1s\" x=\"540\" y=\"900\" size=\"500\"/>. x and y are the middle of the fist.\n\
        Phone: <hand does=\"hold at 0.8s\" x=\"540\" y=\"900\" size=\"1200\"> your shapes </hand>. x and y are the middle of the phone, size its height. The shapes inside are the screen, {} wide and {} high from its top left corner, and move with the hand.\n\
        size of a tapping hand or a thumb: from the wrist to the fingertip. skin: 1, light, to 6, dark, or a colour. sleeve: a colour, the ring has it too. from=\"left\", \"right\" or \"below\" says where the arm comes from.\n\
        One hand does one kind: two <hand> for a phone and a finger that taps on it.\n\
        In a <world>: a 3D hand with bones. <hand pos=\"0 0 0\" does=\"open, point at 1s, fist at 2.4s\" skin=\"4\" sleeve=\"#1b2a41\"/>. Poses: {}. The first is there from the start, each other one is reached exactly at its second (`at 1s for 0.8s` moves slower). pos is the wrist, the fingers point up and the palm looks at the camera; turn=\"0 180 0\" shows the back, turn=\"0 0 -90\" lets the arm come from the left. size: from the wrist to the tip of the middle finger, in units, 1 without it. side=\"left\" is the other hand. Something inside a hand with does=\"hold\" lies in its grip: <hand does=\"hold\" thick=\"0.3\" turn=\"0 0 90\"><mesh shape=\"cylinder\" size=\"0.3 0.9\"/></hand>. thick is how thick it is there, 0.06 to 0.42 for size 1; 0 0 0 is the middle of the grip, up is the side of the thumb. path, scale, from and to work as on a <group>.",
        SCREEN.0, SCREEN.1, crate::palm::POSES.join(", ")
    )
}

fn aim(words: &[&str], deed: &str) -> Result<Vec<Aim>, String> {
    let mut out = vec![];
    let mut k = 0;
    while k < words.len() {
        if words[k].starts_with('#') || words[k].starts_with('.') {
            out.push(Aim::Named(words[k].to_string()));
            k += 1;
            continue;
        }
        let two = words.get(k).zip(words.get(k + 1)).and_then(|(a, b)| Some(p(number(a, "x").ok()?, number(b, "y").ok()?)));
        out.push(Aim::Spot(two.ok_or(format!("\"{deed}\" can't be read at \"{}\". A place is the #id of something in this scene, or its x and y in this <svg>: tap #buy at 1s, tap 540 900 at 1s", words[k]))?));
        k += 2;
    }
    Ok(out)
}

pub fn read(get: &dyn Fn(&str) -> Option<String>, when: &mut dyn FnMut(&str) -> Result<f64, String>, view: vello_cpu::kurbo::Rect) -> Result<Hand, String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let does = get("does").ok_or("<hand> needs does=\"tap #buy at 1s\", does=\"thumb at 1s\" or does=\"hold at 0.8s\"")?;
    let size = number(&get("size").unwrap_or("500".into()), "size")?;
    if size <= 0.0 {
        return Err(format!("size=\"{size}\": the length of a hand is more than 0"));
    }
    let (mut kind, mut stops, mut leaves, mut free): (Option<Kind>, Vec<Stop>, f64, f64) = (None, vec![], f64::INFINITY, 0.8);
    for s in said(&does)? {
        let deed = s.deed;
        if !DEEDS.contains(&s.name) {
            let near = crate::known::closest(s.name, &DEEDS).map_or(String::new(), |k| format!(" Did you mean {k}?"));
            return Err(format!("does=\"{deed}\": a hand can't {}.{near} There are: {}", s.name, DEEDS.join(", ")));
        }
        if leaves.is_finite() {
            return Err(format!("\"{deed}\" comes after leave, and the hand is gone by then. Put leave last, or write a second <hand>"));
        }
        let at = s.late.map(&mut *when).transpose()?.unwrap_or(free);
        if s.name == "leave" {
            if stops.is_empty() {
                return Err(format!("\"{deed}\": the hand has done nothing yet"));
            }
            if at < free - 0.8 + 0.25 - 1e-6 {
                return Err(format!("\"{deed}\" is at {at:.2}s, before the hand is done at {:.2}s", free - 0.55));
            }
            leaves = at;
            continue;
        }
        let own = match s.name {
            "thumb" => Kind::Thumb,
            "hold" => Kind::Hold,
            _ => Kind::Tap,
        };
        if kind.is_some_and(|k| k != own || own != Kind::Tap) {
            return Err(format!("\"{deed}\": one hand does one kind of thing. Write a second <hand> for it"));
        }
        kind = Some(own);
        let places = aim(&s.rest, deed)?;
        let need = match s.name {
            "tap" => 1,
            "swipe" => 2,
            _ => 0,
        };
        if places.len() != need {
            return Err(match need {
                1 => format!("\"{deed}\" needs one place: tap #buy at 1s, or tap 540 900 at 1s"),
                2 => format!("\"{deed}\" needs two places: swipe 800 900 200 900 at 2s"),
                _ => format!("\"{deed}\": where it is stands in x and y, after {} comes only `at 1s`", s.name),
            });
        }
        let time = if need == 2 { s.long.unwrap_or(0.4) } else { s.long.unwrap_or(0.0) };
        if let Some(last) = stops.last().filter(|l: &&Stop| at < l.at + l.time + 0.3) {
            return Err(format!("\"{deed}\" is at {at:.2}s, but the finger is free again only at {:.2}s", last.at + last.time + 0.3));
        }
        let mut places = places.into_iter();
        stops.push(Stop { deed: deed.to_string(), at, time, from: places.next().unwrap_or(Aim::Spot(Point::ZERO)), to: places.next() });
        free = at + time + 0.8;
    }
    let kind = kind.ok_or("<hand> needs does=\"tap #buy at 1s\", does=\"thumb at 1s\" or does=\"hold at 0.8s\"")?;
    let foot = if kind == Kind::Tap {
        if let Some(k) = ["x", "y"].into_iter().find(|k| get(k).is_some()) {
            return Err(format!("{k}= does nothing on a hand that taps: the place stands in does=\"tap 540 900 at 1s\""));
        }
        Point::ZERO
    } else {
        let one = |k: &str| get(k).ok_or(format!("<hand does=\"{does}\"> needs x and y: the middle of the {}", if kind == Kind::Hold { "phone" } else { "fist" })).and_then(|v| number(&v, k));
        p(one("x")?, one("y")?)
    };
    let unit = size / match kind {
        Kind::Tap => 2.65,
        Kind::Thumb => 1.95,
        Kind::Hold => 2.55,
    };
    let from = get("from");
    let (turn, side) = match (kind, from.as_deref().map(str::trim)) {
        (Kind::Tap, None | Some("below")) => (-14.0, 1.0),
        (Kind::Tap, Some("right")) => (-58.0, 1.0),
        (Kind::Tap, Some("left")) => (-58.0, -1.0),
        (Kind::Thumb, None | Some("left")) => (0.0, 1.0),
        (Kind::Thumb, Some("right")) => (0.0, -1.0),
        (Kind::Hold, None | Some("below")) => (0.0, 1.0),
        (Kind::Thumb, Some("below")) => return Err("from=\"below\": a thumb up comes from the left or the right".into()),
        (Kind::Hold, Some(v)) => return Err(format!("from=\"{v}\": a hand with a phone comes from below")),
        (_, Some(v)) => return Err(format!("from=\"{v}\": write left, right or below")),
    };
    let far = match kind {
        Kind::Tap => view.width().hypot(view.height()) * 0.7 + size,
        Kind::Thumb => (if side > 0.0 { foot.x - view.x0 } else { view.x1 - foot.x }) + unit * 1.2,
        Kind::Hold => view.y1 - foot.y + unit * 1.5,
    };
    let skin = tone(&get("skin").unwrap_or("3".into()))?;
    let sleeve = crate::style::color(&get("sleeve").unwrap_or("#e4572e".into())).map_err(|m| format!("sleeve: {m}"))?;
    Ok(Hand { id: NEXT.fetch_add(1, Ordering::Relaxed), kind, stops, leaves, foot, unit, turn, side, far, skin, sleeve })
}
