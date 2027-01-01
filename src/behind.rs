use crate::{
    draw::{Op, Paint, Shape2, Shot},
    film::{Film, Kind, Problem},
    over::{bounds, holds, owners},
};
use std::collections::BTreeMap;
use vello_cpu::kurbo::{Point, Rect, Shape};

const STEP: f64 = 0.25;
const LEAST: f64 = 0.06;
const LONG: f64 = 0.7;

struct Found {
    from: f64,
    to: f64,
    most: f64,
    by: BTreeMap<String, usize>,
}

fn tint(p: &Paint, a: f32) -> Option<([f64; 3], f64)> {
    match p {
        Paint::Solid(c) => Some(([0, 1, 2].map(|i| c.components[i] as f64), (c.components[3] * a) as f64)),
        Paint::Shade(g, _) => {
            let n = g.stops.len().max(1) as f32;
            let mut sum = [0.0f32; 4];
            g.stops.iter().for_each(|s| (0..4).for_each(|i| sum[i] += s.color.components[i] / n));
            Some(([0, 1, 2].map(|i| sum[i] as f64), (sum[3] * a) as f64))
        }
        Paint::Tiles(_) => None,
    }
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]) * [0.55, 0.8, 0.4][i]).map(|d| d * d).sum::<f64>().sqrt()
}

fn under(ops: &[Op], end: usize, p: Point) -> Option<(usize, [f64; 3])> {
    let mut open: Vec<bool> = vec![];
    let mut out: Option<(usize, [f64; 3])> = None;
    for (i, op) in ops[..end.min(ops.len())].iter().enumerate() {
        match op {
            Op::Pop => {
                open.pop();
            }
            Op::Frost(..) => {}
            Op::Clip(path, m) => open.push(m.determinant().abs() > 1e-9 && path.contains(m.inverse() * p)),
            Op::Layer(o) => open.push(*o > 0.3),
            Op::Draw(shape, paint, _, a) if open.iter().all(|x| *x) && holds(op, p) => {
                if matches!(shape, Shape2::Image(..) | Shape2::Clip(..)) {
                    return None;
                }
                let (c, solid) = tint(paint, *a)?;
                let c = out.map_or(c, |(_, was)| std::array::from_fn(|k| was[k] + (c[k] - was[k]) * solid.min(1.0)));
                out = Some((if solid < 0.3 { out.map_or(i, |o| o.0) } else { i }, c));
            }
            Op::Draw(..) => {}
            _ => open.push(true),
        }
    }
    out
}

fn split(s: &Shot, ink: &[Rect], end: usize) -> Option<(f64, usize)> {
    let mut seen: Vec<([f64; 3], usize, usize)> = vec![];
    let mut all = 0;
    for r in ink {
        for y in 0..5 {
            for x in 0..24 {
                let p = Point::new(r.x0 + r.width() * (x as f64 + 0.5) / 24.0, r.y0 + r.height() * (y as f64 + 0.5) / 5.0);
                let (i, c) = under(&s.ops, end, p)?;
                all += 1;
                match seen.iter_mut().find(|g| apart(g.0, c) < 0.16) {
                    Some(g) => g.1 += 1,
                    None => seen.push((c, 1, i)),
                }
            }
        }
    }
    seen.sort_by_key(|g| std::cmp::Reverse(g.1));
    let other = seen.get(1)?;
    Some((1.0 - seen[0].1 as f64 / all as f64, other.2))
}

pub fn find(film: &Film) -> Vec<Problem> {
    let short = film.w.min(film.h) as f64;
    let mut all: BTreeMap<(usize, usize), Vec<Found>> = BTreeMap::new();
    let mut t = 0.0;
    while t < film.end() {
        let s = crate::draw::shot(film, t);
        let large: Vec<_> = s.facts.iter().filter(|f| f.flat.is_none() && f.opacity > 0.6).filter(|f| {
            let n = &film.scenes[f.scene].nodes[f.node];
            matches!(&n.kind, Kind::Text(x) if !n.quiet && !f.ink.is_empty() && x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale >= short * 0.05)
        }).collect();
        let whose = if large.is_empty() { vec![] } else { owners(film, &s) };
        for f in large {
            let whole = f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
            let crossed = s.ops[..f.ops.1.min(s.ops.len())].iter().filter(|o| matches!(o, Op::Draw(shape, _, m, _) if { let b = bounds(shape, m); b.intersect(whole).area() > 0.0 && !(b.contains(Point::new(whole.x0, whole.y0)) && b.contains(Point::new(whole.x1, whole.y1))) })).count();
            if crossed == 0 {
                continue;
            }
            let Some((share, i)) = split(&s, &f.ink, f.ops.1).filter(|x| x.0 >= LEAST) else { continue };
            let name = whose.get(i).copied().flatten().map_or("the background".to_string(), |o| crate::over::called(film, o));
            let list = all.entry((f.scene, f.node)).or_default();
            if list.last().is_none_or(|l| t - l.to > STEP * 1.5) {
                list.push(Found { from: t, to: t, most: 0.0, by: BTreeMap::new() });
            }
            let Some(l) = list.last_mut() else { continue };
            (l.to, l.most) = (t, l.most.max(share));
            *l.by.entry(name).or_default() += 1;
        }
        t += STEP;
    }
    let mut out = vec![];
    for ((k, n), list) in all {
        let Some(l) = list.into_iter().max_by(|a, b| (a.to - a.from).total_cmp(&(b.to - b.from))).filter(|l| l.to - l.from + STEP >= LONG) else { continue };
        let node = &film.scenes[k].nodes[n];
        let by = l.by.iter().max_by_key(|b| b.1).map_or("a shape", |b| b.0.as_str());
        let text = format!("{} stands half on one colour and half on another for {:.1} s: {by} lies behind {:.0}% of its letters. It can be read, but it looks as if the words were in the way. Give the line a calm ground: lower the picture, put the words where nothing stands, or let {by} pass before they come", node.label, l.to - l.from + STEP, l.most * 100.0);
        out.push(Problem { error: false, code: "split-ground", text, place: film.scenes[k].id.clone(), time: Some((l.from, l.to + STEP)) });
    }
    out
}
