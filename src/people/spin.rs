use std::f64::consts::FRAC_PI_2;

use vello_cpu::kurbo::{PathEl, flatten};

use super::*;

const ASIDE: f64 = 35.0;
const SAME: f64 = 20.0;
const EAR: f64 = 0.02;
const CORNER: f64 = 0.09;

type Way = (f64, f64, f64);

#[derive(Clone, Copy, Debug)]
pub(super) struct Spin {
    pub start: f64,
    pub end: f64,
    pub from: f64,
    pub by: f64,
    pub twirl: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Facing {
    way: f64,
    open: f64,
    fast: f64,
    step: f64,
    twirl: bool,
    pub round: bool,
}

impl Spin {
    fn gone(&self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        if !self.twirl {
            return self.by * soft(u);
        }
        let back = if u < 0.35 { 25.0 * (PI * u / 0.35).sin().powi(2) } else { 0.0 };
        self.by * u * u * u * (10.0 - 15.0 * u + 6.0 * u * u) - back
    }
}

fn near(a: f64) -> f64 {
    180.0 - (180.0 - a).rem_euclid(360.0)
}

fn inked(path: &BezPath, wide: f64) -> BezPath {
    stroke(path.elements().iter().copied(), &Stroke::new(wide).with_caps(Cap::Round), &Default::default(), 0.002)
}

fn speck(at: Point) -> BezPath {
    flat(&[at, at + Vec2::new(1e-4, 0.0), at + Vec2::new(0.0, 1e-4)])
}

pub(super) fn hide(parts: &mut [Part], at: Point) {
    for q in parts {
        q.path = if q.stroke.is_some() { BezPath::new() } else { speck(at) };
    }
}

fn wrapped(path: &BezPath, h: f64, half: &dyn Fn(f64) -> f64) -> BezPath {
    let put = |p: Point| {
        let r = half(p.y);
        let on = (p.x / r).clamp(-1.0, 1.0);
        Point::new(r * (on.asin() + h).clamp(-FRAC_PI_2, FRAC_PI_2).sin() + (p.x - r * on) * h.cos(), p.y)
    };
    let mut out = BezPath::new();
    flatten(path, 0.002, |e| match e {
        PathEl::MoveTo(a) => out.move_to(put(a)),
        PathEl::LineTo(a) => out.line_to(put(a)),
        PathEl::ClosePath => out.close_path(),
        _ => {}
    });
    out
}

fn skull(y: f64) -> f64 {
    (0.43 * (1.0 - ((y + 0.06) / 0.56).abs().powf(2.4)).max(0.0).sqrt()).max(0.25)
}

fn crown(y: f64) -> f64 {
    if y < -0.22 { 0.49 * (1.0 - ((y + 0.22) / 0.47).powi(2)).max(0.0).sqrt() } else { 0.49 - 0.16 * (y + 0.22) }
}

fn behind(h: f64, outer: &dyn Fn(f64) -> f64, inner: &dyn Fn(f64) -> f64, top: f64, low: &dyn Fn(f64) -> f64) -> BezPath {
    let (side, h) = (if h < 0.0 { 1.0 } else { -1.0 }, h.abs());
    let (from, to) = (low(0.0), low(h));
    let lap = 0.03 * h.sin().abs();
    let round_to = if h.cos() < 0.0 { -h.cos().abs().sqrt() } else { h.cos() };
    let row = |y0: f64, y1: f64, k: usize| mix(y0, y1, 1.0 - (k as f64 / 12.0 * FRAC_PI_2).cos());
    let mut all: Vec<Point> = (0..=12).map(|k| row(top, from - CORNER, k)).map(|y| Point::new(side * (inner(y) * round_to - lap), y)).collect();
    all.extend((1..8).map(|k| k as f64 / 8.0 * h).map(|a| Point::new(side * mix(inner(low(a)), outer(low(a)), a / h.max(1e-6)) * mix(round_to, 1.0, (1.0 - (a / h.max(1e-6) * PI).cos()) / 2.0), low(a))));
    all.extend((0..=12).rev().map(|k| row(top, to - CORNER, k)).map(|y| Point::new(side * outer(y), y)));
    round(&all)
}

impl Person {
    pub(super) fn facing(&self, t: f64) -> Facing {
        let Some(s) = self.spins.iter().rev().find(|s| t >= s.start) else { return Facing::default() };
        let long = s.end - s.start;
        let u = ((t - s.start) / long).clamp(0.0, 1.0);
        let gone = s.gone(u);
        let free = if self.front { 0.0 } else { SAME };
        let fast = (s.gone(u + 0.01) - s.gone(u - 0.01)) / (0.02 * long) / 600.0;
        let way = near(s.from + gone);
        Facing { way, open: soft((gone.min(s.by - gone) - free) / 60.0), fast: fast.clamp(0.0, 1.0), step: u, twirl: s.twirl, round: way.abs() > free.max(1e-3) }
    }

    fn bones(&self, p: &Pose, i: usize, (s, c): (f64, f64)) -> [Vec2; 2] {
        let (f, side) = (p.facing, if i == 0 { -1.0 } else { 1.0 });
        let rest: [(f64, f64); 2] = if self.front { [(0.1045, 0.0), (-0.139, 0.0)] } else { [(0.09, -0.04), (0.1, 0.39)] };
        let open: [Way; 2] = match (f.twirl, i) {
            (true, 0) => [(0.9, 0.1, 0.42), (0.9, 0.3, -0.3)],
            (true, _) => [(0.62, 0.15, -0.77), (-0.28, 0.1, -0.95)],
            _ => [(0.25, 0.05, 0.97), (0.16, 0.35, 0.92)],
        };
        let (now, still) = (p.arms[i], self.still()[i]);
        let angles = [(now.up, still.up), (now.up + now.bend, still.up + still.bend)];
        std::array::from_fn(|k| {
            let ((out, on), to) = (rest[k], open[k]);
            let from = (out, on, (1.0 - out * out - on * on).sqrt());
            let v = (mix(from.0, to.0, f.open), mix(from.1, to.1, f.open), mix(from.2, to.2, f.open));
            let long = (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt();
            let more = (down(angles[k].0) - down(angles[k].1)) * (1.0 - f.open);
            (Vec2::new(side * v.0 * c + v.1 * s, v.2) / long + more) * [UPPER, FORE][k]
        })
    }

    pub(super) fn around(&self, p: &Pose) -> Vec<Part> {
        let [skin, hair, top, legs, shoes, apron] = self.colors;
        let f = p.facing;
        let h = near(if self.front { f.way } else { ASIDE + f.way }).to_radians();
        let way = f.way.to_radians();
        let (s, c) = h.sin_cos();
        let same = if self.front { c } else { (s / ASIDE.to_radians().sin()).clamp(-1.0, 1.0) };
        let whirl = if f.twirl { f.open } else { 0.0 };
        let hip = p.hip - Vec2::new(0.0, 0.12 * whirl);
        let on = |u: f64, w: f64| hip + Vec2::new(w + 0.05 * same * (PI * (u / 2.15).clamp(0.0, 1.0)).sin(), -u);
        let near_us = [s > -0.02, s < -0.02];
        let dim = if self.front { 0.25 } else { 1.0 };
        let mut out = vec![];
        let keep = |out: &mut Vec<Part>, first: usize, shown: bool| if !shown { hide(&mut out[first..], hip) };
        let arm = |out: &mut Vec<Part>, i: usize, close: bool| {
            let first = out.len();
            let side = if self.front { [-0.4, 0.37] } else { [-0.47, 0.45] }[i];
            let at = on(1.8, side * c);
            let [a, b] = self.bones(p, i, (s, c));
            let (e, w) = (at + a, at + a + b);
            let (cloth, skin) = if close { (top, skin) } else { (darker(top, 0.07 + 0.025 * dim), shaded(skin, 0.08 * dim)) };
            self.sleeve(out, p, i, (at, e, w), b.x.atan2(b.y).to_degrees(), cloth, skin);
            keep(out, first, near_us[i] == close);
        };
        let leg = |out: &mut Vec<Part>, i: usize, close: bool| {
            let first = out.len();
            let side = if i == 0 { -1.0 } else { 1.0 };
            let (wide, ahead) = if self.front { (APART, 0.0) } else { (0.375, side * 0.18) };
            let free = i == 1;
            let hop = 0.2 * f.open * (1.0 - whirl) * (2.0 * PI * f.step + if free { PI } else { 0.0 }).sin().max(0.0);
            let tip = whirl * if free { -52.0 } else { -24.0 };
            let (x, z) = (mix(wide, if free { 0.14 } else { 0.1 }, whirl), mix(ahead, if free { -0.05 } else { 0.0 }, whirl));
            let end = Point::new(p.hip.x + side * x * c + z * s, ankle(0.0, tip).y - hop - if free { 0.72 * whirl } else { 0.0 });
            let joint = hip + Vec2::new(side * 0.2 * c, 0.0);
            let bulge = if free { (0.42 * whirl, 0.4 * whirl + 0.6 * hop) } else { (0.0, 0.6 * hop) };
            let knee = joint.lerp(end, 0.51) + Vec2::new(side * bulge.0 * c + bulge.1 * s, 0.0);
            let splay = (side * mix(46.0, 14.0, whirl)).to_radians();
            let toes = if self.front { (h + splay).sin() } else { mix(s, (h + splay).sin(), soft((way.abs().to_degrees() - SAME) / 60.0)) };
            let (shade, far) = if close { (0.0, 0) } else { (0.14 * dim, 1) };
            self.trousers(out, (joint, knee, end), (tip, 0.0), (toes, (1.0 - toes.abs() / 0.71).max(0.0)), far, [darker(legs, shade), shaded(skin, shade), darker(shoes, shade)]);
            keep(out, first, near_us[i] == close);
        };
        for (i, close) in [(0, false), (1, false), (0, true), (1, true)] {
            leg(&mut out, i, close);
            if !close {
                arm(&mut out, i, false);
            }
        }
        let centre = on(2.36, 0.0) + Vec2::new(if self.front { 0.012 * c + 0.17 * s } else { 0.209 * s }, 0.0);
        let head = centre - Vec2::new(0.0, 0.497 * self.large);
        fill(&mut out, limb(on(1.8, 0.02 * same), on(2.05, 0.04 * same), centre + Vec2::new(0.0, -0.12), &[0.42, 0.35, 0.34], 0.3, 1.0, true), darker(skin, 0.1));
        let z = mix(0.74, 1.0, (c.abs() / 0.81).min(1.0));
        let b = 1.0 + 0.012 * p.breath;
        let half = [(-0.2, 0.5, 0.0), (0.3, 0.455, -0.015), (0.85, 0.3775, -0.0075), (1.4, 0.47 * b, 0.0), (1.77, 0.55 * b, -0.01), (1.97, 0.495, -0.005), (2.11, 0.29, 0.02), (2.24, 0.18 / z, 0.02)];
        let row = |k: usize, side: f64| on(half[k].0, side * half[k].1 * z + half[k].2 * same);
        let mut trunk: Vec<Point> = (0..8).map(|k| row(k, -1.0)).collect();
        trunk.push(on(2.2, 0.03 * same));
        trunk.extend((0..8).rev().map(|k| row(k, 1.0)));
        trunk.push(on(-0.27, 0.0));
        fill(&mut out, round(&trunk), darker(top, 0.07));
        let body = |path: &BezPath| Affine::translate((hip.x + 0.03 * same, hip.y)) * wrapped(path, way, &|_| 0.5);
        let drawn = |list: &[(f64, f64)]| round(&list.iter().map(|(u, w)| Point::new(*w, -u)).collect::<Vec<_>>());
        fill(&mut out, body(&drawn(&[(-0.24, 0.12), (0.3, 0.3), (1.1, 0.31), (1.6, 0.42), (1.4, 0.48), (0.85, 0.4), (0.3, 0.46), (-0.2, 0.495)])), Color::BLACK);
        out.last_mut().unwrap().opacity = 0.05;
        let mut collar = BezPath::new();
        collar.move_to(on(2.2, -0.18 * z + 0.02 * same));
        collar.quad_to(on(mix(2.3, 2.0, (same + 1.0) / 2.0), 0.03 * same), on(2.2, 0.18 * z + 0.02 * same));
        fill(&mut out, inked(&collar, 0.07), darker(top, 0.2));
        if self.apron {
            let mut straps = BezPath::new();
            for (a, b, c) in [(-0.13, -0.18, -0.13), (0.28, 0.26, 0.17)] {
                straps.move_to((a, -1.46));
                straps.quad_to((b, -1.9), (c, -2.16));
            }
            fill(&mut out, body(&inked(&straps, 0.06)), darker(apron, 0.12));
            fill(&mut out, body(&drawn(&[(1.45, -0.2), (1.5, 0.08), (1.45, 0.33), (0.72, 0.42), (0.0, 0.49), (-0.95, 0.46), (-1.0, 0.02), (-0.95, -0.32), (0.0, -0.4), (0.72, -0.31)])), apron);
            let (side, turn) = (if way < 0.0 { 1.0 } else { -1.0 }, way.abs());
            let (edge, inner) = (side * 0.4 * z, side * 0.4 * z * turn.cos());
            fill(&mut out, flat(&[on(0.8, edge), on(0.8, inner), on(0.68, inner), on(0.68, edge)]), darker(apron, 0.12));
            let mut bow = BezPath::new();
            for side in [-1.0, 1.0] {
                bow.extend(Ellipse::new((side * 0.15, 0.0), (0.15, 0.085), side * -0.3).to_path(0.002));
                bow.extend(limb(Point::new(side * 0.03, 0.02), Point::new(side * 0.07, 0.2), Point::new(side * 0.12, 0.4), &[0.07, 0.08, 0.1], 0.2, 1.0, false));
            }
            let first = out.len();
            fill(&mut out, Affine::translate(on(0.74, -0.4 * z * way.sin()).to_vec2()) * Affine::scale_non_uniform((-way.cos()).max(1e-3), 1.0) * bow, darker(apron, 0.16));
            keep(&mut out, first, way.cos() < -0.05);
        }
        let first = out.len();
        self.skull(&mut out, p, h, f.fast);
        let at = Affine::translate(head.to_vec2()) * Affine::rotate((-p.head - 3.0 * whirl).to_radians()) * Affine::scale(1.08 * self.large) * Affine::scale_non_uniform(if self.front { 1.0 } else { 0.88 }, 1.0);
        out[first..].iter_mut().for_each(|q| q.path.apply_affine(at));
        arm(&mut out, 0, true);
        arm(&mut out, 1, true);
        out
    }

    fn skull(&self, out: &mut Vec<Part>, p: &Pose, h: f64, fast: f64) {
        let [skin, hair, ..] = self.colors;
        let look = LOOKS[self.look];
        let bald = look == "beard" && !self.front;
        let (s, c) = h.sin_cos();
        let covered = matches!(look, "long" | "hijab");
        let late = if covered { near((h - 0.3 * fast).to_degrees()).to_radians() } else { h };
        let veil = |y: f64| {
            let low = y + 0.12;
            let falls = if look == "long" { 0.57 - 0.03 * low } else { 0.57 * (1.0 - (low.max(0.0) / 0.9).powf(2.6)).max(0.0).sqrt() };
            if low < 0.0 { 0.57 * (1.0 - (low / 0.56).powi(2)).max(0.0).sqrt() } else { falls + 0.28 * fast * low }
        };
        let cloth = if look == "long" { darker(hair, 0.14) } else { hair };
        let hem = 0.74 - 0.14 * fast;
        let bare = soft(late.abs() / 0.45);
        let lead = if look == "long" { late.cos().max(0.0) } else { late.cos().max(0.74) };
        if covered {
            let side = if late < 0.0 { -1.0 } else { 1.0 };
            let rows: Vec<f64> = (0..=14).map(|k| mix(-0.67, hem - CORNER, 1.0 - (k as f64 / 14.0 * FRAC_PI_2).cos())).collect();
            let foot = [-1.0, lead].map(|k| Point::new(side * k * (veil(hem) - CORNER), hem));
            let edge = rows.iter().map(|y| Point::new(-side * veil(*y), *y)).chain(foot).chain(rows.iter().rev().map(|y| Point::new(side * veil(*y) * lead, *y)));
            fill(out, round(&edge.collect::<Vec<_>>()), cloth);
        }
        const CURLS: [(f64, f64, f64, f64); 19] = [(-90.0, 0.44, -0.26, 0.2), (90.0, 0.44, -0.26, 0.2), (-90.0, 0.5, 0.02, 0.15), (90.0, 0.5, 0.02, 0.15), (-90.0, 0.27, -0.5, 0.23), (90.0, 0.27, -0.5, 0.23), (0.0, 0.0, -0.6, 0.23), (-40.0, 0.467, -0.36, 0.14), (40.0, 0.467, -0.36, 0.14), (-13.0, 0.47, -0.43, 0.14), (13.0, 0.47, -0.43, 0.14), (-140.0, 0.4, -0.38, 0.2), (140.0, 0.4, -0.38, 0.2), (180.0, 0.4, -0.42, 0.2), (-130.0, 0.44, -0.1, 0.2), (130.0, 0.44, -0.1, 0.2), (180.0, 0.44, -0.12, 0.22), (-150.0, 0.38, 0.14, 0.17), (150.0, 0.38, 0.14, 0.17)];
        let curls = |close: bool| {
            let mut b = BezPath::new();
            for (k, (az, far, y, r)) in CURLS.iter().enumerate() {
                let a = h + az.to_radians();
                let much = if !close { 1.0 } else if (7..11).contains(&k) { soft((a.cos() + 0.1) / 0.3) } else { soft((a.cos() - 0.02) / 0.35) };
                b.extend(Circle::new((far * a.sin(), *y), (r * much).max(1e-4)).to_path(0.002));
            }
            b
        };
        if look == "curly" {
            fill(out, curls(false), hair);
        }
        let (far, high) = if self.front { (0.3, -0.76) } else { (0.52, -0.58) };
        let bun = Circle::new((-far * s, high), 0.225).to_path(0.002);
        if look == "bun" {
            fill(out, bun.clone(), darker(hair, 0.1));
        }
        if look != "hijab" {
            let mut ears = Circle::new((-0.43 * c, 0.03), 0.095).to_path(0.002);
            ears.extend(Circle::new((0.43 * c, 0.03), 0.095).to_path(0.002));
            fill(out, ears, darker(skin, 0.07));
        }
        fill(out, svg(FACE), skin);
        let bump = soft((s.abs() - 0.55) / 0.35) * soft((c + 0.12) / 0.2);
        fill(out, Ellipse::new((0.41 * s, 0.05), (0.085 * bump.max(1e-3), 0.06 * bump.max(1e-3)), 0.0).to_path(0.002), skin);
        let seen = c > -0.35;
        let first = out.len();
        self.features(out, p, skin, hair);
        for q in &mut out[first..] {
            if let Some(c) = q.stroke.take() {
                q.path = inked(&q.path, q.width);
                (q.fill, q.width) = (Some(c), 0.0);
            }
            q.path = wrapped(&q.path, h, &skull);
        }
        if !seen {
            hide(&mut out[first..], Point::ZERO);
        }
        if !bald {
            let first = out.len();
            self.fringe(out, hair);
            if look == "curly" {
                out[first].path = curls(true);
            } else {
                out[first].path = wrapped(&out[first].path, h, &skull);
            }
            if !seen && look != "curly" {
                hide(&mut out[first..], Point::ZERO);
            }
        }
        if matches!(look, "short" | "bun" | "beard") && !bald {
            fill(out, behind(h, &crown, &crown, -0.69, &|a| EAR + 0.3 * a.sin().max(0.0).sqrt()), hair);
        }
        if covered {
            fill(out, behind(late, &veil, &|y| mix(veil(y), veil(y).min(0.46), bare), -0.67, &|_| hem), cloth);
        } else {
            for side in [-1.0, 1.0] {
                let close = soft((-side * s - 0.3) / 0.4).max(1e-3);
                let at = Point::new(side * 0.43 * c, 0.03);
                fill(out, Ellipse::new(at, (0.085 * close, 0.11 * close), 0.0).to_path(0.002), skin);
                let mut fold = BezPath::new();
                fold.move_to(at + Vec2::new(-0.03, -0.05) * close);
                fold.quad_to(at + Vec2::new(0.05, -0.02) * close, at + Vec2::new(0.0, 0.05) * close);
                fill(out, inked(&fold, 0.028 * close), darker(skin, 0.14));
            }
        }
        if look == "bun" {
            fill(out, if c < 0.0 { bun } else { speck(Point::ZERO) }, darker(hair, 0.1));
        }
        self.worn(out, p.t, 0.0, Some(h));
    }

    pub(super) fn hat(&self, out: &mut Vec<Part>, kind: &str, color: Color, h: f64) -> bool {
        let (s, c) = h.sin_cos();
        match kind {
            "headphones" => {
                for side in [-1.0, 1.0] {
                    let close = soft((-side * s + 0.35) / 0.2).max(1e-3);
                    let mut over = BezPath::new();
                    over.move_to((0.0, -0.715));
                    over.curve_to((side * 0.34 * c, -0.715), (side * 0.56 * c, -0.45), (side * 0.47 * c, 0.02));
                    fill(out, if close > 0.5 { inked(&over, 0.09) } else { speck(Point::ZERO) }, color);
                    let at = |far: f64| Point::new(side * far * c, 0.04);
                    fill(out, Ellipse::new(at(0.49), (mix(0.18, 0.11, c.abs()) * close, 0.19 * close), 0.0).to_path(0.002), color);
                    fill(out, Ellipse::new(at(if -side * s > 0.3 { 0.52 } else { 0.44 }), (mix(0.12, 0.05, c.abs()) * close, 0.13 * close), 0.0).to_path(0.002), darker(color, -0.22));
                }
            }
            "cap" => {
                fill(out, svg("M-.5 -.2C-.54 -.62 -.28 -.82 0 -.82C.28 -.82 .54 -.62 .5 -.2C.2 -.3 -.2 -.3 -.5 -.2Z"), color);
                let peak = soft((c + 0.35) / 0.3).max(1e-3);
                fill(out, Ellipse::new((0.4 * s, -0.27 + 0.02 * c), (mix(0.3, 0.46, c.abs()) * peak, 0.075 * peak), 0.0).to_path(0.002), darker(color, 0.2));
                fill(out, Circle::new((0.0, -0.82), 0.035).to_path(0.002), darker(color, 0.2));
            }
            _ => return false,
        }
        true
    }

    pub(super) fn glasses(parts: &mut [Part], h: f64) {
        if h.cos() < -0.35 {
            return hide(parts, Point::ZERO);
        }
        parts.iter_mut().for_each(|q| q.path = wrapped(&q.path, h, &skull));
    }
}
