use super::{V3, World, dot, sub};

const STEP: f64 = 1.0 / 30.0;

pub struct Brakes {
    pub stops: Vec<f64>,
    pub jumps: Vec<f64>,
}

fn stops(v: &[f32]) -> Vec<usize> {
    let most = |r: &[f32]| r.iter().copied().fold(0.0, f32::max);
    let mut out: Vec<usize> = vec![];
    for i in 5..v.len().saturating_sub(5) {
        let (before, after) = (most(&v[i.saturating_sub(20)..i]), most(&v[i + 1..(i + 21).min(v.len())]));
        let lowest = v[i - 5..i + 6].iter().all(|x| *x >= v[i]);
        if lowest && before.min(after) > 0.25 && v[i] < before.min(after) * 0.25 && out.last().is_none_or(|l| i - l > 10) {
            out.push(i);
        }
    }
    out
}

fn jumps(v: &[f32]) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    for i in 2..v.len().saturating_sub(3) {
        let gone = (v[i] + v[i + 1]) * STEP as f32;
        let round = [v[i - 2], v[i - 1], v[i + 2], v[i + 3]].into_iter().fold(0.0, f32::max) * STEP as f32;
        if gone > 0.25 && gone > round * 6.0 && out.last().is_none_or(|l| i - l > 3) {
            out.push(if v[i] > v[i + 1] { i } else { i + 1 });
        }
    }
    out
}

impl World {
    pub fn brakes(&self, long: f64) -> Option<Brakes> {
        if !self.shots.is_empty() {
            return None;
        }
        let all: Vec<(V3, V3, f32)> = (0..=(long / STEP) as usize).map(|i| {
            let v = self.view(i as f64 * STEP, 100, 100);
            let d = sub(v.focus, v.eye);
            (v.eye, v.fwd, dot(d, d).sqrt().max(0.1))
        }).collect();
        let far = |a: V3, b: V3| { let d = sub(a, b); dot(d, d).sqrt() };
        let v: Vec<f32> = all.windows(2).map(|p| (far(p[0].0, p[1].0) / p[0].2 + far(p[0].1, p[1].1)) / STEP as f32).collect();
        let cut = jumps(&v);
        let mut calm = v.clone();
        for i in &cut {
            for k in i.saturating_sub(1)..(i + 2).min(v.len()) {
                calm[k] = v[i.saturating_sub(2)].min(v[(i + 2).min(v.len() - 1)]);
            }
        }
        let when = |l: Vec<usize>, half: f64| l.into_iter().map(|i| (i as f64 + half) * STEP).collect();
        Some(Brakes { stops: when(stops(&calm), 0.5), jumps: when(cut, 1.0) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_that_brakes_or_jumps_is_told_from_one_that_runs_through() {
        let soft = |t: f64| (std::f64::consts::PI * t).sin().abs() as f32;
        let hops: Vec<f32> = (0..120).map(|i| soft(i as f64 / 30.0)).collect();
        assert_eq!(stops(&hops), [30, 60, 90]);
        assert!(stops(&vec![0.6; 120]).is_empty() && jumps(&hops).is_empty());
        let wide: Vec<f32> = (0..120).map(|i| 0.5 + 0.2 * soft(i as f64 / 30.0)).collect();
        assert!(stops(&wide).is_empty());
        let mut cut = vec![0.4f32; 120];
        cut[50] = 20.0;
        assert_eq!(jumps(&cut), [50]);
        (cut[50], cut[51]) = (9.0, 11.0);
        assert_eq!(jumps(&cut), [51]);
        let whip: Vec<f32> = (0..60).map(|i| if (20..32).contains(&i) { 9.0 } else { 0.3 }).collect();
        assert!(jumps(&whip).is_empty());
    }
}
