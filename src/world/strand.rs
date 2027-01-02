use super::limb::End;
use super::{Num, V3, add, cross, dot, mul, norm, nums, sub};

pub const ROWS: usize = 80;
const FINE: usize = 24;
const ROUND: [(f32, usize); 3] = [(32.0, 10), (70.0, 14), (200.0, 20)];
const MOST: usize = 28;
pub const TOLD: &str = "a strand is one soft line with many bends, for a tentacle, a tail, a noodle, a hose: path=\"0 0 0, 0.6 0.4 0, 1.4 0.1 0.3\" size=\"0.3 0.2 0.04\". Its points are places or places on things, like a limb's";

#[derive(Clone)]
pub struct Strand {
    pub mid: Vec<End>,
    thick: Vec<f32>,
    wave: Option<([Num; 2], f32)>,
    curl: Option<Num>,
    sides: usize,
}

fn smooth(pts: &[V3]) -> Vec<V3> {
    let last = pts.len() - 1;
    if last == 1 {
        return (0..=FINE).map(|k| add(pts[0], mul(sub(pts[1], pts[0]), k as f32 / FINE as f32))).collect();
    }
    let beyond = |a: V3, b: V3| add(a, sub(a, b));
    let get = |i: isize| if i < 0 { beyond(pts[0], pts[1]) } else if i as usize > last { beyond(pts[last], pts[last - 1]) } else { pts[i as usize] };
    let gap = |a: V3, b: V3| dot(sub(b, a), sub(b, a)).sqrt().sqrt().max(1e-3);
    let mut out = Vec::with_capacity(last * FINE + 1);
    for i in 0..last as isize {
        let p = [get(i - 1), get(i), get(i + 1), get(i + 2)];
        let t1 = gap(p[0], p[1]);
        let t2 = t1 + gap(p[1], p[2]);
        let t3 = t2 + gap(p[2], p[3]);
        let mix = |a: V3, b: V3, from: f32, to: f32, t: f32| add(mul(a, (to - t) / (to - from)), mul(b, (t - from) / (to - from)));
        for k in 0..FINE {
            let t = t1 + (t2 - t1) * k as f32 / FINE as f32;
            let (a, b, c) = (mix(p[0], p[1], 0.0, t1, t), mix(p[1], p[2], t1, t2, t), mix(p[2], p[3], t2, t3, t));
            out.push(mix(mix(a, b, 0.0, t2, t), mix(b, c, t1, t3, t), t1, t2, t));
        }
    }
    out.push(pts[last]);
    out
}

fn even(line: &[V3]) -> (Vec<V3>, f32) {
    let mut gone = vec![0.0f32];
    for w in line.windows(2) {
        let d = sub(w[1], w[0]);
        gone.push(gone[gone.len() - 1] + dot(d, d).sqrt());
    }
    let whole = gone[gone.len() - 1];
    let mut k = 0;
    let at = (0..=ROWS).map(|i| {
        let want = whole * i as f32 / ROWS as f32;
        while k + 2 < gone.len() && gone[k + 1] < want {
            k += 1;
        }
        let long = gone[k + 1] - gone[k];
        add(line[k], mul(sub(line[k + 1], line[k]), if long > 1e-9 { ((want - gone[k]) / long).clamp(0.0, 1.0) } else { 0.0 }))
    }).collect();
    (at, whole)
}

fn mirrored(v: V3, n: V3) -> V3 {
    let c = dot(n, n);
    if c > 1e-12 { sub(v, mul(n, 2.0 * dot(n, v) / c)) } else { v }
}

fn carried(side: V3, from: (V3, V3), to: (V3, V3)) -> V3 {
    let step = sub(to.0, from.0);
    let (r, t) = (mirrored(side, step), mirrored(from.1, step));
    let r = mirrored(r, sub(to.1, t));
    let r = sub(r, mul(to.1, dot(r, to.1)));
    if dot(r, r) > 1e-8 { norm(r) } else { side }
}

fn ways(line: &[V3], first: V3) -> Vec<V3> {
    let mut last = first;
    line.windows(2).map(|w| {
        let d = sub(w[1], w[0]);
        if dot(d, d) > 1e-14 { last = norm(d) }
        last
    }).collect()
}

impl Strand {
    pub fn read(mid: Vec<End>, size: &str, wave: Option<&str>, curl: Option<&str>, held: bool) -> Result<Strand, String> {
        let thick: Vec<f32> = size.split_whitespace().filter_map(|v| v.parse().ok()).filter(|v| *v > 0.0).map(|v: f32| v / 2.0).collect();
        if thick.is_empty() || thick.len() > 8 || thick.len() != size.split_whitespace().count() {
            return Err(format!("size=\"{size}\" is how thick a strand is, in units: one to eight numbers from its start to its end, like size=\"0.3 0.2 0.04\""));
        }
        let wave = wave.map(|v| {
            let wrong = |m: &str| format!("wave=\"{v}\" is how far it swings to the side, in units, how many waves are on it, and how many run along it each second, like wave=\"0.1 1.5 0.6\"{m}");
            let mut n = nums(v, 4, f32::NAN).map_err(|m| wrong(&format!(": {m}")))?;
            n.truncate(3);
            let pace = match n.pop() {
                Some(Num::Still(p)) if p.is_finite() => p,
                Some(Num::Still(_)) => return Err(wrong("")),
                _ => return Err(wrong(": the third number can't be a formula, the wave would jump")),
            };
            let [far, many] = <[Num; 2]>::try_from(n).map_err(|_| wrong(""))?;
            Ok(([far, many], pace))
        }).transpose()?;
        let curl = curl.map(|v| nums(v, 1, 0.0).map(|mut n| n.remove(0)).map_err(|m| format!("curl=\"{v}\" is how many turns its far part rolls up, like curl=\"0.8\" or curl=\"{{1 - ramp(t, 1, 2)}}\": {m}"))).transpose()?;
        if held && curl.is_some() {
            return Err("curl rolls up the free end, and this end is held by a thing. Leave curl out, or end the path at a place".into());
        }
        let most = thick.iter().fold(0.0, |a: f32, r| a.max(r * 2.0));
        let sides = if most <= 0.08 { 10 } else if most <= 0.16 { 14 } else { 20 };
        Ok(Strand { mid, thick, wave, curl, sides })
    }

    pub fn moves(&self) -> bool {
        let live = |n: &Num| !matches!(n, Num::Still(_));
        self.wave.as_ref().is_some_and(|(n, pace)| *pace != 0.0 || n.iter().any(live)) || self.curl.as_ref().is_some_and(live)
    }

    pub fn sides(&self) -> usize {
        self.sides
    }

    pub fn seen(&mut self, pixels: f32) {
        self.sides = ROUND.iter().find(|r| pixels <= r.0).map_or(MOST, |r| r.1);
    }

    pub fn calm(&self) -> bool {
        self.sides < 20 && self.curl.is_none() && self.mid.len() < 4 && self.wave.as_ref().is_none_or(|(n, _)| matches!(n[1], Num::Still(v) if v.abs() <= 2.0))
    }

    pub fn ends(&self) -> [f32; 3] {
        [self.thick[0], self.wide(0.5), self.thick[self.thick.len() - 1]]
    }

    pub fn wide(&self, u: f32) -> f32 {
        let last = self.thick.len() - 1;
        let x = u.clamp(0.0, 1.0) * last as f32;
        let k = (x as usize).min(last.saturating_sub(1));
        self.thick[k] + (self.thick[(k + 1).min(last)] - self.thick[k]) * (x - k as f32)
    }

    pub fn starts(&self, pts: &[V3]) -> Option<V3> {
        let d = sub(smooth(pts)[1], pts[0]);
        (dot(d, d) > 1e-12).then(|| norm(d))
    }

    pub fn line(&self, pts: &[V3], way: V3, t: f64, held: bool) -> Vec<(V3, V3, f32, V3)> {
        let (base, whole) = even(&smooth(pts));
        let start = ways(&base, [0.0, 1.0, 0.0]);
        let square = |d: V3| {
            let c = cross(d, way);
            norm(if dot(c, c) > 1e-6 { c } else { cross(d, if d[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }) })
        };
        let first = square(start[0]);
        let mut line = base;
        if self.wave.is_some() || self.curl.is_some() {
            let tau = std::f32::consts::TAU;
            let curl = self.curl.as_ref().map_or(0.0, |c| c.at(t));
            let (far, many, pace) = self.wave.as_ref().map_or((0.0, 1.0, 0.0), |(n, pace)| (n[0].at(t), n[1].at(t), f64::from(*pace)));
            let lean = (tau * many.abs().max(0.25) * far / whole.max(1e-6)).atan();
            let run = (t * pace).rem_euclid(1.0) as f32;
            let step = whole / ROWS as f32;
            let mut side = first;
            let mut out = vec![line[0]];
            for i in 0..ROWS {
                if i > 0 {
                    side = carried(side, (line[i - 1], start[i - 1]), (line[i], start[i]));
                }
                let u = (i as f32 + 0.5) / ROWS as f32;
                let grown = if held { (u * std::f32::consts::PI).sin() } else { u };
                let (a, b) = ((tau * (many * u - run)).cos(), (tau * (many * u * 0.7 - run) + 1.1).cos());
                let roll = tau * curl * ((u - 0.25).max(0.0) / 0.75).powi(2);
                let (s, c) = (lean * grown * a + roll).sin_cos();
                let up = cross(side, start[i]);
                let d = add(mul(start[i], c), mul(up, s));
                let (s, c) = (lean * grown * b * 0.35).sin_cos();
                out.push(add(out[i], mul(add(mul(d, c), mul(side, s)), step)));
            }
            if held {
                let off = sub(line[ROWS], out[ROWS]);
                out.iter_mut().enumerate().for_each(|(i, p)| *p = add(*p, mul(off, i as f32 / ROWS as f32)));
            }
            line = out;
        }
        let steps = ways(&line, start[0]);
        let along = |i: usize| {
            let w = add(steps[i.saturating_sub(1)], steps[i.min(ROWS - 1)]);
            if dot(w, w) > 1e-8 { norm(w) } else { steps[i.min(ROWS - 1)] }
        };
        let mut side = first;
        let w = along(0);
        side = sub(side, mul(w, dot(side, w)));
        side = if dot(side, side) > 1e-6 { norm(side) } else { square(w) };
        (0..=ROWS).map(|i| {
            if i > 0 {
                side = carried(side, (line[i - 1], along(i - 1)), (line[i], along(i)));
            }
            (line[i], along(i), self.wide(i as f32 / ROWS as f32), side)
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(line: &[(V3, V3, f32, V3)]) -> f32 {
        line.windows(2).map(|w| { let d = sub(w[1].0, w[0].0); dot(d, d).sqrt() }).sum()
    }

    fn whole(line: &[(V3, V3, f32, V3)]) {
        for (k, w) in line.windows(2).enumerate() {
            assert!(dot(w[0].3, w[1].3) > 0.7, "the skin twists at {k}: {:?} {:?}", w[0].3, w[1].3);
        }
        for (p, w, r, side) in line {
            assert!(p.iter().chain(w).chain(side).all(|v| v.is_finite()) && *r > 0.0);
            assert!((dot(*w, *w) - 1.0).abs() < 1e-3 && (dot(*side, *side) - 1.0).abs() < 1e-3 && dot(*w, *side).abs() < 1e-3);
        }
    }

    const UP: V3 = [0.0, 1.0, 0.0];

    #[test]
    fn a_strand_goes_through_all_its_points_and_gets_thinner() {
        let s = Strand::read(vec![], "0.4 0.3 0.1", None, None, false).unwrap();
        let pts = [[0.0, 0.0, 0.0], [1.0, 0.6, 0.0], [1.4, 0.2, 0.9], [0.4, 0.1, 1.5]];
        let line = s.line(&pts, UP, 0.0, false);
        whole(&line);
        for p in pts {
            assert!(line.iter().any(|q| { let d = sub(q.0, p); dot(d, d).sqrt() < 0.03 }), "{p:?}");
        }
        assert!([(0, 0.2), (ROWS / 2, 0.15), (ROWS, 0.05)].iter().all(|(k, r)| (line[*k].2 - r).abs() < 1e-5));
    }

    #[test]
    fn a_wave_runs_to_the_free_end_and_the_strand_keeps_its_length() {
        let s = Strand::read(vec![], "0.2 0.04", Some("0.15 1.5 0.5"), None, false).unwrap();
        let pts = [[0.0; 3], [2.0, 0.0, 0.0]];
        let mut last: Option<V3> = None;
        let mut swing = [0.0f32; 2];
        for k in 0..60 {
            let line = s.line(&pts, UP, k as f64 / 30.0, false);
            whole(&line);
            assert!((long(&line) - 2.0).abs() < 1e-3, "{}", long(&line));
            assert!(line[0].0 == [0.0; 3]);
            swing = [swing[0].max(line[ROWS / 4].0[1].abs()), swing[1].max(line[ROWS].0[1].abs())];
            if let Some(p) = last {
                let d = sub(line[ROWS].0, p);
                assert!(dot(d, d).sqrt() < 0.08, "the end jumps at {k}");
            }
            last = Some(line[ROWS].0);
        }
        assert!(swing[0] < swing[1] && swing[1] > 0.08 && swing[1] < 0.45, "{swing:?}");
        let (a, b) = (s.line(&pts, UP, 0.0, false), s.line(&pts, UP, 2.0, false));
        assert!(a.iter().zip(&b).all(|(a, b)| a.0 == b.0), "after one run it is the first picture again");
    }

    #[test]
    fn a_held_end_stays_where_it_is_held_while_the_wave_runs() {
        let s = Strand::read(vec![], "0.1", Some("0.1 2 1"), None, true).unwrap();
        for k in 0..30 {
            let line = s.line(&[[0.0; 3], [0.5, 0.4, 0.2], [1.6, 0.1, 0.0]], UP, k as f64 / 30.0, true);
            whole(&line);
            let d = sub(line[ROWS].0, [1.6, 0.1, 0.0]);
            assert!(dot(d, d).sqrt() < 1e-4);
        }
    }

    #[test]
    fn a_curl_rolls_the_free_end_to_the_side_it_is_told_and_opens_again() {
        let at = |curl: &str, way: V3| {
            let line = Strand::read(vec![], "0.1", None, Some(curl), false).unwrap().line(&[[0.0; 3], [2.0, 0.0, 0.0]], way, 0.0, false);
            whole(&line);
            assert!((long(&line) - 2.0).abs() < 1e-3);
            line
        };
        let (up, down, open) = (at("0.5", UP), at("0.5", [0.0, -1.0, 0.0]), at("0", UP));
        assert!(up[ROWS].0[1] > 0.3 && down[ROWS].0[1] < -0.3 && open[ROWS].0[1].abs() < 1e-4);
        assert!(up[ROWS].1[0] < -0.9, "half a turn looks back: {:?}", up[ROWS].1);
        assert!(up[ROWS / 5].0[1].abs() < 1e-4, "the root stays");
        whole(&at("2.5", UP));
    }

    #[test]
    fn a_strand_on_one_point_or_straight_along_its_side_is_still_whole() {
        let s = Strand::read(vec![], "0.2 0.1", Some("0.1 1 1"), Some("0.5"), false).unwrap();
        for pts in [vec![[0.0; 3]; 2], vec![[0.0; 3]; 4], vec![[0.0; 3], UP], vec![[0.0; 3], UP, [0.0, 2.0, 0.0], [0.0, 0.5, 0.0]], vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 1.0]]] {
            for (p, w, _, side) in s.line(&pts, UP, 0.7, false) {
                assert!(p.iter().chain(&w).chain(&side).all(|v| v.is_finite()), "{pts:?}");
            }
        }
    }

    #[test]
    fn a_strand_says_what_is_wrong() {
        for (size, wave, curl, held, say) in [
            ("0.2 x", None, None, false, "one to eight"),
            ("0.2", Some("0.1 2"), None, false, "how many run along it each second"),
            ("0.2", Some("0.1"), None, false, "how many run along it each second"),
            ("0.2", None, Some("0.5"), true, "held by a thing"),
        ] {
            let text = Strand::read(vec![], size, wave, curl, held).err().unwrap();
            assert!(text.contains(say), "{text}");
        }
    }
}
