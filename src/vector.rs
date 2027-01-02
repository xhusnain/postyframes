use crate::{
    film::Move,
    formula::{Expr, Live, Now},
    style::{Color, Style},
};
use std::collections::HashMap;
use vello_cpu::{
    kurbo::{Affine, BezPath, Circle, Ellipse, ParamCurve, PathEl, Point, Rect, RoundedRect, Shape, Vec2, flatten},
    peniko::{ColorStop, Gradient},
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Pen {
    pub fill: Option<Ink>,
    pub stroke: Option<Ink>,
    pub width: Option<f64>,
    pub round: Option<bool>,
}

pub struct Group {
    pub style: Style,
    pub moves: Vec<Move>,
    pub place: Affine,
    pub area: Rect,
    pub live: Option<Live>,
    pub name: String,
    pub clip: Option<BezPath>,
    pub cuts: Vec<(String, Live, Affine)>,
    pub on: Option<(f64, f64)>,
    pub twin: Option<usize>,
    pub looks: Vec<(f64, Style)>,
    pub mist: Option<crate::mist::Mist>,
    pub cast: [Option<String>; 2],
    pub join: Option<String>,
    pub flip: Option<String>,
    pub fold: Option<Fold>,
    pub side: Option<bool>,
    pub held: Option<std::sync::Arc<crate::people::Person>>,
}

pub struct Bend {
    pub inner: Affine,
    pub lens: [f64; 9],
}

#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn on(self, r: Rect) -> Point {
        let c = r.center();
        match self {
            Edge::Left => Point::new(r.x0, c.y),
            Edge::Right => Point::new(r.x1, c.y),
            Edge::Top => Point::new(c.x, r.y0),
            Edge::Bottom => Point::new(c.x, r.y1),
        }
    }
}

pub struct Fold {
    pub edge: Edge,
    pub turn: (f64, f64),
    pub at: f64,
    pub time: f64,
}

impl Fold {
    pub fn read(v: &str, at: f64, time: f64) -> Result<Fold, String> {
        let bad = || format!("fold=\"{v}\" names no edge. Write the edge it is held by, left, right, top or bottom, and if you like how far in degrees: fold=\"left\" closes it over that edge, fold=\"top 120\" stops half way, fold=\"left 180 0\" opens it again");
        let mut w = v.split_whitespace();
        let edge = match w.next() {
            Some("left") => Edge::Left,
            Some("right") => Edge::Right,
            Some("top") => Edge::Top,
            Some("bottom") => Edge::Bottom,
            _ => return Err(bad()),
        };
        let n: Vec<f64> = w.map(|x| x.trim_end_matches("deg").parse::<f64>().ok().filter(|x| (0.0..=180.0).contains(x))).collect::<Option<_>>().ok_or_else(bad)?;
        let turn = match n[..] {
            [] => (0.0, 180.0),
            [to] => (0.0, to),
            [from, to] => (from, to),
            _ => return Err(bad()),
        };
        Ok(Fold { edge, turn, at, time })
    }

    fn tilt(&self, t: f64) -> Option<(f64, f64)> {
        let u = ((t - self.at) / self.time).clamp(0.0, 1.0);
        let u = if u < 0.5 { 4.0 * u.powi(3) } else { 1.0 - (2.0 - 2.0 * u).powi(3) / 2.0 };
        let a = self.turn.0 + (self.turn.1 - self.turn.0) * u;
        (a > 0.05).then_some(match self.edge {
            Edge::Left => (0.0, -a),
            Edge::Right => (0.0, a),
            Edge::Top => (a, 0.0),
            Edge::Bottom => (-a, 0.0),
        })
    }
}

pub fn flip(v: &str) -> Result<(f64, f64), String> {
    let n: Vec<f64> = v.split([' ', ',']).filter(|x| !x.is_empty()).map(|x| x.trim_end_matches("deg").parse::<f64>().ok().filter(|x| x.is_finite())).collect::<Option<_>>().unwrap_or_default();
    match n[..] {
        [y] => Ok((0.0, y)),
        [y, x] => Ok((x, y)),
        _ => Err(format!("flip=\"{v}\" is not a turn in degrees. Write flip=\"{{180*ramp(t, 1, 1.6)}}\" to turn it over from left to right, flip=\"0 40\" to lean it back")),
    }
}

impl Bend {
    pub fn new(inner: Affine, tilt: (f64, f64), area: Rect) -> Bend {
        Bend { inner, lens: crate::draw::plane(tilt, area.center(), area.width().max(area.height()).max(1.0) * 2.4) }
    }

    pub fn front(tilt: (f64, f64)) -> bool {
        tilt.0.to_radians().cos() * tilt.1.to_radians().cos() >= 0.0
    }

    pub fn behind(tilt: (f64, f64), area: Rect) -> Affine {
        let c = area.center().to_vec2();
        let over = if tilt.1.to_radians().cos() < 0.0 { Affine::scale_non_uniform(-1.0, 1.0) } else { Affine::scale_non_uniform(1.0, -1.0) };
        Affine::translate(c) * over * Affine::translate(-c)
    }

    pub fn point(&self, p: Point) -> Point {
        let p = self.inner * p;
        crate::draw::project(&self.lens, p.x, p.y).map_or(p, |q| Point::new(q.0, q.1))
    }

    pub fn path(&self, path: &BezPath) -> BezPath {
        let mut out = BezPath::new();
        let (mut last, mut first) = (Point::ZERO, Point::ZERO);
        for e in path.elements() {
            let cubic = match *e {
                PathEl::MoveTo(p) => {
                    out.move_to(self.point(p));
                    (last, first) = (p, p);
                    continue;
                }
                PathEl::LineTo(p) => {
                    out.line_to(self.point(p));
                    last = p;
                    continue;
                }
                PathEl::ClosePath => {
                    out.close_path();
                    last = first;
                    continue;
                }
                PathEl::QuadTo(a, p) => vello_cpu::kurbo::QuadBez::new(last, a, p).raise(),
                PathEl::CurveTo(a, b, p) => vello_cpu::kurbo::CubicBez::new(last, a, b, p),
            };
            for k in 0..4 {
                let c = cubic.subsegment(k as f64 / 4.0..(k + 1) as f64 / 4.0);
                out.curve_to(self.point(c.p1), self.point(c.p2), self.point(c.p3));
            }
            last = cubic.p3;
        }
        out
    }

    pub fn near(&self, p: Point) -> Affine {
        let (o, x, y) = (self.point(p), self.point(p + Vec2::new(0.5, 0.0)), self.point(p + Vec2::new(0.0, 0.5)));
        let (dx, dy) = ((x - o) * 2.0, (y - o) * 2.0);
        Affine::new([dx.x, dx.y, dy.x, dy.y, o.x - dx.x * p.x - dy.x * p.y, o.y - dx.y * p.x - dy.y * p.y])
    }
}

impl Group {
    pub fn casts(&self, now: &Now) -> [Option<crate::cast::Cast>; 2] {
        let live = self.live.as_ref().map(|l| l.at(now));
        [0, 1].map(|k| {
            let v = live.as_ref().and_then(|a| a.get(["shadow", "glow"][k])).or(self.cast[k].as_ref())?;
            crate::cast::read(v, k == 1, self.area).ok().flatten()
        })
    }

    pub fn stands(&self, now: &Now) -> Affine {
        if let Some(p) = &self.held {
            return Affine::translate(p.palm(now.t).to_vec2());
        }
        self.live.as_ref().and_then(|l| l.at(now).get("transform").and_then(|v| transform(v).ok())).unwrap_or(self.place)
    }

    pub fn here(&self, t: f64) -> bool {
        self.on.is_none_or(|(a, b)| t >= a - 1e-6 && t < b - 1e-6)
    }

    pub fn turned(&self, now: &Now) -> Option<(f64, f64)> {
        let (x, y) = match &self.fold {
            Some(f) => f.tilt(now.t)?,
            None => {
                let v = self.flip.as_ref()?;
                let live = self.live.as_ref().and_then(|l| l.at(now).remove("flip"));
                flip(live.as_ref().unwrap_or(v)).ok()?
            }
        };
        let clear = |a: f64| {
            let off = (a - 90.0).rem_euclid(180.0);
            if off < 1.5 { a - off + 1.5 } else if off > 178.5 { a - off + 178.5 } else { a }
        };
        Some((clear(x), clear(y)))
    }

    pub fn bend(&self, inner: Affine, tilt: (f64, f64)) -> Bend {
        self.fold.as_ref().map_or_else(|| Bend::new(inner, tilt, self.area), |f| Bend { inner, lens: crate::draw::plane(tilt, f.edge.on(self.area), self.area.width().max(self.area.height()).max(1.0) * 3.6) })
    }

    pub fn dimmed(&self, tilt: (f64, f64)) -> f64 {
        if self.fold.is_some() { 0.3 * (tilt.0.to_radians().sin().abs() + tilt.1.to_radians().sin().abs()).min(1.0) } else { 0.0 }
    }

    pub fn shadow(&self, inner: Affine, tilt: (f64, f64)) -> Option<(Bend, f64, f64)> {
        let up = self.dimmed(tilt) / 0.3;
        let size = self.area.width().max(self.area.height());
        let edge = self.fold.as_ref()?.edge.on(self.area);
        let mut lens = crate::draw::plane(tilt, edge, size.max(1.0) * 1e6);
        (lens[2], lens[5]) = (lens[2] + size * 0.03 * up, lens[5] + size * 0.06 * up);
        (up > 0.02).then_some((Bend { inner, lens }, size * 0.05 * up, 0.34 * up))
    }

    pub fn look(&self, t: f64) -> &Style {
        crate::formula::step(&self.looks, t).unwrap_or(&self.style)
    }
}

pub enum Alive {
    Shape(String, Live),
    Curve { x: Expr, y: Expr, from: f64, to: f64, steps: usize, close: bool, thick: Option<Expr> },
    Morph { shapes: Vec<BezPath>, start: f64, each: f64, hold: f64 },
    Text { still: BezPath, words: Option<Words>, at: Option<Live> },
    Person(std::sync::Arc<crate::people::Person>, usize),
    Hand(std::sync::Arc<crate::hands::Hand>, usize),
    Net { spun: std::sync::Arc<crate::rules::Spun>, back: Affine },
}

pub struct Words {
    pub parts: Vec<Word>,
    pub signs: HashMap<char, (BezPath, f64)>,
    pub anchor: f64,
    pub place: Affine,
}

pub enum Word {
    Still(BezPath, f64),
    Sum(Expr, Option<usize>),
}

impl Words {
    pub fn said(&self, template: &str, n: &Now) -> String {
        let mut sums = self.parts.iter().filter_map(|w| match w {
            Word::Sum(e, dec) => Some(crate::formula::spoken(e.at(n), *dec)),
            Word::Still(..) => None,
        });
        let (mut out, mut rest) = (String::new(), template);
        while let Some(a) = rest.find('{') {
            let Some(b) = rest[a..].find('}') else { break };
            out += &rest[..a];
            out += &sums.next().unwrap_or_default();
            rest = &rest[a + b + 1..];
        }
        out + rest
    }

    fn path(&self, n: &Now) -> BezPath {
        let (mut out, mut x) = (BezPath::new(), 0.0);
        let mut put = |p: &BezPath, wide: f64| {
            out.extend(p.iter().map(|e| Affine::translate((x, 0.0)) * e));
            x += wide;
        };
        for w in &self.parts {
            match w {
                Word::Still(p, wide) => put(p, *wide),
                Word::Sum(e, dec) => crate::formula::spoken(e.at(n), *dec).chars().filter_map(|c| self.signs.get(&c)).for_each(|(p, wide)| put(p, *wide)),
            }
        }
        self.place * (Affine::translate((-x * self.anchor, 0.0)) * out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    None,
    Current,
    Own(Color),
    Shade(usize),
}

pub struct Piece {
    pub path: BezPath,
    pub fill: Ink,
    pub stroke: Ink,
    pub width: f64,
    pub round: bool,
    pub opacity: (f64, f64),
    pub groups: Vec<usize>,
    pub level: Option<Level>,
    pub live: Option<Box<Alive>>,
    pub pen: Option<Live>,
    pub word: Option<(String, f64)>,
    pub dash: Vec<f64>,
    pub even: bool,
    pub inks: Option<Box<[Vec<(f64, Ink)>; 2]>>,
    pub slide: Option<Live>,
    pub under: bool,
}

#[derive(Clone, Copy)]
pub struct Level {
    pub from: f64,
    pub to: f64,
    pub start: f64,
    pub time: f64,
    pub color: Color,
}

impl Level {
    pub fn surface(&self, area: Rect, t: f64) -> Option<BezPath> {
        let p = ((t - self.start) / self.time).clamp(0.0, 1.0);
        let p = p * p * (3.0 - 2.0 * p);
        let level = self.from + (self.to - self.from) * p;
        if level <= 0.001 {
            return None;
        }
        let (w, h) = (area.width(), area.height());
        let calm = if level >= 0.999 { 0.0 } else { (h * 0.018).min(w * 0.03) };
        let y = |x: f64| area.y1 - h * level + calm * ((x / w * 2.0 + t * 0.9) * std::f64::consts::TAU).sin();
        let mut b = BezPath::new();
        b.move_to((area.x0, area.y1));
        (0..=40).for_each(|i| b.line_to((area.x0 + w * i as f64 / 40.0, y(w * i as f64 / 40.0))));
        b.line_to((area.x1, area.y1));
        b.close_path();
        Some(b)
    }
}

pub struct Shade {
    pub gradient: Gradient,
    pub place: Affine,
    pub fits: bool,
}

pub struct Drawing {
    pub view: Rect,
    pub pieces: Vec<Piece>,
    pub groups: Vec<Group>,
    pub shades: Vec<Shade>,
    pub stagger: f64,
    pub lets: Vec<Expr>,
    pub ids: Vec<(String, usize)>,
    pub named: Vec<(String, std::ops::Range<usize>)>,
    pub parts: Vec<(String, usize, usize)>,
    pub letters: Vec<(usize, (u32, u32), Rect)>,
    pub photo: bool,
    pub lives: Vec<((f64, f64), std::ops::Range<usize>)>,
    pub deeds: Vec<(String, f64)>,
    pub flows: Vec<crate::flow::Flow>,
}

#[cfg(test)]
thread_local!(pub static WALKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

impl Drawing {
    pub fn walk(&self) -> impl Iterator<Item = &Piece> {
        self.pieces.iter().inspect(|_| {
            #[cfg(test)]
            WALKED.set(WALKED.get() + 1);
        })
    }

    pub fn sort(&mut self) {
        self.lives.clear();
        for p in &mut self.pieces {
            p.path = BezPath::from_vec(p.path.elements().to_vec());
            p.groups.shrink_to_fit();
        }
        self.pieces.shrink_to_fit();
        let mut last = None;
        for (i, p) in self.pieces.iter().enumerate() {
            let own = p.groups.iter().copied().find(|g| self.groups[*g].on.is_some());
            match self.lives.last_mut() {
                Some(l) if last == Some(own) => l.1.end = i + 1,
                _ => self.lives.push((own.and_then(|g| self.groups[g].on).unwrap_or((f64::NEG_INFINITY, f64::INFINITY)), i..i + 1)),
            }
            last = Some(own);
        }
    }

    pub fn now(&self, t: f64) -> impl Iterator<Item = usize> + '_ {
        self.lives.iter().filter(move |l| t >= l.0.0 - 1e-6 && t < l.0.1 - 1e-6).flat_map(|l| l.1.clone())
    }

    pub fn place(&self, into: Rect, s: &crate::style::Style) -> Affine {
        if !self.photo {
            return fit(self.view, into);
        }
        crate::style::seat(into, (self.view.width(), self.view.height()), s) * Affine::translate(-self.view.origin().to_vec2())
    }

    pub fn says(&self, piece: usize, t: f64) -> Option<String> {
        let said = &self.pieces.get(piece)?.word.as_ref()?.0;
        Some(match self.pieces[piece].live.as_deref() {
            Some(Alive::Text { words: Some(w), .. }) => w.said(said, &crate::formula::Now { t, u: 0.0, slots: &self.slots(t) }),
            _ => said.clone(),
        })
    }

    pub fn slots(&self, t: f64) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.lets.len());
        for e in &self.lets {
            let v = e.at(&Now { t, u: 0.0, slots: &out });
            out.push(v);
        }
        out
    }
}

fn strung(p: &[[f32; 3]]) -> BezPath {
    let at = |i: usize| Point::new(p[i][0] as f64, p[i][1] as f64);
    let mut out = BezPath::new();
    if p.is_empty() {
        return out;
    }
    out.move_to(at(0));
    let end = p.len() - 1;
    for i in 0..end {
        let (a, b, c, d) = (at(i.saturating_sub(1)), at(i), at(i + 1), at((i + 2).min(end)));
        out.curve_to(b + (c - a) / 6.0, c - (d - b) / 6.0, c);
    }
    out
}

impl Alive {
    pub fn path(&self, t: f64, slots: &[f64], said: &Now) -> Result<BezPath, String> {
        match self {
            Alive::Shape(tag, live) => shape(tag, &live.at(&Now { t, u: 0.0, slots })),
            Alive::Curve { x, y, from, to, steps, close, thick } => {
                let safe = |v: f64| if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 };
                let now = |i: usize| Now { t, u: from + (to - from) * i as f64 / *steps as f64, slots };
                let p: Vec<Point> = (0..=*steps).map(|i| Point::new(safe(x.at(&now(i))), safe(y.at(&now(i))))).collect();
                let Some(thick) = thick else { return Ok(line(&p, *close)) };
                let (mut left, mut right) = (vec![], vec![]);
                for i in 0..p.len() {
                    let d = p[(i + 1).min(p.len() - 1)] - p[i.saturating_sub(1)];
                    let len = d.hypot();
                    let n = if len > 1e-9 { vello_cpu::kurbo::Vec2::new(-d.y / len, d.x / len) } else { vello_cpu::kurbo::Vec2::ZERO };
                    let half = safe(thick.at(&now(i))).max(0.0) / 2.0;
                    left.push(p[i] + n * half);
                    right.push(p[i] - n * half);
                }
                left.extend(right.into_iter().rev());
                Ok(line(&left, true))
            }
            Alive::Person(who, part) => Ok(who.path(t, *part)),
            Alive::Hand(hand, part) => Ok(hand.path(t, *part)),
            Alive::Net { spun, back } => Ok(*back * strung(&spun.at(t))),
            Alive::Text { still, words, at } => {
                let n = Now { t, u: 0.0, slots };
                let path = words.as_ref().map_or_else(|| still.clone(), |w| w.path(said));
                let a = at.as_ref().map(|l| l.at(&n)).unwrap_or_default();
                let get = |k: &str| a.get(k).and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).unwrap_or(0.0);
                Ok(Affine::translate((get("x"), get("y"))) * path)
            }
            Alive::Morph { shapes, start, each, hold } => {
                let span = each + hold;
                let gone = (t - start).max(0.0);
                let i = ((gone / span) as usize).min(shapes.len() - 2);
                let p = if gone >= span * (shapes.len() - 1) as f64 { 1.0 } else { ((gone - i as f64 * span - hold) / each).clamp(0.0, 1.0) };
                Ok(blend(&shapes[i], &shapes[i + 1], p * p * (3.0 - 2.0 * p)))
            }
        }
    }
}

pub fn blend(a: &BezPath, b: &BezPath, p: f64) -> BezPath {
    if p <= 0.0 {
        return a.clone();
    }
    if p >= 1.0 {
        return b.clone();
    }
    let (x, y) = (a.elements(), b.elements());
    if x.len() == y.len() && x.iter().zip(y).all(|(x, y)| std::mem::discriminant(x) == std::mem::discriminant(y)) {
        return x.iter().zip(y).map(|(x, y)| match (*x, *y) {
            (PathEl::MoveTo(a), PathEl::MoveTo(b)) => PathEl::MoveTo(a.lerp(b, p)),
            (PathEl::LineTo(a), PathEl::LineTo(b)) => PathEl::LineTo(a.lerp(b, p)),
            (PathEl::QuadTo(a, c), PathEl::QuadTo(b, d)) => PathEl::QuadTo(a.lerp(b, p), c.lerp(d, p)),
            (PathEl::CurveTo(a, c, e), PathEl::CurveTo(b, d, f)) => PathEl::CurveTo(a.lerp(b, p), c.lerp(d, p), e.lerp(f, p)),
            (x, _) => x,
        }).collect();
    }
    let (from, to) = (spread(a), spread(b));
    let mut out = BezPath::new();
    for ((m, shut), (n, _)) in from.iter().zip(&to) {
        let round = |d: &[Point]| (0..d.len()).map(|i| d[i].x * d[(i + 1) % d.len()].y - d[(i + 1) % d.len()].x * d[i].y).sum::<f64>();
        let back: Vec<Point>;
        let n = if *shut && round(m) * round(n) < 0.0 {
            back = n.iter().rev().copied().collect();
            &back
        } else {
            n
        };
        let turn = if *shut { (0..DOTS).min_by(|i, j| {
            let far = |k: usize| (0..DOTS).step_by(8).map(|q| m[q].distance_squared(n[(q + k) % DOTS])).sum::<f64>();
            far(*i).total_cmp(&far(*j))
        }).unwrap_or(0) } else { 0 };
        (0..DOTS).for_each(|q| {
            let at = m[q].lerp(n[(q + turn) % DOTS], p);
            if q == 0 { out.move_to(at) } else { out.line_to(at) }
        });
        if *shut {
            out.close_path();
        }
    }
    out
}

const DOTS: usize = 160;

fn spread(p: &BezPath) -> Vec<(Vec<Point>, bool)> {
    let mut all: Vec<(Vec<Point>, bool)> = vec![];
    flatten(p, 0.02, |e| match e {
        PathEl::MoveTo(p) => all.push((vec![p], false)),
        PathEl::LineTo(p) => {
            if let Some(l) = all.last_mut() {
                l.0.push(p);
            }
        }
        PathEl::ClosePath => {
            if let Some(l) = all.last_mut() {
                let first = l.0[0];
                l.0.push(first);
                l.1 = true;
            }
        }
        _ => {}
    });
    all.into_iter().filter(|l| l.0.len() > 1).map(|(l, shut)| {
        let long: f64 = l.windows(2).map(|w| w[0].distance(w[1])).sum();
        let step = long / if shut { DOTS } else { DOTS - 1 } as f64;
        let (mut i, mut gone) = (0, 0.0);
        let dots = (0..DOTS).map(|k| {
            let want = step * k as f64;
            while i + 2 < l.len() && gone + l[i].distance(l[i + 1]) < want {
                gone += l[i].distance(l[i + 1]);
                i += 1;
            }
            let d = l[i].distance(l[i + 1]);
            l[i].lerp(l[i + 1], if d > 0.0 { ((want - gone) / d).clamp(0.0, 1.0) } else { 0.0 })
        }).collect();
        let area: f64 = l.windows(2).map(|w| w[0].x * w[1].y - w[1].x * w[0].y).sum();
        let mut dots: Vec<Point> = dots;
        if shut && area < 0.0 {
            dots.reverse();
        }
        (dots, shut)
    }).collect()
}

pub fn morph(v: &str, start: f64, each: f64, hold: f64) -> Result<Alive, String> {
    let shapes = v.split('|').map(|d| BezPath::from_svg(d.trim()).map_err(|e| format!("the path \"{}\" can't be read: {e}", d.trim()))).collect::<Result<Vec<_>, _>>()?;
    let parts: Vec<usize> = shapes.iter().map(|s| spread(s).len()).collect();
    if shapes.len() < 2 || parts.iter().any(|n| *n != parts[0] || *n == 0) {
        return Err("every shape in a morph needs the same number of separate outlines".into());
    }
    Ok(Alive::Morph { shapes, start, each, hold })
}

pub type Attrs = HashMap<String, String>;

fn points(v: &str) -> Vec<Point> {
    let n: Vec<f64> = v.split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect();
    n.as_chunks::<2>().0.iter().map(|p| Point::new(p[0], p[1])).collect()
}

const HUGE: f64 = 1e9;
const DASHES: f64 = 200_000.0;

pub fn endless(line: &BezPath, gaps: &[f64]) -> bool {
    let (mut long, mut at, mut start) = (0.0, Point::ZERO, Point::ZERO);
    for e in line.elements() {
        use vello_cpu::kurbo::PathEl::*;
        let (steps, n) = match *e {
            MoveTo(p) => {
                (at, start) = (p, p);
                continue;
            }
            LineTo(p) => ([p; 3], 1),
            QuadTo(a, b) => ([a, b, b], 2),
            CurveTo(a, b, c) => ([a, b, c], 3),
            ClosePath => ([start; 3], 1),
        };
        for p in &steps[..n] {
            long += at.distance(*p);
            at = *p;
        }
    }
    let many = long / gaps.iter().sum::<f64>() * gaps.len() as f64;
    many.is_nan() || many > DASHES
}

pub fn dashed(line: BezPath, from: f64, gaps: &[f64]) -> BezPath {
    if gaps.iter().sum::<f64>() <= 1e-6 || endless(&line, gaps) { line } else { vello_cpu::kurbo::dash(line.iter(), from, gaps).collect() }
}

pub fn shape(tag: &str, a: &Attrs) -> Result<BezPath, String> {
    let n = |k: &str| a.get(k).filter(|v| !v.is_empty()).map_or(Ok(0.0), |v| match v.trim_end_matches("px").parse::<f64>() {
        Ok(x) if x.abs() <= HUGE => Ok(x),
        Ok(x) if !x.is_nan() => Err(format!("{k}=\"{v}\" is far too large for a drawing: the most is {HUGE}")),
        _ => Err(format!("{k}=\"{v}\" is not a number")),
    });
    Ok(match tag {
        "path" => BezPath::from_svg(a.get("d").map_or("", String::as_str)).map_err(|e| format!("the path can't be read: {e}"))?,
        "circle" => Circle::new((n("cx")?, n("cy")?), n("r")?).to_path(0.01),
        "ellipse" => Ellipse::new((n("cx")?, n("cy")?), (n("rx")?, n("ry")?), 0.0).to_path(0.01),
        "rect" => {
            let (x, y) = (n("x")?, n("y")?);
            RoundedRect::new(x, y, x + n("width")?, y + n("height")?, n("rx")?.max(n("ry")?)).to_path(0.01)
        }
        "line" => line(&[Point::new(n("x1")?, n("y1")?), Point::new(n("x2")?, n("y2")?)], false),
        "polyline" | "polygon" => line(&points(a.get("points").map_or("", String::as_str)), tag == "polygon"),
        _ => return Err(format!("<{tag}> inside <svg> is not supported. Use path, circle, ellipse, rect, line, polyline, polygon, curve, text, person, hand, g or use")),
    })
}

fn line(p: &[Point], close: bool) -> BezPath {
    let mut b = BezPath::new();
    for (i, q) in p.iter().enumerate() {
        if i == 0 { b.move_to(*q) } else { b.line_to(*q) }
    }
    if close && !p.is_empty() {
        b.close_path();
    }
    b
}

pub fn shade(round: bool, a: &Attrs, stops: &[Attrs]) -> Result<Shade, String> {
    let n = |m: &Attrs, k: &str, d: f64| m.get(k).map_or(Ok(d), |v| {
        let (x, part) = v.trim().strip_suffix('%').map_or((v.trim(), 1.0), |x| (x, 100.0));
        x.parse::<f64>().map(|x| x / part).map_err(|_| format!("{k}=\"{v}\" is not a number"))
    });
    let get = |k: &str| a.iter().find(|x| x.0.eq_ignore_ascii_case(k)).map(|x| x.1.as_str());
    let mut list = vec![];
    for s in stops {
        let mut s = s.clone();
        for d in s.get("style").cloned().unwrap_or_default().split(';') {
            if let Some((k, v)) = d.split_once(':') {
                s.insert(k.trim().into(), v.trim().into());
            }
        }
        let c = crate::style::color(s.get("stop-color").map_or("#000", String::as_str))?;
        list.push(ColorStop::from((n(&s, "offset", 0.0)?.clamp(0.0, 1.0) as f32, c.multiply_alpha(n(&s, "stop-opacity", 1.0)? as f32))));
    }
    if list.is_empty() {
        return Err("the gradient needs <stop> elements".into());
    }
    let gradient = if round {
        Gradient::new_radial((n(a, "cx", 0.5)?, n(a, "cy", 0.5)?), n(a, "r", 0.5)?.max(0.001) as f32)
    } else {
        Gradient::new_linear((n(a, "x1", 0.0)?, n(a, "y1", 0.0)?), (n(a, "x2", 1.0)?, n(a, "y2", 0.0)?))
    };
    let place = get("gradientTransform").map_or(Ok(Affine::IDENTITY), transform)?;
    let mut gradient = gradient.with_stops(list.as_slice());
    if round && ["fx", "fy", "fr"].iter().any(|k| a.contains_key(*k)) {
        let (cx, cy, r) = (n(a, "cx", 0.5)?, n(a, "cy", 0.5)?, n(a, "r", 0.5)?.max(0.001));
        let mut f = Point::new(n(a, "fx", cx)?, n(a, "fy", cy)?) - Point::new(cx, cy);
        if f.hypot() > r * 0.99 {
            f = f * (r * 0.99 / f.hypot());
        }
        gradient.kind = Gradient::new_two_point_radial((cx + f.x, cy + f.y), n(a, "fr", 0.0)?.max(0.0) as f32, (cx, cy), r as f32).kind;
    }
    Ok(Shade { gradient, place, fits: get("gradientUnits") != Some("userSpaceOnUse") })
}

impl Shade {
    pub fn over(&self, r: Rect) -> Affine {
        if !self.fits {
            return self.place;
        }
        Affine::translate(r.origin().to_vec2()) * Affine::scale_non_uniform(r.width().max(0.001), r.height().max(0.001)) * self.place
    }
}

pub fn transform(v: &str) -> Result<Affine, String> {
    let mut m = Affine::IDENTITY;
    for f in v.split_inclusive(')').map(|f| f.trim_matches(|c: char| c.is_whitespace() || c == ',')).filter(|f| !f.is_empty()) {
        let (name, inner) = f.strip_suffix(')').and_then(|x| x.split_once('(')).ok_or(format!("\"{f}\" is not a transform"))?;
        let n: Vec<f64> = inner.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()).map(|x| x.trim_end_matches("deg").trim_end_matches("px").parse().map_err(|_| format!("\"{x}\" is not a number"))).collect::<Result<_, _>>()?;
        m *= match (name.trim(), &n[..]) {
            ("translate", [x]) => Affine::translate((*x, 0.0)),
            ("translate", [x, y]) => Affine::translate((*x, *y)),
            ("scale", [k]) => Affine::scale(*k),
            ("scale", [x, y]) => Affine::scale_non_uniform(*x, *y),
            ("rotate", [a]) => Affine::rotate(a.to_radians()),
            ("rotate", [a, x, y]) => Affine::rotate_about(a.to_radians(), (*x, *y)),
            ("matrix", [a, b, c, d, e, f]) => Affine::new([*a, *b, *c, *d, *e, *f]),
            ("skewX", [a]) => Affine::new([1.0, 0.0, a.to_radians().tan(), 1.0, 0.0, 0.0]),
            ("skewY", [a]) => Affine::new([1.0, a.to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            _ => return Err(format!("\"{f}\" is not supported. Use translate, scale, rotate, skewX, skewY or matrix")),
        };
    }
    Ok(m)
}

pub fn fit(view: Rect, into: Rect) -> Affine {
    let k = (into.width() / view.width().max(0.01)).min(into.height() / view.height().max(0.01));
    Affine::translate(into.center().to_vec2()) * Affine::scale(k) * Affine::translate(-view.center().to_vec2())
}

pub fn trim(path: &BezPath, part: f64) -> BezPath {
    if part >= 1.0 {
        return path.clone();
    }
    let mut dots: Vec<Vec<Point>> = vec![];
    flatten(path, 0.02, |e| match e {
        PathEl::MoveTo(p) => dots.push(vec![p]),
        PathEl::LineTo(p) => {
            if let Some(l) = dots.last_mut() {
                l.push(p);
            }
        }
        PathEl::ClosePath => {
            if let Some(l) = dots.last_mut() {
                l.push(l[0]);
            }
        }
        _ => {}
    });
    let long: f64 = dots.iter().map(|l| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>()).sum();
    let mut left = long * part.max(0.0);
    let mut out = BezPath::new();
    for l in dots {
        if left <= 0.0 {
            break;
        }
        out.move_to(l[0]);
        for w in l.windows(2) {
            let d = w[0].distance(w[1]);
            if d >= left {
                out.line_to(w[0].lerp(w[1], if d > 0.0 { left / d } else { 0.0 }));
                left = 0.0;
                break;
            }
            out.line_to(w[1]);
            left -= d;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_line_is_half_as_long() {
        let p = line(&[Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 10.0)], false);
        assert_eq!(trim(&p, 0.75).bounding_box(), Rect::new(0.0, 0.0, 10.0, 5.0));
        assert!(trim(&p, 0.0).elements().is_empty());
    }
}
