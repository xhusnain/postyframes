use super::fur::{Fur, Seat};
use super::*;
use crate::scenery::Dice;
use std::sync::OnceLock;

const STRANDS: f32 = 8000.0;
const MOST: f32 = 14_000.0;
const GUIDES: usize = 150;
const PARTS: usize = 18;
const SHADES: [f32; 5] = [0.5, 0.78, 1.0, 1.2, 1.42];
const PAST: usize = 36;
pub(super) const SHAPES: [&str; 4] = ["sphere", "capsule", "body", "lathe"];

struct Strand {
    root: V3,
    nor: V3,
    long: f32,
    lift: f32,
    phase: f32,
    guide: usize,
}

struct Made {
    skin: Mesh,
    strands: Vec<Strand>,
    guides: Vec<Strand>,
    tri: Vec<[u32; 3]>,
    tri_mat: Vec<u16>,
}

pub(super) struct Mane {
    pub long: f32,
    pub part: f32,
    mid: V3,
    half: V3,
    wide: f32,
    px: f32,
    pub small: Option<(f32, f64)>,
    made: OnceLock<Made>,
}

struct Skull {
    mid: V3,
    axes: [V3; 3],
}

impl Skull {
    fn seen(&self, p: V3) -> V3 {
        let d = sub(p, self.mid);
        self.axes.map(|a| dot(d, a) / dot(a, a).max(1e-12))
    }

    fn outside(&self, p: V3, lift: f32) -> V3 {
        let q = self.seen(p);
        let far = dot(q, q).sqrt();
        if far >= 1.0 + lift || far < 1e-6 {
            return p;
        }
        let k = (1.0 + lift) / far - 1.0;
        (0..3).fold(p, |p, i| add(p, mul(self.axes[i], q[i] * k)))
    }

    fn out(&self, p: V3) -> V3 {
        let q = self.seen(p);
        norm((0..3).fold([0.0; 3], |n, i| add(n, mul(self.axes[i], q[i] / dot(self.axes[i], self.axes[i]).max(1e-12)))))
    }
}

fn blend(a: V3, b: V3, k: f32) -> V3 {
    add(a, mul(sub(b, a), k))
}

fn long(v: V3) -> f32 {
    dot(v, v).sqrt()
}

impl Mane {
    pub fn new(long: f32, part: f32, lo: V3, hi: V3) -> Mane {
        Mane { long, part, mid: mul(add(lo, hi), 0.5), half: mul(sub(hi, lo), 0.5).map(|v| v.max(1e-4)), wide: 0.0, px: 0.0, small: None, made: OnceLock::new() }
    }

    pub fn round(&self) -> f32 {
        self.half.iter().sum::<f32>() / 3.0
    }

    fn count(thick: f32) -> f32 {
        (STRANDS * thick * thick).clamp(500.0, MOST)
    }

    pub fn weight(&self, thick: f32) -> usize {
        Mane::count(thick) as usize * (PARTS + 1) * 2 * 40
    }

    pub fn fit(&mut self, thick: f32, near: Option<(f32, f32, f64)>) -> f32 {
        self.made = OnceLock::new();
        let plain = self.round() * 0.0085 / thick.max(0.5).sqrt();
        self.px = near.map_or(0.0, |n| n.0);
        self.wide = near.map_or(plain, |n| plain.max(0.6 / n.0));
        self.small = near.filter(|n| self.round() * n.0 < 45.0).map(|n| (self.round() * 2.0 * n.0, n.2));
        near.map_or(1.0, |n| (self.wide * n.0 / 2.0).clamp(0.3, 1.0))
    }

    fn scalp(n: V3) -> bool {
        n[1] > if n[2] < -0.3 { -0.55 } else { -0.2 }
    }

    fn fall(&self, s: &Strand, fur: &Fur, seat: &Seat, skull: &Skull, size: f32, swing: V3, out: &mut [V3; PARTS + 1]) {
        let root = seat.place(s.root);
        let n = seat.way(s.nor);
        let side = if s.root[0] < self.part { -1.0 } else { 1.0 };
        let step = self.long * s.long * size / PARTS as f32;
        let turned = |v: V3| sub(seat.place(add(self.mid, v)), skull.mid);
        let balls: Vec<(V3, f32)> = fur.bare.iter().map(|b| (seat.place([b[0], b[1], b[2]]), b[3] * size)).collect();
        let want = |p: V3| {
            let q = skull.seen(p);
            let far = long(q).max(1e-6);
            let (top, front) = (smooth(0.2, 0.95, q[1] / far), smooth(-0.1, 0.75, q[2] / far));
            let on = (1.0 - smooth(1.2, 1.7, far)) * smooth(-0.6, 0.0, q[1]);
            let comb = norm(turned(add(fur.lie, [side * (1.3 * top + 1.5 * front), 0.0, -0.25 * top - 1.5 * front])));
            let mut way = norm(blend([0.0, -1.0, 0.0], comb, on));
            for (c, r) in &balls {
                let d = sub(p, *c);
                let near = 1.0 - smooth(1.0, 1.35, long(d) / r);
                let d = norm(d);
                way = add(way, mul(d, (0.3 - dot(way, d)).max(0.0) * near));
            }
            let up = skull.out(p);
            let close = 1.0 - smooth(1.0 + s.lift, 1.12 + s.lift, far);
            norm(add(way, mul(up, (0.02 - dot(way, up)).max(0.0) * close)))
        };
        out[0] = skull.outside(root, s.lift * 0.15);
        let mut way = norm(add(want(out[0]), mul(n, 0.25)));
        for k in 1..=PARTS {
            let u = k as f32 / PARTS as f32;
            way = norm(blend(way, want(out[k - 1]), 0.5));
            let across = norm(cross(n, way));
            let mut p = add(out[k - 1], mul(way, step));
            p = add(p, mul(across, wave(u * 7.0 + s.phase) * step * 0.09 * u));
            p = add(p, mul(swing, u * u * 2.0 / PARTS as f32));
            out[k] = skull.outside(p, s.lift * smooth(0.0, 0.25, u));
        }
        for _ in 0..2 {
            let was = *out;
            for k in 1..PARTS {
                out[k] = add(mul(was[k], 0.5), mul(add(was[k - 1], was[k + 1]), 0.25));
            }
        }
        for (k, p) in out.iter_mut().enumerate().skip(1) {
            *p = skull.outside(*p, s.lift * smooth(0.0, 0.25, k as f32 / PARTS as f32));
        }
    }

    fn skull(&self, seat: &Seat) -> (Skull, f32) {
        let mid = seat.place(self.mid);
        let axes = [0, 1, 2].map(|i| sub(seat.place(add(self.mid, [0, 1, 2].map(|k| if k == i { self.half[i] } else { 0.0 }))), mid));
        let size = seat.p.iter().map(|a| long(*a)).sum::<f32>() / 3.0;
        (Skull { mid, axes }, size)
    }

    fn locks(&self, fur: &Fur, made: (&[Strand], &[Strand]), seat: &Seat, behind: &Seat, mut each: impl FnMut(usize, &Strand, &[V3; PARTS + 1], &Skull)) {
        let (skull, size) = self.skull(seat);
        let swing = |s: &Strand| {
            let q = add(s.root, [0.0, -self.long * 0.7, 0.0]);
            let d = sub(behind.place(q), seat.place(q));
            let most = self.long * size * 0.35;
            if long(d) > most { mul(norm(d), most) } else { d }
        };
        let guides: Vec<[V3; PARTS + 1]> = made.1.iter().map(|s| {
            let mut out = [[0.0; 3]; PARTS + 1];
            self.fall(s, fur, seat, &skull, size, swing(s), &mut out);
            out
        }).collect();
        for (i, s) in made.0.iter().enumerate() {
            let mut out = [[0.0; 3]; PARTS + 1];
            self.fall(s, fur, seat, &skull, size, swing(s), &mut out);
            if let Some(g) = guides.get(s.guide) {
                let off = sub(out[0], g[0]);
                for k in 1..=PARTS {
                    let u = k as f32 / PARTS as f32;
                    let drawn = blend(out[k], add(g[k], mul(off, 1.0 - 0.6 * u)), 0.55 * smooth(0.1, 0.9, u));
                    out[k] = skull.outside(drawn, s.lift * smooth(0.0, 0.3, u));
                }
            }
            each(i, s, &out, &skull);
        }
    }

    fn make(&self, fur: &Fur, from: &Mesh, thick: f32, seed: u32) -> Made {
        let mut skin = fur.cut(from, 0.06, 7);
        let under = fur.first as u16;
        let grows: Vec<bool> = skin.tri.iter().zip(&skin.tri_mat).map(|(t, m)| *m == under && Mane::scalp(norm(t.iter().fold([0.0; 3], |a, k| add(a, skin.nor[*k as usize]))))).collect();
        for (t, m) in skin.tri.iter().zip(&mut skin.tri_mat) {
            let n = norm(t.iter().fold([0.0; 3], |a, k| add(a, skin.nor[*k as usize])));
            let close = t.iter().any(|k| fur::hidden(&fur.bare, skin.pos[*k as usize]) < self.round() * 0.1);
            if *m == under && (!Mane::scalp(n) || close) {
                *m = 0;
            }
        }
        let area: Vec<f32> = skin.tri.iter().zip(&grows).map(|(t, g)| if *g { fur::area(&skin, t) } else { 0.0 }).collect();
        let whole = area.iter().sum::<f32>().max(1e-9);
        let count = Mane::count(thick);
        let mut dice = Dice(seed ^ 0x2545_f491);
        let (mut due, mut strands) = (dice.next(), vec![]);
        for (t, a) in skin.tri.iter().zip(&area) {
            let t = t.map(|k| k as usize);
            due += a / whole * count;
            while due >= 1.0 {
                due -= 1.0;
                let (mut u, mut v) = (dice.next(), dice.next());
                if u + v > 1.0 {
                    (u, v) = (1.0 - u, 1.0 - v);
                }
                let mix = |p: &[V3]| add(add(mul(p[t[0]], 1.0 - u - v), mul(p[t[1]], u)), mul(p[t[2]], v));
                let root = mix(&skin.pos);
                let [r0, r1, r2] = [0; 3].map(|_| dice.next());
                if fur::hidden(&fur.bare, root) <= self.round() * 0.12 * r2 * r2 {
                    continue;
                }
                let nor = norm(mix(&skin.nor));
                let above = (std::f32::consts::FRAC_PI_2 - nor[1].clamp(-1.0, 1.0).acos()) * self.round();
                let hem = ((self.long + above) / self.long).max(0.3);
                strands.push(Strand { root, nor, long: hem * (1.0 - 0.2 * r0 * r0), lift: 0.015 + 0.13 * r1, phase: r2 * 6.28, guide: 0 });
            }
        }
        let every = (strands.len() / GUIDES).max(1);
        let guides: Vec<Strand> = strands.iter().step_by(every).map(|s| Strand { lift: 0.03 + 0.08 * s.phase / 6.28, guide: usize::MAX, ..*s }).collect();
        for s in &mut strands {
            let off = |g: &Strand| { let d = sub(g.root, s.root); dot(d, d) };
            let side = |g: &Strand| (g.root[0] < self.part) == (s.root[0] < self.part);
            s.guide = (0..guides.len()).filter(|k| side(&guides[*k])).min_by(|a, b| off(&guides[*a]).total_cmp(&off(&guides[*b]))).unwrap_or(usize::MAX);
        }
        let rest = Seat { p: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], n: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] };
        let (mut tri, mut tri_mat) = (skin.tri.clone(), skin.tri_mat.clone());
        let first = skin.pos.len() as u32;
        let tones = fur.tones.len();
        self.locks(fur, (&strands, &guides), &rest, &rest, |i, s, p, skull| {
            let g = guides.get(s.guide).map_or(s.root, |g| g.root);
            let patch = 2.0 / self.round();
            let tone = (noise(g.map(|v| v * patch + seed as f32 % 89.0)) * 0.5 + 0.5 + (s.phase / 6.28 - 0.5) * 0.75).clamp(0.0, 0.999);
            let tone = (tone * tones as f32) as usize;
            let deep = 1 + (s.lift > 0.05) as usize + (s.lift > 0.115) as usize;
            let shine = noise(g.map(|v| v * patch * 1.7 + 11.0)) * 0.22;
            for k in 0..PARTS {
                let high = skull.out(p[k])[1] + shine;
                let near = long(skull.seen(p[k])) < 1.35;
                let band = if near { smooth(0.34, 0.56, high) * (1.0 - smooth(0.62, 0.86, high)) } else { 0.0 };
                let shade = if k == 0 { deep - 1 } else { (deep + (band > 0.25 + s.phase / 25.0) as usize + (band > 0.6 + s.phase / 16.0) as usize).min(4) };
                let mat = (fur.first + 1 + tone * SHADES.len() + shade) as u16;
                let a = first + (i * (PARTS + 1) * 2 + k * 2) as u32;
                tri.extend([[a, a + 1, a + 2], [a + 1, a + 3, a + 2]]);
                tri_mat.extend([mat, mat]);
            }
        });
        Made { skin, strands, guides, tri, tri_mat }
    }

    pub fn colours(fur: &Fur, mats: &mut [Mat], tell: f32) {
        let mean = mul(fur.tones.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / fur.tones.len() as f32);
        let k = |v: f32| 1.0 + (v - 1.0) * tell;
        let tones = fur.tones.iter().flat_map(|t| SHADES.map(|s| add(mul(blend(mean, *t, tell), k(s)), [(k(s) - 1.0).max(0.0) * 0.035; 3])));
        for (m, c) in mats[fur.first..].iter_mut().zip(std::iter::once(mul(mean, 0.55)).chain(tones)) {
            m.color = c.map(|v| v.min(1.0));
            m.rough = 2.0;
        }
    }

    pub fn hang(&self, fur: &Fur, from: &Mesh, thick: f32, seed: u32, seat: &Seat, behind: &Seat) -> (Mesh, Vec<V3>, Vec<V3>) {
        let made = self.made.get_or_init(|| self.make(fur, from, thick, seed));
        let count = made.skin.pos.len() + made.strands.len() * (PARTS + 1) * 2;
        let (mut pos, mut nor) = (Vec::with_capacity(count), Vec::with_capacity(count));
        pos.extend(made.skin.pos.iter().map(|p| seat.place(*p)));
        nor.extend(made.skin.nor.iter().map(|n| seat.way(*n)));
        let size = self.skull(seat).1;
        self.locks(fur, (&made.strands, &made.guides), seat, behind, |_, s, p, skull| {
            for k in 0..=PARTS {
                let u = k as f32 / PARTS as f32;
                let along = norm(sub(p[(k + 1).min(PARTS)], p[k.saturating_sub(1)]));
                let out = skull.out(p[k]);
                let side = norm(cross(along, out));
                let half = self.wide * size * (1.0 - 0.8 * u * u * u) * (0.35 + 0.65 * smooth(0.0, 0.12, u));
                let lean = add(add(out, mul(side, wave(s.phase * 3.0) * 0.22)), [0.0, 0.12, 0.0]);
                let n = norm(sub(lean, mul(along, dot(lean, along))));
                let (a, b) = (wave(s.phase * 5.0) * 1.3, norm(cross(side, along)));
                let flat = add(mul(side, half * 1.15 * wave(a + std::f32::consts::FRAC_PI_2)), mul(b, half * 1.15 * wave(a)));
                pos.extend([sub(p[k], flat), add(p[k], flat)]);
                nor.extend([n, n]);
            }
        });
        let mesh = Mesh { pos: pos.clone(), nor: vec![], uv: vec![], tri: made.tri.clone(), mats: vec![], tri_mat: made.tri_mat.clone() };
        (mesh, pos, nor)
    }
}

impl World {
    pub(super) fn swung(&self, who: usize, t: f64, past: &[(f64, Vec<([V3; 3], Spin)>)]) -> Seat {
        let (swings, damp) = (11.0_f64, 0.32_f64);
        let fast = swings * (1.0 - damp * damp).sqrt();
        let mut sum = Seat { p: [[0.0; 3]; 3], n: [[0.0; 3]; 3], at: [0.0; 3] };
        let mut all = 0.0;
        for (back, at) in past {
            let w = ((-damp * swings * back).exp() * (fast * back).sin()) as f32;
            let s = self.seated(who, (t - back).max(0.0), at);
            sum.p = [0, 1, 2].map(|i| add(sum.p[i], mul(s.p[i], w)));
            sum.at = add(sum.at, mul(s.at, w));
            all += w;
        }
        sum.p = sum.p.map(|v| mul(v, 1.0 / all));
        sum.at = mul(sum.at, 1.0 / all);
        sum
    }

    pub(super) fn past(&self, t: f64) -> Vec<(f64, Vec<([V3; 3], Spin)>)> {
        (1..=PAST).map(|k| { let back = k as f64 / 40.0; (back, self.poses((t - back).max(0.0))) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(inside: &str) -> Result<World, String> {
        let closed: String = inside.split_inclusive("/>").map(|x| x.strip_suffix("/>").map_or(x.to_string(), |y| format!("{y}></{}>", y.rsplit('<').next().and_then(|z| z.split_whitespace().next()).unwrap_or("")))).collect();
        let page = scraper::Html::parse_fragment(&format!(r##"<world camera="0 1 4" look="0 0.5 0" light="day">{closed}</world>"##));
        let w = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        read(w, Path::new("."), 2.0, (320, 320, 10.0), &[])
    }

    const HEAD: &str = r##"<mesh shape="sphere" size="0.8 0.9 0.8" pos="0 1 0" color="#e8b89a" hair="0.7" tones="#4a2c1a #6b4226" bare="0 -0.08 0.42 0.34"/>"##;

    fn drawn(w: &World, t: f64) -> Vec<V3> {
        let all = w.placed(t, &w.fades(t));
        all.moved.iter().find(|m| m.own.is_some()).unwrap().p.clone()
    }

    #[test]
    fn hair_hangs_outside_the_head_and_leaves_the_face_free() {
        let w = world(HEAD).unwrap();
        let p = drawn(&w, 0.0);
        let strands = &p[p.len() - 4000 * (PARTS + 1) * 2..];
        assert!(p.iter().flatten().all(|v| v.is_finite()));
        let inside = strands.iter().filter(|p| { let q = [p[0] / 0.4, (p[1] - 1.0) / 0.45, p[2] / 0.4]; dot(q, q) < 0.94 }).count();
        assert!(inside * 100 < strands.len(), "{inside}");
        let face = strands.iter().filter(|p| long(sub(**p, [0.0, 0.92, 0.42])) < 0.28).count();
        assert!(face * 200 < strands.len(), "{face}");
        assert!(strands.iter().any(|p| p[1] < 0.6));
    }

    #[test]
    fn hair_swings_after_the_head_and_rests_again() {
        let moving = HEAD.replace("pos=\"0 1 0\"", "pos=\"{clamp(t - 0.5, 0, 0.3) * 3} 1 0\"");
        let (w, still) = (world(&moving).unwrap(), world(HEAD).unwrap());
        let apart = |t: f64, moved: f32| {
            let (a, b) = (drawn(&w, t), drawn(&still, t));
            a.iter().zip(&b).map(|(a, b)| long(sub(sub(*a, [moved, 0.0, 0.0]), *b))).fold(0.0, f32::max)
        };
        assert!(apart(0.4, 0.0) < 1e-3, "{}", apart(0.4, 0.0));
        assert!(apart(0.75, 0.75) > 0.03, "{}", apart(0.75, 0.75));
        assert!(apart(1.95, 0.9) < 0.02, "{}", apart(1.95, 0.9));
    }

    #[test]
    fn hair_that_can_t_look_right_is_refused_or_told() {
        assert!(world(&HEAD.replace("sphere", "box")).err().unwrap().contains("round head"));
        assert!(world(&HEAD.replace("hair=", "fur=\"0.02\" hair=")).err().unwrap().contains("not both"));
        assert!(world(&HEAD.replace("hair=\"0.7\"", "hair=\"-1\"")).is_err());
        let w = world(&HEAD.replace("bare=\"0 -0.08 0.42 0.34\"", "")).unwrap();
        assert!(w.manes()[0].1 && !w.manes()[0].2);
        assert!(world(&HEAD.replace("hair=\"0.7\"", "hair=\"0.1\"")).unwrap().manes()[0].2);
    }
}
