use super::{add, cross, mul, noise, norm, smooth, sub, Mat, Mesh, V3};
use std::f32::consts::{FRAC_PI_2, TAU};

const CORD: usize = 10;
const THREAD: usize = 6;

struct Cover {
    half: V3,
    least: f32,
    seed: f32,
}

impl Cover {
    fn rim(&self, turn: f32) -> [f32; 2] {
        let (s, c) = turn.sin_cos();
        let waist = 1.0 - 0.045 * (2.0 * turn).cos().powi(2);
        let k = (c.abs().powi(6) + s.abs().powi(6)).powf(-1.0 / 6.0) * waist;
        [c * k * self.half[0], s * k * self.half[2]]
    }

    fn seam(&self, [x, z]: [f32; 2]) -> f32 {
        let k = 1.3 / self.least;
        (noise([x * k, 8.3 + self.seed, z * k]) * 0.07 - 0.12) * self.half[1]
    }

    fn at(&self, turn: f32, r: f32, up: f32) -> V3 {
        let rim = self.rim(turn);
        let (seam, high) = (self.seam(rim), self.half[1]);
        let [x, z] = rim.map(|v| v * r);
        if r >= 1.0 {
            return [x, seam, z];
        }
        let k = 6.5 / self.least;
        let pull = noise([rim[0] * k, 1.7 + self.seed, rim[1] * k]) + 0.6 * noise([rim[0] * k * 2.1, 5.1 + self.seed, rim[1] * k * 2.1]);
        let bell = |mid: f32, wide: f32| (-((r - mid) / wide).powi(2)).exp();
        let fold = pull * (bell(0.86, 0.1) * (1.0 - r.powi(12)) + 0.35 * bell(0.6, 0.16)) * high;
        let belly = (1.0 - r.powf(3.4)).max(0.0).powf(0.55);
        let y = if up > 0.0 {
            let soft = noise([x / self.least * 1.1 + 3.3, 2.0 + self.seed, z / self.least * 1.1 + 6.1]);
            seam + (high - seam) * belly * (1.0 + soft * 0.05 - 0.07 * bell(0.0, 0.5)) + fold * 0.08
        } else {
            (seam - (high * 1.7 + seam) * belly + fold * 0.04).max(-high)
        };
        [x, y, z]
    }
}

fn tube(pos: &mut Vec<V3>, tri: &mut Vec<[u32; 3]>, rings: &[(V3, V3, V3)], sides: usize, closed: bool) {
    let b = pos.len() as u32;
    for (mid, a, c) in rings {
        pos.extend((0..sides).map(|i| {
            let (s, k) = (i as f32 / sides as f32 * TAU).sin_cos();
            add(*mid, add(mul(*a, k), mul(*c, s)))
        }));
    }
    let (n, k) = (rings.len() as u32, sides as u32);
    for j in 0..if closed { n } else { n - 1 } {
        for i in 0..k {
            let (p, q) = (b + j * k + i, b + j * k + (i + 1) % k);
            let (u, v) = (b + (j + 1) % n * k + i, b + (j + 1) % n * k + (i + 1) % k);
            tri.extend([[p, q, v], [p, v, u]]);
        }
    }
}

pub(super) fn cushion(size: V3, detail: usize, seed: f32, sewn: bool) -> Mesh {
    let half = size.map(|v| v / 2.0);
    let cover = Cover { half, least: half[0].min(half[2]), seed: seed * 3.17 };
    let (around, rows) = ((detail * 4).clamp(48, 512), (detail / 2).clamp(8, 64));
    let angle = |j: usize| (j % around) as f32 / around as f32 * TAU;
    let (mut pos, mut tri): (Vec<V3>, Vec<[u32; 3]>) = (vec![], vec![]);
    for up in [1.0f32, -1.0] {
        let b = pos.len() as u32;
        pos.push(cover.at(0.0, 0.0, up));
        for i in 1..=rows {
            let r = if i == rows { 1.0 } else { (i as f32 / rows as f32 * FRAC_PI_2).sin() };
            pos.extend((0..around).map(|j| cover.at(angle(j), r, up)));
        }
        let at = |i: usize, j: usize| if i == 0 { b } else { b + 1 + ((i - 1) * around + j % around) as u32 };
        for (i, j) in (0..rows).flat_map(|i| (0..around).map(move |j| (i, j))) {
            let [p, q, u, v] = [at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1)];
            let two = if i == 0 { vec![[p, v, u]] } else { vec![[p, q, v], [p, v, u]] };
            tri.extend(two.into_iter().map(|[a, c, d]| if up > 0.0 { [a, c, d] } else { [a, d, c] }));
        }
    }
    let thick = 0.03 * cover.least;
    let flat = |turn: f32| {
        let p = cover.rim(turn);
        [p[0], cover.seam(p), p[1]]
    };
    let cord: Vec<(V3, V3, V3)> = (0..around).map(|j| {
        let (p, a, c) = (flat(angle(j)), flat(angle(j + around - 1)), flat(angle(j + 1)));
        let along = norm(sub(c, a));
        let out = norm([along[2], 0.0, -along[0]]);
        (add(p, mul(out, thick * 0.35)), mul(out, thick), [0.0, thick, 0.0])
    }).collect();
    tube(&mut pos, &mut tri, &cord, CORD, true);
    let cloth = tri.len();
    if sewn {
        let fine = 720usize;
        let line: Vec<V3> = (0..=fine).map(|k| cover.at(k as f32 / fine as f32 * TAU, 0.9, 1.0)).collect();
        let mut run = vec![0.0f32];
        for w in line.windows(2) {
            let d = sub(w[1], w[0]);
            run.push(run[run.len() - 1] + (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
        }
        let whole = run[fine];
        let count = (whole / (0.06 * cover.least)).round().max(8.0) as usize;
        let step = whole / count as f32;
        let yarn = 0.0075 * cover.least;
        for k in 0..count {
            let dice = |z: f32| noise([k as f32 * 7.31 + 0.37, z, seed * 1.9 + 0.5]);
            let (mid, long) = ((k as f32 + 0.5 + dice(1.0) * 0.12) * step, step * (0.31 + dice(2.0) * 0.07));
            let (r, lean) = (0.9 + dice(3.0) * 0.007, dice(4.0) * 0.008);
            let rings: Vec<(V3, V3, V3)> = [-1.0f32, -0.72, 0.0, 0.72, 1.0].iter().map(|s| {
                let far = (mid + s * long).rem_euclid(whole);
                let i = run.partition_point(|v| *v <= far).clamp(1, fine);
                let turn = (i as f32 - 1.0 + (far - run[i - 1]) / (run[i] - run[i - 1]).max(1e-9)) / fine as f32 * TAU;
                let own = |t: f32, r: f32| cover.at(t, r, 1.0);
                let p = own(turn, r + lean * s);
                let along = norm(sub(own(turn + 0.01, r), own(turn - 0.01, r)));
                let out = norm(sub(own(turn, r + 0.01), own(turn, r - 0.01)));
                let up = norm(cross(out, along));
                let up = if up[1] < 0.0 { mul(up, -1.0) } else { up };
                let side = cross(along, up);
                let full = 1.0 - smooth(0.6, 1.1, s.abs()) * 0.7;
                (add(p, mul(up, yarn * (1.0 - 1.7 * s * s))), mul(side, yarn * 1.25 * full), mul(up, yarn * full))
            }).collect();
            tube(&mut pos, &mut tri, &rings, THREAD, false);
        }
    }
    let mut nor = vec![[0.0f32; 3]; pos.len()];
    for t in &tri {
        let [a, b, c] = t.map(|i| pos[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        t.iter().for_each(|i| nor[*i as usize] = add(nor[*i as usize], n));
    }
    let uv = pos.iter().map(|p| [p[0] / size[0].max(1e-6) + 0.5, p[2] / size[2].max(1e-6) + 0.5]).collect();
    let tri_mat = (0..tri.len()).map(|k| (k >= cloth) as u16).collect();
    Mesh { nor: nor.into_iter().map(norm).collect(), pos, uv, tri, mats: vec![Mat::plain([0.8; 3]); 1 + sewn as usize], tri_mat }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::dot;

    #[test]
    fn a_cushion_has_a_belly_a_seam_and_uneven_stitches_and_faces_outwards() {
        let size = [1.8, 0.6, 1.4];
        let m = cushion(size, 48, 1.0, true);
        for c in 0..3 {
            let (lo, hi) = m.pos.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[c]), b.max(p[c])));
            assert!(hi - lo > size[c] * 0.95 && hi - lo < size[c] * 1.06, "{c}: {lo} {hi}");
        }
        assert!(m.pos.iter().filter(|p| (p[1] + 0.3).abs() < 1e-5).count() > 500, "it lies flat on the floor");
        let c = Cover { half: [0.9, 0.3, 0.7], least: 0.7, seed: 3.17 };
        let high = |r: f32| (0..64).map(|j| c.at(j as f32 / 64.0 * TAU, r, 1.0)[1]).sum::<f32>() / 64.0;
        assert!(high(0.5) > high(0.9) + 0.08 && high(0.9) > high(1.0) + 0.08 && high(0.0) < high(0.4), "{} {} {} {}", high(0.0), high(0.5), high(0.9), high(1.0));
        let away = |from: usize, to: usize| {
            let (mut good, mut all) = (0.0f32, 0.0f32);
            for t in &m.tri[from..to] {
                let [a, b, c] = t.map(|i| m.pos[i as usize]);
                let n = cross(sub(b, a), sub(c, a));
                let area = dot(n, n).sqrt();
                let mid = mul(add(add(a, b), c), 1.0 / 3.0);
                all += area;
                good += if dot(n, [mid[0], mid[1] * 4.0, mid[2]]) > 0.0 { area } else { 0.0 };
            }
            good / all
        };
        let panels = 2 * (192 + 23 * 192 * 2);
        assert!(away(0, panels) > 0.97, "{}", away(0, panels));
        let cords = 192 * CORD;
        let cord = &m.tri[panels..panels + cords * 2];
        assert!(cord.iter().filter(|t| {
            let [a, b, c] = t.map(|i| m.pos[i as usize]);
            dot(cross(sub(b, a), sub(c, a)), m.nor[t[0] as usize]) > 0.0
        }).count() == cord.len());
        let most = cord.iter().map(|t| t.map(|i| m.pos[i as usize])).max_by(|a, b| a[0][0].total_cmp(&b[0][0])).unwrap();
        assert!(cross(sub(most[1], most[0]), sub(most[2], most[0]))[0] > 0.0, "the cord faces inwards");
        let each = (5 - 1) * THREAD * 2;
        let threads = m.tri[panels + cords * 2..].chunks(each).map(|t| {
            let (a, b) = (m.pos[t[0][0] as usize], m.pos[t[each - 1][1] as usize]);
            let d = sub(b, a);
            dot(d, d).sqrt()
        }).collect::<Vec<f32>>();
        let mean = threads.iter().sum::<f32>() / threads.len() as f32;
        let uneven = (threads.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / threads.len() as f32).sqrt() / mean;
        assert!(threads.len() > 60 && uneven > 0.03 && uneven < 0.3, "{} stitches, {uneven}", threads.len());
        assert!(m.tri_mat.iter().filter(|k| **k == 1).count() == threads.len() * each);
        assert!(cushion(size, 48, 1.0, false).mats.len() == 1 && cushion(size, 48, 2.0, true).pos != m.pos);
        assert!(m.nor.iter().all(|n| (dot(*n, *n) - 1.0).abs() < 1e-3) && m.pos.iter().flatten().all(|v| v.is_finite()));
    }
}
