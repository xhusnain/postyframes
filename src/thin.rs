use std::collections::BTreeMap;

use vello_cpu::kurbo::{Affine, Rect, Shape};

use crate::{
    draw::{area, pose},
    film::{Film, Kind, Node, Problem, Scene},
    formula::Now,
    vector::{Alive, Drawing, Ink},
};

pub const BOXED: &str = "In real depth: perspective: 1200px on the parent, transform-style: preserve-3d on the card, backface-visibility: hidden on its two faces, rotateY(180deg) on the back, and @keyframes from rotateY(0deg) to rotateY(180deg) on the card";
pub const DRAWN: &str = "In real depth: <g flip=\"{180*ramp(t, 1, 1.6)}\">, with <g side=\"front\"> and <g side=\"back\"> inside";
const LEFT: f64 = 0.72;
const LONG: f64 = 3.0;
const MARKS: usize = 5;

#[derive(Clone, Copy, PartialEq)]
enum What {
    Boxed,
    Card,
    Figure,
    Person,
}

#[derive(Clone, Copy)]
struct Look {
    t: f64,
    size: (f64, f64),
    rect: Rect,
}

struct Thing {
    name: String,
    what: What,
    looks: Vec<Look>,
}

struct Part {
    marks: usize,
    card: bool,
    person: bool,
    ink: u32,
    on: Option<(f64, f64)>,
}

struct Press {
    from: f64,
    to: f64,
    left: f64,
    wide: bool,
}

impl Look {
    fn new(t: f64, m: Affine, area: Rect) -> Option<Look> {
        let [a, b, c, d, ..] = m.as_coeffs();
        let size = (a.hypot(b), c.hypot(d));
        (size.0.max(size.1) > 1e-3 && (a * c + b * d).abs() <= 0.05 * size.0 * size.1 + 1e-9).then(|| Look { t, size, rect: m.transform_rect_bbox(area) })
    }

    fn part(&self, wide: bool) -> f64 {
        if wide { self.size.0 / self.size.1.max(1e-9) } else { self.size.1 / self.size.0.max(1e-9) }
    }

    fn other(&self, wide: bool) -> f64 {
        if wide { self.size.1 } else { self.size.0 }
    }
}

fn held(a: &Look, b: &Look, wide: bool) -> bool {
    let (p, q) = if wide { ((a.rect.x0, a.rect.x1), (b.rect.x0, b.rect.x1)) } else { ((a.rect.y0, a.rect.y1), (b.rect.y0, b.rect.y1)) };
    (p.0 - q.0).abs().min((p.1 - q.1).abs()) < 0.04 * (p.1 - p.0)
}

fn pressed(looks: &[Look], wide: bool) -> Option<(usize, usize, f64)> {
    let part = |l: &Look| l.part(wide);
    let mut best: Option<(usize, usize, f64)> = None;
    for (j, n) in looks.iter().enumerate() {
        for (i, w) in looks[..j].iter().enumerate().rev().take_while(|(_, w)| n.t - w.t <= LONG) {
            let left = part(n) / part(w).max(1e-9);
            let keeps = (0.85..1.06).contains(&(n.other(wide) / w.other(wide).max(1e-9)));
            if left < LEFT && best.is_none_or(|b| left < b.2 - 1e-6) && keeps && !held(w, n, wide) && looks[i..j].iter().any(|k| part(k) > part(n) * 1.04 && part(k) < part(w) * 0.99) {
                best = Some((i, j, left));
            }
        }
    }
    best
}

fn press(x: &Thing, all: &[Thing]) -> Option<Press> {
    [true, false].into_iter().find_map(|wide| {
        let (i, j, left) = pressed(&x.looks, wide)?;
        let (w, n) = (x.looks[i], x.looks[j]);
        let after = |l: &&Look| l.t > n.t && l.t <= n.t + LONG;
        let again = x.looks.iter().filter(after).find(|l| l.part(wide) > w.part(wide) * 0.9);
        let other = || {
            left < 0.08 && all.iter().filter(|o| !std::ptr::eq(*o, x) && o.what == x.what).any(|o| {
                let near = |l: &Look| (l.rect.center() - w.rect.center()).hypot() < 0.15 * w.rect.width().max(w.rect.height());
                o.looks.iter().any(|l| (l.t - n.t).abs() < 0.15 && l.part(wide) < w.part(wide) * 0.2) && o.looks.iter().filter(after).any(|l| l.part(wide) > w.part(wide) * 0.8 && near(l))
            })
        };
        let body = matches!(x.what, What::Figure | What::Person);
        let fine = if body && wide { true } else if body { again.is_some_and(|a| a.t - w.t > 0.3) } else { again.is_some() || other() };
        fine.then(|| Press { from: w.t, to: again.map_or(n.t, |a| a.t), left, wide })
    })
}

fn owned(d: &Drawing) -> BTreeMap<usize, Part> {
    let mut out: BTreeMap<usize, Part> = BTreeMap::new();
    for p in &d.pieces {
        let mut on: Option<(f64, f64)> = None;
        for &g in &p.groups {
            if let Some(own) = d.groups[g].on {
                on = Some(on.map_or(own, |o| (o.0.max(own.0), o.1.min(own.1))));
            }
            let x = out.entry(g).or_insert_with(|| {
                let (r, all) = (p.path.bounding_box(), d.groups[g].area);
                let card = p.groups.last() == Some(&g) && p.live.is_none() && r.area() >= 0.7 * all.area() && p.path.area().abs() >= 0.85 * r.area() && r.area() > 0.0;
                Part { marks: 0, card, person: false, ink: if let Ink::Own(c) = p.fill { c.to_rgba8().to_u32() } else { 0 }, on }
            });
            x.marks += p.word.is_none() as usize;
            x.person |= matches!(p.live.as_deref(), Some(Alive::Person(..)));
        }
    }
    out
}

fn inside(d: &Drawing, n: &Node, s: &Scene, fps: f64, least: f64) -> Vec<Thing> {
    let mut all: Vec<Thing> = vec![];
    let mut film: BTreeMap<(String, usize, u32, usize), Thing> = BTreeMap::new();
    let mut seen: BTreeMap<(u64, String, usize, u32), usize> = BTreeMap::new();
    let k = d.place(n.rect, &n.style).determinant().abs().sqrt();
    let last = (s.dur * fps).round() as usize;
    for (g, part) in owned(d) {
        let x = &d.groups[g];
        let what = if part.person { What::Person } else if part.card && part.marks > 1 { What::Card } else if part.marks >= MARKS { What::Figure } else { continue };
        let moves = x.live.is_some() || !x.moves.is_empty() || !x.looks.is_empty();
        if !moves && part.on.is_none() || x.area.width().max(x.area.height()) * k < least {
            continue;
        }
        let (from, to) = part.on.map_or((0, last), |(a, b)| (((a.max(0.0) * fps).round() as usize).min(last), ((b.min(s.dur) * fps).round() as usize).min(last)));
        let looks = (from..if moves { to } else { to.min(from + 1) }).filter_map(|f| {
            let t = f as f64 / fps;
            let slots = d.slots(t - n.since);
            let p = pose(x.look(t), &x.moves, t, x.area);
            Look::new(t, x.stands(&Now { t, u: 0.0, slots: &slots }) * p.at, x.area).filter(|_| p.opacity > 0.3 && p.tilt == (0.0, 0.0))
        });
        let thing = Thing { name: x.name.clone(), what, looks: looks.collect() };
        if let Some((a, _)) = part.on {
            let nth = seen.entry((a.to_bits(), x.name.clone(), part.marks, part.ink)).or_insert(0);
            film.entry((x.name.clone(), part.marks, part.ink, *nth)).and_modify(|o| o.looks.extend(&thing.looks)).or_insert(thing);
            *nth += 1;
        } else {
            all.push(thing);
        }
    }
    all.extend(film.into_values());
    all.iter_mut().for_each(|x| x.looks.sort_by(|a, b| a.t.total_cmp(&b.t)));
    all
}

fn whole(n: &Node, s: &Scene, fps: f64, least: f64) -> Option<Thing> {
    let what = match &n.kind {
        Kind::Box if !n.kids.is_empty() => What::Boxed,
        Kind::Image(..) | Kind::Clip(_) => What::Boxed,
        Kind::Drawing(d) if d.pieces.iter().any(|p| matches!(p.live.as_deref(), Some(Alive::Person(..)))) => What::Person,
        Kind::Drawing(d) if d.pieces.len() >= MARKS => What::Figure,
        _ => return None,
    };
    if n.moves.is_empty() && n.acts.is_none() || n.rect.width().max(n.rect.height()) < least {
        return None;
    }
    let looks = (0..(s.dur * fps).round() as usize).filter_map(|f| {
        let t = f as f64 / fps;
        let r = area(n, t);
        let p = pose(&n.look(t), &n.moves, t, r);
        Look::new(t, p.at, r).filter(|_| p.opacity > 0.3 && p.tilt == (0.0, 0.0))
    });
    Some(Thing { name: n.label.clone(), what, looks: looks.collect() })
}

fn cure(what: What, p: &Press) -> String {
    let (a, b) = (p.from, p.to);
    match what {
        What::Boxed => format!("looks like paper and not like a card that turns. {BOXED}"),
        What::Card => format!("looks like paper and not like a card that turns. {}", DRAWN.replace("1, 1.6", &format!("{a:.2}, {b:.2}"))),
        What::Person => format!("looks like a paper doll. Take the scale away: does=\"twirl at {a:.1}s\" on the <person> goes round with side and back, does=\"turn at {a:.1}s\" shows the back and stays there"),
        What::Figure => format!("looks like a paper doll: a body that turns shows its other sides and never gets narrow. Let <person does=\"twirl at {a:.1}s\"/> do it, who has a side and a back (postyframes things person). Or draw front, side and back yourself, each in a <g> of its own, and show one after the other from {a:.1} to {b:.1} s. Only a flat thing turns with <g flip=\"{{360*ramp(t, {a:.1}, {b:.1})}}\">, with <g side=\"front\"> and <g side=\"back\"> inside"),
    }
}

pub fn find(film: &Film) -> Vec<Problem> {
    let (fps, side) = (film.fps as f64, film.w.min(film.h) as f64);
    let least = side * 0.15;
    let told = |name: &str| film.notes.iter().any(|p| p.code == "squash" && p.place.ends_with(name));
    let mut out = vec![];
    for s in &film.scenes {
        let mut all: Vec<Thing> = s.nodes.iter().skip(1).filter_map(|n| whole(n, s, fps, least)).collect();
        for n in &s.nodes {
            if let Kind::Drawing(d) = &n.kind {
                all.extend(inside(d, n, s, fps, least));
            }
        }
        for x in all.iter().filter(|x| !told(&x.name)) {
            let Some(p) = press(x, &all) else { continue };
            let (way, stays) = if p.wide { ("width", "height") } else { ("height", "width") };
            let text = format!("{} is pressed to {:.0}% of its {way} while its {stays} stays, which {}", x.name, p.left * 100.0, cure(x.what, &p));
            out.push(Problem { error: false, code: "squash", text, place: s.id.clone(), time: Some((s.start + p.from, s.start + p.to)) });
        }
    }
    out
}
