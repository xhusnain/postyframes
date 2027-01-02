use crate::{
    draw,
    film::{Film, Move, Node, Problem, Scene},
    style::{Len, Tf},
};
use vello_cpu::kurbo::{Affine, Point, Rect, Vec2};

const SEEN: f64 = 8.0;

#[derive(Clone)]
struct State {
    t: f64,
    tf: Vec<Tf>,
    lens: Option<(usize, f64)>,
}

struct Box3 {
    own: [Option<Tf>; 3],
    size: (f64, f64),
    at: Rect,
    origin: Point,
    up: Affine,
    far: f64,
    solid: bool,
}

#[derive(Clone, Copy)]
struct Around {
    far: f64,
    eye: Point,
}

fn turned(h: &mut [f64; 4], i: usize, j: usize, by: f64) {
    let (s, c) = by.to_radians().sin_cos();
    (h[i], h[j]) = (c * h[i] - s * h[j], s * h[i] + c * h[j]);
}

fn applied(h: &mut [f64; 4], f: &Tf, (w, t): (f64, f64)) {
    match *f {
        Tf::Move(x, y) => (h[0], h[1]) = (h[0] + x.of(w) * h[3], h[1] + y.of(t) * h[3]),
        Tf::Scale(x, y) => (h[0], h[1]) = (h[0] * x, h[1] * y),
        Tf::Rotate(d) => turned(h, 0, 1, d),
        Tf::Skew(x, y) => (h[0], h[1]) = (h[0] + x.to_radians().tan() * h[1], h[1] + y.to_radians().tan() * h[0]),
        Tf::Tilt(x, y) => {
            turned(h, 2, 0, y);
            turned(h, 1, 2, x);
        }
    }
}

fn through(p: (f64, f64), own: &[Option<Tf>; 3], tf: &[Tf], lens: Option<(usize, f64)>, size: (f64, f64)) -> [f64; 4] {
    let mut h = [p.0, p.1, 0.0, 1.0];
    for i in (0..=tf.len()).rev() {
        if let Some(f) = tf.get(i) {
            applied(&mut h, f, size);
        }
        if let Some((_, d)) = lens.filter(|l| l.0 == i) {
            h[3] -= h[2] / d;
        }
    }
    own.iter().rev().flatten().for_each(|f| applied(&mut h, f, size));
    h
}

impl Box3 {
    fn web(&self, p: Point, tf: &[Tf], lens: Option<(usize, f64)>, around: Option<Around>) -> Option<Point> {
        let o = self.origin;
        let mut h = through((p.x - o.x, p.y - o.y), &self.own, tf, lens, self.size);
        let mut from = o;
        if let Some(a) = around {
            (h[0], h[1], h[3]) = (h[0] + (o.x - a.eye.x) * h[3], h[1] + (o.y - a.eye.y) * h[3], h[3] - h[2] / a.far);
            from = a.eye;
        }
        (h[3] > 1e-6).then(|| self.up * Point::new(from.x + h[0] / h[3], from.y + h[1] / h[3]))
    }

    fn engine(&self, p: Point, tf: &[Tf], around: Option<Around>) -> Option<Point> {
        let o = self.origin.to_vec2();
        let own = self.own.iter().flatten().fold(Affine::translate(o), |m, f| m * draw::matrix(&[*f], self.size));
        let m = self.up * own * draw::matrix(tf, self.size) * Affine::translate(-o);
        let lies = if draw::outer(tf) { self.up } else { m };
        let hinge = m * self.origin;
        let tilt = draw::lean(tf);
        let space = |far: Option<f64>, unit: f64, eye: Point| crate::turn::Space::new(far, unit, eye).turned(tilt, lies, hinge).plane();
        let c = self.up.as_coeffs();
        let plane = match around {
            Some(a) => Some(space(Some(a.far), (c[0] * c[3] - c[1] * c[2]).abs().sqrt(), self.up * a.eye)),
            None if self.solid => Some(space(None, 1.0, hinge)),
            None => (tilt.0.abs() + tilt.1.abs() > 0.02).then(|| crate::turn::leaned(tilt, lies, hinge, self.far).unwrap_or_else(|| draw::plane(tilt, hinge, self.far))),
        };
        let q = m * p;
        plane.map_or(Some(q), |x| draw::project(&x, q.x, q.y).map(|v| Point::new(v.0, v.1)))
    }
}

fn apart(b: &Box3, frame: Rect, one: impl Fn(Point) -> Option<Point>, other: impl Fn(Point) -> Option<Point>) -> f64 {
    let near = frame.inflate(frame.width() * 0.1, frame.height() * 0.1);
    let spots = (0..=10).flat_map(|i| (0..=10).map(move |j| (i as f64 / 10.0, j as f64 / 10.0)));
    spots.filter_map(|(x, y)| {
        let p = Point::new(b.at.x0 + b.at.width() * x, b.at.y0 + b.at.height() * y);
        let (u, v) = (one(p)?, other(p)?);
        (near.contains(u) || near.contains(v)).then(|| (u - v).hypot())
    }).fold(0.0, f64::max)
}

fn between(a: &State, b: &State) -> Option<State> {
    let mid = |x: f64, y: f64| (x + y) / 2.0;
    let len = |x: Len, y: Len| match (x, y) {
        (Len::Px(x), Len::Px(y)) => Some(Len::Px(mid(x, y))),
        (Len::Pct(x), Len::Pct(y)) => Some(Len::Pct(mid(x, y))),
        _ => None,
    };
    if a.tf.len() != b.tf.len() {
        return None;
    }
    let tf = a.tf.iter().zip(&b.tf).map(|(x, y)| Some(match (*x, *y) {
        (Tf::Move(a, b), Tf::Move(c, d)) => Tf::Move(len(a, c)?, len(b, d)?),
        (Tf::Scale(a, b), Tf::Scale(c, d)) => Tf::Scale(mid(a, c), mid(b, d)),
        (Tf::Rotate(a), Tf::Rotate(c)) => Tf::Rotate(mid(a, c)),
        (Tf::Skew(a, b), Tf::Skew(c, d)) => Tf::Skew(mid(a, c), mid(b, d)),
        (Tf::Tilt(a, b), Tf::Tilt(c, d)) => Tf::Tilt(mid(a, c), mid(b, d)),
        _ => return None,
    })).collect::<Option<Vec<_>>>()?;
    let lens = a.lens.zip(b.lens).map(|(x, y)| (x.0, mid(x.1, y.1)));
    Some(State { t: mid(a.t, b.t), tf, lens })
}

fn states(moves: &[Move], still: State) -> (Vec<State>, bool) {
    let mut out: Vec<State> = vec![];
    for m in moves.iter().filter(|m| !crate::css::BUILT_IN_NAMES.contains(&m.anim.name.as_str())) {
        let mut last: Option<State> = None;
        for f in &m.frames.0 {
            let Some(tf) = &f.tf else { continue };
            let now = State { t: m.anim.delay + m.anim.dur * f.at, tf: tf.clone(), lens: f.lens };
            out.extend(last.as_ref().and_then(|l| between(l, &now)));
            out.push(now.clone());
            last = Some(now);
        }
    }
    let animated = !out.is_empty();
    if !animated || !still.tf.is_empty() {
        out.push(still);
    }
    (out, animated)
}

fn straightened(tf: &[Tf], size: (f64, f64)) -> Option<(Vec<Tf>, String)> {
    let turns: Vec<&Tf> = tf.iter().filter(|f| matches!(f, Tf::Tilt(..) | Tf::Rotate(_))).collect();
    let q: [[f64; 4]; 3] = std::array::from_fn(|k| {
        let mut h = [0.0; 4];
        h[k] = 1.0;
        turns.iter().rev().for_each(|f| applied(&mut h, f, size));
        h
    });
    let round = |v: f64| (v * 10.0).round() / 10.0 + 0.0;
    let x = round((-q[2][1]).atan2(q[2][2]).to_degrees());
    let y = round(q[2][0].clamp(-1.0, 1.0).asin().to_degrees());
    let z = round((-q[1][0]).atan2(q[0][0]).to_degrees());
    let moved = through((0.0, 0.0), &[None; 3], tf, None, size);
    let (dx, dy) = (round(moved[0]), round(moved[1]));
    let mut out = vec![];
    let mut said = vec![];
    if dx != 0.0 || dy != 0.0 {
        out.push(Tf::Move(Len::Px(dx), Len::Px(dy)));
        said.push(format!("translate({dx}px, {dy}px)"));
    }
    for (v, f, name) in [(x, Tf::Tilt(x, 0.0), "rotateX"), (y, Tf::Tilt(0.0, y), "rotateY"), (z, Tf::Rotate(z), "rotate")] {
        if v != 0.0 {
            out.push(f);
            said.push(format!("{name}({v}deg)"));
        }
    }
    for f in tf {
        match *f {
            Tf::Scale(a, b) => said.push(format!("scale({a}, {b})")),
            Tf::Skew(a, b) => said.push(format!("skew({a}deg, {b}deg)")),
            _ => continue,
        }
        out.push(*f);
    }
    (x.abs() <= 80.0 && y.abs() <= 80.0).then(|| (out, said.join(" ")))
}

fn tilts(n: &Node) -> bool {
    let moved = n.moves.iter().flat_map(|m| &m.frames.0).filter_map(|f| f.tf.as_ref()).flatten();
    n.style.tf.iter().chain(moved).any(|f| matches!(f, Tf::Tilt(x, y) if *x != 0.0 || *y != 0.0))
}

fn one(s: &Scene, i: usize, frame: Rect) -> Option<Problem> {
    let n = &s.nodes[i];
    let framed = n.moves.iter().flat_map(|m| &m.frames.0).any(|f| f.lens.is_some());
    if n.style.lens.is_none() && !framed || n.style.hidden {
        return None;
    }
    let parent = n.parents.last().map(|p| &s.nodes[*p]);
    if parent.is_some_and(|p| p.style.solid) {
        return None;
    }
    let (all, animated) = states(&n.moves, State { t: s.dur / 2.0, tf: n.style.tf.clone(), lens: n.style.lens });
    let lensed = all.iter().find_map(|x| x.lens.map(|l| (x, l)))?;
    let placed = |t: f64| {
        let at = draw::area(n, t);
        let up = n.parents.iter().fold(Affine::IDENTITY, |m, p| {
            let p = &s.nodes[*p];
            m * draw::carried(p, t) * draw::pose(&p.look(t), &p.moves, t, draw::area(p, t)).at
        });
        let size = (at.width(), at.height());
        Box3 { own: n.style.own, size, at, origin: at.origin() + Vec2::new(n.style.origin.0.of(size.0), n.style.origin.1.of(size.1)), up, far: frame.width().max(frame.height()) * 1.1, solid: n.style.solid }
    };
    let outer = parent.and_then(|p| {
        let r = draw::area(p, s.dur / 2.0);
        Some(Around { far: p.style.far?, eye: r.origin() + Vec2::new(p.style.eye.0.of(r.width()), p.style.eye.1.of(r.height())) })
    });
    let worst = |f: &dyn Fn(&State, &Box3) -> f64| all.iter().map(|x| f(x, &placed(x.t))).fold(0.0, f64::max);
    let now = worst(&|x, b| apart(b, frame, |p| b.web(p, &x.tf, x.lens, outer), |p| b.engine(p, &x.tf, outer)));
    if now <= SEEN {
        return None;
    }
    let (first, (k, far)) = lensed;
    let b = placed(first.t);
    let before = through((0.0, 0.0), &b.own, &first.tf[..k.min(first.tf.len())], None, b.size);
    let made = outer.is_none().then(|| Around { far, eye: b.origin + Vec2::new(before[0], before[1]) });
    let form = outer.or(made)?;
    let truth = |x: &State| if outer.is_some() { None } else { x.lens };
    let off = |x: &State, b: &Box3, tf: &[Tf], around: Option<Around>| apart(b, frame, |p| b.web(p, &x.tf, truth(x), outer), |p| b.engine(p, tf, around));
    let line = (!animated && n.style.own.iter().all(Option::is_none)).then(|| straightened(&first.tf, b.size)).flatten();
    let parent_code = made.map(|a| {
        let r = parent.map_or(frame, |p| draw::area(p, first.t));
        let at = a.eye - r.origin();
        format!("perspective: {}px; perspective-origin: {}px {}px on the element around it", a.far, (at.x * 10.0).round() / 10.0, (at.y * 10.0).round() / 10.0)
    });
    let shares = |j: usize| j != i && s.nodes[j].parents.last() == n.parents.last() && tilts(&s.nodes[j]);
    let shared = (0..s.nodes.len()).find(|j| shares(*j)).zip(parent_code.clone());
    let kept = format!("perspective({far}px) ");
    let mut advice = None;
    if let (Some((tf, said)), None) = (&line, outer) {
        if worst(&|x, b| off(x, b, tf, None)) <= SEEN {
            advice = Some(format!("Write transform: {kept}{said}"));
        }
    }
    let same = worst(&|x, b| off(x, b, &x.tf, Some(form)));
    if advice.is_none() && same <= SEEN {
        advice = Some(match &parent_code {
            Some(code) => format!("Take perspective() out of transform and write {code}"),
            None => "The box around it already gives the perspective that is drawn: take perspective() out of transform".into(),
        });
    }
    if let (None, Some((tf, said))) = (&advice, &line) {
        if worst(&|x, b| off(x, b, tf, Some(form))) <= SEEN {
            let first = parent_code.as_ref().map_or_else(|| "Take perspective() out, as the box around it has it".to_string(), |c| format!("Take perspective() out and write {c}"));
            advice = Some(format!("{first}, and write transform: {said}"));
        }
    }
    let sizes = worst(&|x, b| apart(b, frame, |p| b.web(p, &x.tf, x.lens, outer), |p| b.web(p, &x.tf, x.lens.map(|l| (l.0, b.far)), outer)));
    let moved = worst(&|x, b| apart(b, frame, |p| b.web(p, &x.tf, x.lens, outer), |p| b.web(p, &x.tf, x.lens.map(|l| (x.tf.iter().rposition(|f| matches!(f, Tf::Move(..))).map_or(l.0, |i| l.0.max(i + 1)), l.1)), outer)));
    let mut causes = vec![];
    if outer.is_some() {
        causes.push("a browser adds it to the perspective of the box around, the engine does not".to_string());
    } else if n.style.solid {
        causes.push("a card gets its perspective only from the box around it".to_string());
    } else if sizes > SEEN / 2.0 {
        causes.push(format!("distance: {far}px is written, the engine uses {}px", b.far.round()));
    }
    if moved > SEEN / 2.0 && outer.is_none() {
        causes.push("centre: it moves with translate here and stays in a browser".to_string());
    }
    if same > SEEN {
        causes.push("order: the engine turns rotateX outside rotateY and moves before it turns".to_string());
    }
    if causes.is_empty() {
        causes.push("distance, centre and order together".to_string());
    }
    let advice = advice.unwrap_or_else(|| {
        if animated {
            let with = worst(&|x, b| apart(b, frame, |p| b.web(p, &x.tf, truth(x), outer), |p| b.engine(p, &x.tf, Some(form))));
            let parent = parent_code.filter(|_| with < now - SEEN / 2.0).map_or_else(String::new, |c| format!("Take perspective() out of transform and write {c}. "));
            format!("{parent}In @keyframes write translate first, then rotateX, then rotateY: that is the order the engine draws, whatever is written")
        } else {
            "This cannot be drawn here: no one line of translate, rotateX, rotateY and rotate comes within 8 px, because the turns need a move in depth, a turn past 80deg or another order of scale".into()
        }
    });
    let also = shared.filter(|x| advice.contains(&x.1)).map_or_else(String::new, |(j, _)| format!(". That would give {} the perspective too: put this element alone into a box of the same place and size as the one around it, and write the perspective there", s.nodes[j].label));
    Some(Problem { error: false, code: "perspective", text: format!("perspective() in transform is drawn up to {} px from where a browser draws it ({}). {advice}{also}", now.round(), causes.join("; ")), place: n.label.clone(), time: None })
}

pub fn told(film: &Film) -> Vec<Problem> {
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    film.scenes.iter().flat_map(|s| (0..s.nodes.len()).filter_map(move |i| one(s, i, frame))).collect()
}
