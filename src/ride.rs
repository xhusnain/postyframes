use crate::{
    film::Frame,
    style::{Anim, Ease, Len, Tf},
};
use vello_cpu::kurbo::{Affine, BezPath, ParamCurve, ParamCurveDeriv, PathSeg, Point, Rect, Vec2};

pub type Line = Vec<(f64, f64, f64, f64)>;

const STEP: f64 = 1.0 / 60.0;

pub fn walked(path: &BezPath, lifts: bool) -> (Line, f64) {
    let (mut line, mut far): (Line, f64) = (vec![], 0.0);
    for s in path.segments() {
        for k in 0..=24 {
            let u = k as f64 / 24.0;
            let (p, d) = (s.eval(u), match s {
                PathSeg::Line(l) => l.p1 - l.p0,
                PathSeg::Quad(q) => q.deriv().eval(u).to_vec2(),
                PathSeg::Cubic(c) => c.deriv().eval(u).to_vec2(),
            });
            if let Some(l) = line.last().filter(|_| k > 0 || !lifts) {
                far += (p - Point::new(l.1, l.2)).hypot();
            }
            let turn = if d.hypot() > 1e-6 { d.y.atan2(d.x).to_degrees() } else { line.last().map_or(0.0, |l| l.3) };
            line.push((far, p.x, p.y, turn));
        }
    }
    if far > 0.0 {
        line.iter_mut().for_each(|l| l.0 /= far);
    }
    (line, far)
}

pub fn spot(line: &Line, p: f64) -> (f64, f64, f64) {
    let i = line.partition_point(|s| s.0 < p).clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    let k = if b.0 > a.0 { ((p - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
    let turn = (b.3 - a.3 + 540.0).rem_euclid(360.0) - 180.0;
    (a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k, a.3 + turn * k)
}

pub fn nearest(line: &Line, to: Point) -> f64 {
    let mut best = (f64::MAX, 0.0);
    for w in line.windows(2) {
        let (a, b) = (Point::new(w[0].1, w[0].2), Point::new(w[1].1, w[1].2));
        let d = b - a;
        let k = if d.hypot2() > 0.0 { ((to - a).dot(d) / d.hypot2()).clamp(0.0, 1.0) } else { 0.0 };
        let away = (a + d * k - to).hypot();
        if away < best.0 - 1e-9 {
            best = (away, w[0].0 + (w[1].0 - w[0].0) * k);
        }
    }
    best.1
}

pub struct Pace {
    pub stops: Vec<f64>,
    pub rest: f64,
    pub time: f64,
    pub ease: Ease,
}

impl Pace {
    pub fn read(stops: Option<&str>, rest: Option<&str>, time: f64, ease: Ease, line: &Line, mut seen: impl FnMut(&str) -> Option<Point>) -> Result<Pace, String> {
        let mut all = vec![];
        for w in stops.unwrap_or("").split([' ', ',']).filter(|w| !w.is_empty()) {
            let share = w.strip_suffix('%').and_then(|n| n.parse::<f64>().ok()).map(|n| n / 100.0).filter(|n| (0.0..=1.0).contains(n));
            all.push(match (share, w.starts_with('#')) {
                (Some(s), _) => s,
                (None, true) => nearest(line, seen(w).ok_or_else(|| format!("stops: there is no {w} with something drawn in it"))?),
                _ => return Err(format!("stops: \"{w}\" is not a stop. Name what it halts at, stops=\"#stop-1 #stop-2\", or say how far along the way it is, stops=\"30% 65%\"")),
            });
        }
        all.sort_by(f64::total_cmp);
        all.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let rest = rest.map_or(Ok(0.4), |v| crate::style::seconds(v).ok().filter(|v| *v >= 0.0).ok_or(format!("rest=\"{v}\" is how long it waits at each stop, like rest=\"0.4s\"")))?;
        let waits = all.iter().filter(|s| **s < 0.999).count() as f64 * rest;
        if waits >= time * 0.9 {
            return Err(format!("the stops take {waits:.1} s of its {time:.1} s, so nothing is left to move in. Give it a longer time or a shorter rest"));
        }
        Ok(Pace { stops: all, rest, time, ease })
    }

    #[cfg(test)]
    fn halts(&self) -> Vec<(f64, f64)> {
        self.legs().into_iter().filter(|l| l.0 == l.1).map(|l| (l.2, l.3)).collect()
    }

    fn legs(&self) -> Vec<(f64, f64, f64, f64)> {
        let waits: Vec<f64> = self.stops.iter().copied().filter(|s| *s < 0.999).collect();
        let going = self.time - waits.len() as f64 * self.rest;
        let (mut out, mut from, mut t) = (vec![], 0.0, 0.0);
        for s in &waits {
            let long = going * (s - from);
            if long > 1e-6 {
                out.push((from, *s, t, t + long));
            }
            out.push((*s, *s, t + long, t + long + self.rest));
            (from, t) = (*s, t + long + self.rest);
        }
        out.push((from, 1.0, t, self.time));
        out
    }

    pub fn along(&self, t: f64) -> f64 {
        let legs = self.legs();
        let l = legs.iter().find(|l| t < l.3).or(legs.last()).copied().unwrap_or((0.0, 1.0, 0.0, self.time));
        if l.0 == l.1 { l.0 } else { l.0 + (l.1 - l.0) * self.ease.at(((t - l.2) / (l.3 - l.2)).clamp(0.0, 1.0)).clamp(0.0, 1.0) }
    }

    pub fn times(&self) -> Vec<f64> {
        let step = STEP.max(self.time / 3600.0);
        let mut all: Vec<f64> = (0..=(self.time / step).ceil() as usize).map(|k| (k as f64 * step).min(self.time)).chain(self.legs().into_iter().flat_map(|l| [l.2, l.3])).collect();
        all.sort_by(f64::total_cmp);
        all.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        if let Some(end) = all.last_mut() {
            *end = self.time;
        }
        all
    }

    pub fn walked(&self, line: &Line) -> Line {
        self.times().into_iter().map(|t| {
            let (x, y, turn) = spot(line, self.along(t));
            (t / self.time, x, y, turn)
        }).collect()
    }
}

pub struct Way {
    pub group: usize,
    pub path: String,
    pub at: f64,
    pub turn: bool,
    pub again: bool,
    pub hold: (f64, f64),
    pub given: [Option<String>; 4],
    pub name: String,
}

pub fn frames(line: &Line, far: f64, pace: &Pace, turn: bool, (area, pivot, hold): (Rect, Point, Point)) -> Vec<Frame> {
    let half = (area.width().max(area.height()) / 2.0 / far).min(0.25);
    let mut last: Option<f64> = None;
    pace.times().into_iter().map(|t| {
        let s = pace.along(t);
        let (x, y, own) = spot(line, s);
        let mut a = 0.0;
        if turn {
            let (p, q) = (spot(line, (s - half).max(0.0)), spot(line, (s + half).min(1.0)));
            let d = Vec2::new(q.0 - p.0, q.1 - p.1);
            a = if d.hypot() > far * half * 0.2 { d.y.atan2(d.x).to_degrees() } else { last.unwrap_or(own) };
            if let Some(l) = last {
                a = l + (a - l + 540.0).rem_euclid(360.0) - 180.0;
            }
            last = Some(a);
        }
        let to = Point::new(x, y) - pivot - (Affine::rotate(a.to_radians()) * (hold - pivot).to_point()).to_vec2();
        Frame { at: t / pace.time, own: [Some(Tf::Move(Len::Px(to.x), Len::Px(to.y))), Some(Tf::Rotate(a)), None], ..Default::default() }
    }).collect()
}

pub fn anim(at: f64, time: f64, again: bool) -> Anim {
    Anim { name: "path".into(), dur: time, delay: at, ease: Ease::Linear, count: if again { f64::INFINITY } else { 1.0 }, alternate: false, reverse: false, before: true, after: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn road() -> (Line, f64) {
        walked(&BezPath::from_svg("M 0 0 H 100 V 100").unwrap(), false)
    }

    #[test]
    fn a_ride_halts_at_each_stop_for_its_rest_and_arrives_in_time() {
        let (road, far) = road();
        assert!((far - 200.0).abs() < 1e-6);
        let of = |stops: &str| Pace::read(Some(stops), Some("0.5s"), 5.0, Ease::Linear, &road, |w| (w == "#shop").then_some(Point::new(110.0, 48.0)));
        let p = of("#shop 25%").unwrap();
        assert!((p.stops[0] - 0.25).abs() < 1e-9 && (p.stops[1] - 0.74).abs() < 1e-3, "{:?}", p.stops);
        let halts = p.halts();
        assert!(halts.len() == 2 && (halts[0].0 - 1.0).abs() < 1e-6 && (halts[0].1 - 1.5).abs() < 1e-6, "{halts:?}");
        assert!((p.along(1.2) - 0.25).abs() < 1e-9 && p.along(0.0) == 0.0 && (p.along(5.0) - 1.0).abs() < 1e-9);
        for k in 1..200 {
            let time = k as f64 * 0.37;
            let p = Pace { stops: vec![0.13, 0.31, 0.77], rest: time / 9.0, time, ease: Ease::Linear };
            assert!(p.times().last() == Some(&time) && p.walked(&road).last().unwrap().0 == 1.0, "{time}");
        }
        assert!(p.times().windows(2).all(|w| p.along(w[1]) >= p.along(w[0]) - 1e-12));
        assert!(of("#gone").is_err_and(|m| m.contains("there is no #gone")) && of("half").is_err() && of("120%").is_err());
        assert!(Pace::read(Some("20% 40%"), Some("3s"), 5.0, Ease::Linear, &road, |_| None).is_err_and(|m| m.contains("6.0 s of its 5.0 s")));
    }

    #[test]
    fn a_ride_longer_than_a_minute_stays_on_its_road_to_the_end() {
        let (road, _) = road();
        for time in [59.0, 61.0, 90.0, 600.0] {
            let p = Pace { stops: vec![], rest: 0.0, time, ease: Ease::Linear };
            let all = p.walked(&road);
            assert!(all.len() < 3700 && all.windows(2).all(|w| w[1].0 - w[0].0 < 0.001), "{time} {}", all.len());
            assert!(all.iter().all(|s| s.2.abs() < 1e-6 || (s.1 - 100.0).abs() < 1e-6), "{time}");
        }
    }

    #[test]
    fn what_rides_keeps_its_held_point_on_the_line_and_turns_softly() {
        let (road, far) = road();
        let pace = Pace::read(None, None, 2.0, Ease::Linear, &road, |_| None).unwrap();
        let area = Rect::new(-10.0, -5.0, 10.0, 5.0);
        let (pivot, wheels) = (area.center(), Point::new(0.0, 5.0));
        let all = frames(&road, far, &pace, true, (area, pivot, wheels));
        let mut before = 0.0;
        for f in &all {
            let (Some(Tf::Move(Len::Px(x), Len::Px(y))), Some(Tf::Rotate(a))) = (f.own[0], f.own[1]) else { panic!() };
            let m = Affine::translate((pivot.x + x, pivot.y + y)) * Affine::rotate(f64::to_radians(a)) * Affine::translate(-pivot.to_vec2());
            let on = spot(&road, pace.along(f.at * 2.0));
            assert!(((m * wheels) - Point::new(on.0, on.1)).hypot() < 1e-6);
            assert!((a - before).abs() < 30.0, "{before} {a}");
            before = a;
        }
        assert!((before - 90.0).abs() < 1.0, "{before}");
    }
}
