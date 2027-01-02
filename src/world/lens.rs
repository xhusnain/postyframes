use super::{V3, World, dot, sub};

#[derive(Clone, Copy)]
pub struct Focus {
    pub far: f32,
    pub wide: f32,
}

impl World {
    pub(super) fn focused(&self, t: f64, eye: V3, focus: V3, fwd: V3, h: usize) -> Option<Focus> {
        if self.blur <= 0.0 {
            return None;
        }
        let mid = dot(sub(focus, eye), fwd).max(0.05);
        let reach = |k: usize| {
            let s = &self.shots[k];
            let at = ((t - s.from).max(0.0) * super::SHOT_RATE).round() as usize;
            s.sets.iter().filter_map(|key| key.get(at.min(key.len().saturating_sub(1)))).flatten().map(|p| dot(sub(*p, eye), fwd)).fold(mid, f32::max)
        };
        let far = match self.shots.iter().rposition(|s| t >= s.at).or((!self.shots.is_empty()).then_some(0)) {
            None => mid * 1.35,
            Some(k) => {
                let (s, now) = (&self.shots[k], reach(k));
                if k > 0 && s.time > 0.0 && t < s.at + s.time { reach(k - 1).max(now) + (now - reach(k - 1).max(now)) * super::smooth(0.0, 1.0, ((t - s.at) / s.time) as f32) } else { now }
            }
        };
        Some(Focus { far: far + mid * 0.12, wide: self.blur * h as f32 * 0.011 })
    }
}

fn near(row: &mut [f32], by: &[f32], back: bool) {
    let n = row.len();
    if by.len() == n {
        for (a, b) in row.iter_mut().zip(by) {
            *a = a.min(b + 1.0);
        }
        for (a, b) in row[1..].iter_mut().zip(by) {
            *a = a.min(b + 1.414);
        }
        for (a, b) in row.iter_mut().zip(&by[1..]) {
            *a = a.min(b + 1.414);
        }
    }
    let mut last = f32::MAX;
    let mut step = |a: &mut f32| {
        last = a.min(last + 1.0);
        *a = last;
    };
    if back { row.iter_mut().rev().for_each(&mut step) } else { row.iter_mut().for_each(&mut step) }
}

pub fn rims(deep: &[f32], clear: &[[f32; 2]], w: usize, f: &Focus) -> Vec<f32> {
    let mut out = deep.to_vec();
    let glass = |c: &[f32; 2]| c[1] > 0.08;
    let rows: Vec<Option<(usize, usize)>> = clear.chunks_exact(w).map(|r| r.iter().position(glass).map(|a| (a, r.iter().rposition(glass).unwrap_or(a)))).collect();
    let (Some(top), Some(low)) = (rows.iter().position(Option::is_some), rows.iter().rposition(Option::is_some)) else { return out };
    let (x0, x1) = rows.iter().flatten().fold((w, 0), |a, r| (a.0.min(r.0), a.1.max(r.1)));
    let room = f.wide * 1.6;
    let more = room.ceil().max(0.0) as usize + 2;
    let (left, right) = (x0.saturating_sub(more), (x1 + more + 1).min(w));
    let (first, last) = (top.saturating_sub(more), (low + more + 1).min(rows.len()));
    let wide = right - left;
    let mut away: Vec<f32> = (first..last).flat_map(|y| {
        let at = y * w + left..y * w + right;
        deep[at.clone()].iter().zip(&clear[at]).map(|(d, c)| if c[1] <= 0.0 && f.far * d < 0.9 { 0.0 } else { room })
    }).collect();
    for y in 0..last - first {
        let (up, row) = away.split_at_mut(y * wide);
        near(&mut row[..wide], &up[up.len().saturating_sub(wide)..], false);
    }
    for y in (0..last - first).rev() {
        let (row, down) = away.split_at_mut((y + 1) * wide);
        near(&mut row[y * wide..], &down[..wide.min(down.len())], true);
    }
    for y in top..=low {
        let Some((a, b)) = rows[y] else { continue };
        let at = y * w + a..=y * w + b;
        let far = &away[(y - first) * wide + a - left..];
        for ((d, c), away) in out[at.clone()].iter_mut().zip(&clear[at]).zip(far) {
            if glass(c) {
                let rim = super::smooth(0.08, 0.3, c[1]) * (1.0 - super::smooth(0.4, 1.0, away / room));
                *d += (c[0] - *d).max(0.0) * rim.max(super::smooth(0.3, 0.6, c[1]));
            }
        }
    }
    out
}

fn boxes(px: &mut Vec<[f32; 4]>, w: usize, h: usize, r: usize) {
    let mut to = vec![[0.0f32; 4]; w * h];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &px[y * w..(y + 1) * w];
        let mut sum = [0.0f32; 4];
        (0..=2 * r).for_each(|i| (0..4).for_each(|c| sum[c] += row[i.saturating_sub(r).min(w - 1)][c]));
        for x in 0..w {
            to[y * w + x] = sum.map(|v| v * k);
            let (a, b) = (row[(x + r + 1).min(w - 1)], row[x.saturating_sub(r)]);
            (0..4).for_each(|c| sum[c] += a[c] - b[c]);
        }
    }
    let mut sums = vec![[0.0f32; 4]; w];
    for i in 0..=2 * r {
        let y = i.saturating_sub(r).min(h - 1);
        sums.iter_mut().zip(&to[y * w..(y + 1) * w]).for_each(|(s, v)| (0..4).for_each(|c| s[c] += v[c]));
    }
    for y in 0..h {
        let (a, b) = ((y + r + 1).min(h - 1) * w, y.saturating_sub(r) * w);
        for x in 0..w {
            px[y * w + x] = sums[x].map(|v| v * k);
            (0..4).for_each(|c| sums[x][c] += to[a + x][c] - to[b + x][c]);
        }
    }
}

pub fn soften(out: &mut [u8], near: &[f32], w: usize, h: usize, f: &Focus) {
    const STEP: usize = 4;
    let (sw, sh) = (w.div_ceil(STEP), h.div_ceil(STEP));
    let circle = |z: f32| (1.0 - f.far * z).clamp(0.0, 1.0);
    let mut small = vec![[0.0f32; 4]; sw * sh];
    let mut any = false;
    for (y, (line, row)) in near.chunks_exact(w).zip(out.chunks_exact(w * 4)).enumerate() {
        let to = &mut small[y / STEP * sw..(y / STEP + 1) * sw];
        for ((s, zs), ps) in to.iter_mut().zip(line.chunks(STEP)).zip(row.chunks(STEP * 4)) {
            for (z, p) in zs.iter().zip(ps.as_chunks::<4>().0) {
                let k = circle(*z);
                let k = if k > 0.02 && p[3] == 255 { (k * 4.0).min(1.0) } else { 0.0 };
                any |= k > 0.0;
                let p = [p[0] as f32, p[1] as f32, p[2] as f32, 1.0];
                (0..4).for_each(|c| s[c] += p[c] * k);
            }
        }
    }
    if !any {
        return;
    }
    let mut soft = small;
    let r = (f.wide / STEP as f32 / 1.6).round().max(1.0) as usize;
    boxes(&mut soft, sw, sh, r);
    let mut wide = soft.clone();
    boxes(&mut wide, sw, sh, r + r / 2);
    let across: Vec<(usize, usize, f32)> = (0..w).map(|x| {
        let gx = ((x as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, (sw as f32 - 1.001).max(0.0));
        (gx as usize, (gx as usize + 1).min(sw - 1), gx.fract())
    }).collect();
    let spread = |from: &[[f32; 4]], to: &mut Vec<[f32; 4]>| {
        to.clear();
        to.extend(across.iter().map(|(i, i2, u)| {
            let (a, b) = (&from[*i], &from[*i2]);
            [0, 1, 2, 3].map(|n| a[n] * (1.0 - u) + b[n] * u)
        }));
    };
    let mut held: [(usize, [Vec<[f32; 4]>; 2]); 2] = std::array::from_fn(|_| (usize::MAX, [vec![], vec![]]));
    for y in 0..h {
        let line = &near[y * w..(y + 1) * w];
        if line.iter().all(|z| circle(*z) <= 0.02) {
            continue;
        }
        let gy = ((y as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, (sh as f32 - 1.001).max(0.0));
        let (j, v) = (gy as usize, gy.fract());
        let j2 = (j + 1).min(sh - 1);
        if held[0].0 != j {
            held.swap(0, 1);
        }
        for (h, j) in held.iter_mut().zip([j, j2]) {
            if h.0 != j {
                h.0 = j;
                spread(&soft[j * sw..(j + 1) * sw], &mut h.1[0]);
                spread(&wide[j * sw..(j + 1) * sw], &mut h.1[1]);
            }
        }
        let [(_, [soft_up, wide_up]), (_, [soft_low, wide_low])] = &held;
        let ups = soft_up.iter().zip(wide_up).zip(soft_low.iter().zip(wide_low));
        for ((z, p), ((a, b), (c, d))) in line.iter().zip(out[y * w * 4..(y + 1) * w * 4].as_chunks_mut::<4>().0).zip(ups) {
            let k = circle(*z);
            if k <= 0.02 || p[3] != 255 {
                continue;
            }
            let far = ((k - 0.35) / 0.4).clamp(0.0, 1.0);
            let mix = [0, 1, 2, 3].map(|n| {
                let (a, b) = (a[n] * (1.0 - v) + c[n] * v, b[n] * (1.0 - v) + d[n] * v);
                a + (b - a) * far
            });
            if mix[3] <= 1e-3 {
                continue;
            }
            let share = (k / 0.3).min(1.0);
            (0..3).for_each(|c| p[c] = (p[c] as f32 + (mix[c] / mix[3] - p[c] as f32) * share + 0.5) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rim_of_clear_glass_is_sharp_and_what_lies_behind_its_middle_stays_soft() {
        let (w, h) = (200, 100);
        let deep = vec![0.1f32; w * h];
        let clear: Vec<[f32; 2]> = (0..w * h).map(|i| if (40..160).contains(&(i % w)) { [0.5, 0.25] } else { [0.0; 2] }).collect();
        let f = Focus { far: 2.2, wide: 12.0 };
        let out = rims(&deep, &clear, w, &f);
        let row = 50 * w;
        assert!(f.far * out[row + 40] > 0.9 && f.far * out[row + 159] > 0.9, "{} {}", out[row + 40], out[row + 159]);
        assert_eq!((out[row + 39], out[row + 100], out[row + 160]), (0.1, 0.1, 0.1));
        assert_eq!(rims(&deep, &vec![[0.0; 2]; w * h], w, &f), deep);
    }

    fn point_by_point(out: &mut [u8], near: &[f32], w: usize, h: usize, f: &Focus) {
        const STEP: usize = 4;
        let (sw, sh) = (w.div_ceil(STEP), h.div_ceil(STEP));
        let circle = |z: f32| (1.0 - f.far * z).clamp(0.0, 1.0);
        let mut small = vec![[0.0f32; 4]; sw * sh];
        let mut any = false;
        for y in 0..h {
            for x in 0..w {
                let k = circle(near[y * w + x]);
                let p = &out[(y * w + x) * 4..(y * w + x) * 4 + 4];
                if k > 0.02 && p[3] == 255 {
                    any = true;
                    let k = (k * 4.0).min(1.0);
                    let s = &mut small[y / STEP * sw + x / STEP];
                    (0..3).for_each(|c| s[c] += p[c] as f32 * k);
                    s[3] += k;
                }
            }
        }
        if !any {
            return;
        }
        let mut soft = small;
        let r = (f.wide / STEP as f32 / 1.6).round().max(1.0) as usize;
        boxes(&mut soft, sw, sh, r);
        let mut wide = soft.clone();
        boxes(&mut wide, sw, sh, r + r / 2);
        for y in 0..h {
            let gy = ((y as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, sh as f32 - 1.001);
            let (j, v) = (gy as usize, gy.fract());
            for x in 0..w {
                let k = circle(near[y * w + x]);
                let o = (y * w + x) * 4;
                if k <= 0.02 || out[o + 3] != 255 {
                    continue;
                }
                let gx = ((x as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, sw as f32 - 1.001);
                let (i, u) = (gx as usize, gx.fract());
                let (i2, j2) = ((i + 1).min(sw - 1), (j + 1).min(sh - 1));
                let pick = |from: &[[f32; 4]]| -> [f32; 4] {
                    let (a, b, c, d) = (&from[j * sw + i], &from[j * sw + i2], &from[j2 * sw + i], &from[j2 * sw + i2]);
                    [0, 1, 2, 3].map(|n| (a[n] * (1.0 - u) + b[n] * u) * (1.0 - v) + (c[n] * (1.0 - u) + d[n] * u) * v)
                };
                let (a, b) = (pick(&soft), pick(&wide));
                let far = ((k - 0.35) / 0.4).clamp(0.0, 1.0);
                let mix = [0, 1, 2, 3].map(|n| a[n] + (b[n] - a[n]) * far);
                if mix[3] <= 1e-3 {
                    continue;
                }
                let share = (k / 0.3).min(1.0);
                (0..3).for_each(|c| out[o + c] = (out[o + c] as f32 + (mix[c] / mix[3] - out[o + c] as f32) * share + 0.5) as u8);
            }
        }
    }

    #[test]
    fn the_blur_behind_a_thing_is_the_same_bit_for_bit_as_point_by_point() {
        let mut seed = 5u32;
        let mut dice = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 8
        };
        for (w, h, wide) in [(5, 6, 3.0), (9, 7, 4.0), (161, 90, 12.0), (200, 117, 30.0), (64, 5, 7.0)] {
            for kind in 0..3 {
                let f = Focus { far: 2.2, wide };
                let near: Vec<f32> = (0..w * h).map(|i| match kind {
                    0 => dice() as f32 / 16777216.0,
                    1 => if i / w < h / 2 { 0.05 } else { 0.9 },
                    _ => (i % w) as f32 / w as f32 * 0.5,
                }).collect();
                let start: Vec<u8> = (0..w * h * 4).map(|i| if i % 4 == 3 { if dice() % 9 == 0 { 120 } else { 255 } } else { dice() as u8 }).collect();
                let (mut fast, mut slow) = (start.clone(), start);
                soften(&mut fast, &near, w, h, &f);
                point_by_point(&mut slow, &near, w, h, &f);
                assert!(fast == slow, "{w}x{h} kind {kind}");
            }
        }
        soften(&mut [9, 9, 9, 255], &[0.0], 1, 1, &Focus { far: 2.2, wide: 3.0 });
    }

    fn rims_everywhere(deep: &[f32], clear: &[[f32; 2]], w: usize, f: &Focus) -> Vec<f32> {
        let room = f.wide * 1.6;
        let mut away: Vec<f32> = deep.iter().zip(clear).map(|(d, c)| if c[1] <= 0.0 && f.far * d < 0.9 { 0.0 } else { room }).collect();
        let near = |away: &mut [f32], i: usize, from: [(bool, usize, f32); 4]| {
            if away[i] > 0.0 {
                away[i] = from.iter().filter(|n| n.0).fold(away[i], |a, n| a.min(away[n.1] + n.2));
            }
        };
        let all = deep.len();
        for i in 0..all {
            let (x, up) = (i % w, i >= w);
            near(&mut away, i, [(x > 0, i.wrapping_sub(1), 1.0), (up, i.wrapping_sub(w), 1.0), (up && x > 0, i.wrapping_sub(w + 1), 1.414), (up && x + 1 < w, i.wrapping_sub(w - 1), 1.414)]);
        }
        for i in (0..all).rev() {
            let (x, low) = (i % w, i + w < all);
            near(&mut away, i, [(x + 1 < w, i + 1, 1.0), (low, i + w, 1.0), (low && x + 1 < w, i + w + 1, 1.414), (low && x > 0, i + w - 1, 1.414)]);
        }
        let smooth = super::super::smooth;
        deep.iter().zip(clear).zip(&away).map(|((d, c), away)| {
            let rim = smooth(0.08, 0.3, c[1]) * (1.0 - smooth(0.4, 1.0, away / room));
            d + (c[0] - d).max(0.0) * rim.max(smooth(0.3, 0.6, c[1]))
        }).collect()
    }

    #[test]
    fn the_rims_of_glass_are_the_same_bit_for_bit_as_when_every_point_is_asked() {
        let mut seed = 5u32;
        let mut dice = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.0
        };
        for (w, h, wide) in [(200, 100, 12.0), (37, 90, 3.3), (1, 9, 4.0), (9, 1, 4.0), (2, 2, 30.0), (333, 77, 20.0)] {
            for kind in 0..4 {
                let deep: Vec<f32> = (0..w * h).map(|i| if kind == 0 { 0.1 + 0.6 * (i / w) as f32 / h as f32 } else { dice() }).collect();
                let clear: Vec<[f32; 2]> = (0..w * h).map(|i| match kind {
                    0 if i % w * 4 > w && i % w * 2 < w && i / w * 3 > h && i / w * 2 < h => [0.6, 0.25],
                    1 if dice() < 0.3 => [dice(), dice()],
                    2 if i % w > w / 2 => [dice(), dice() * 0.2],
                    3 => [0.5, 0.25],
                    _ => [0.0; 2],
                }).collect();
                let f = Focus { far: 2.2, wide };
                let (fast, slow) = (rims(&deep, &clear, w, &f), rims_everywhere(&deep, &clear, w, &f));
                assert!(fast.iter().zip(&slow).all(|(a, b)| a.to_bits() == b.to_bits()), "{w}x{h} kind {kind}");
            }
        }
    }
}
