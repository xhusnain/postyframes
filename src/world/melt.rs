use super::{V3, add, cross, dot, mul, norm, sub};
use std::collections::HashMap;

const FAR: f32 = 6.0;
const MOST: usize = 6_000_000;

#[derive(Clone, Copy, Debug)]
pub struct Bone {
    pub from: V3,
    pub to: V3,
    pub thick: [f32; 2],
    pub of: usize,
}

#[derive(Default)]
pub struct Skin {
    pub pos: Vec<V3>,
    pub nor: Vec<V3>,
    pub tri: Vec<[u32; 3]>,
    pub of: Vec<usize>,
}

struct Field {
    lo: V3,
    cell: f32,
    n: [usize; 3],
    far: Vec<f32>,
    of: Vec<u16>,
}

impl Bone {
    fn away(&self, p: V3) -> f32 {
        let (way, here) = (sub(self.to, self.from), sub(p, self.from));
        let [a, b] = self.thick;
        let long = dot(way, way);
        if long <= (a - b) * (a - b) + 1e-12 {
            let ends = [(self.from, a), (self.to, b)].map(|(c, r)| dot(sub(p, c), sub(p, c)).sqrt() - r);
            return ends[0].min(ends[1]);
        }
        let along = dot(here, way) / long;
        let side = (dot(here, here) - along * along * long).max(0.0).sqrt();
        let lean = (a - b) / (long - (a - b) * (a - b)).sqrt();
        let k = (along - side * lean / long.sqrt()).clamp(0.0, 1.0);
        let on = add(self.from, mul(way, k));
        dot(sub(p, on), sub(p, on)).sqrt() - (a + (b - a) * k)
    }

    fn room(&self, more: f32) -> (V3, V3) {
        let [a, b] = self.thick;
        ([0, 1, 2].map(|i| (self.from[i] - a).min(self.to[i] - b) - more), [0, 1, 2].map(|i| (self.from[i] + a).max(self.to[i] + b) + more))
    }
}

impl Field {
    fn new(bones: &[Bone], soft: f32, cell: f32) -> Option<Field> {
        let edge = cell * 2.5 + soft;
        let (lo, hi) = bones.iter().map(|b| b.room(edge)).reduce(|a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))))?;
        let long = [0, 1, 2].map(|i| (hi[i] - lo[i]) as f64);
        let cell = cell.max((long.iter().product::<f64>() / MOST as f64).cbrt() as f32);
        let lo = lo.map(|v| (v / cell).floor() * cell);
        let n = [0, 1, 2].map(|i| ((hi[i] - lo[i]) / cell).ceil() as usize + 2);
        let all = n[0] * n[1] * n[2];
        let mut f = Field { lo, cell, n, far: vec![0.0; all], of: vec![0; all] };
        let mut near = vec![f32::MAX; all];
        let reach = soft * FAR + cell * 2.5;
        let mut kinds: Vec<usize> = bones.iter().map(|b| b.of).collect();
        kinds.sort_unstable();
        kinds.dedup();
        let mut own = vec![f32::MAX; all];
        for kind in kinds {
            let mut touched = vec![];
            for b in bones.iter().filter(|b| b.of == kind) {
                let (from, to) = f.span(b.room(reach));
                for z in from[2]..to[2] {
                    for y in from[1]..to[1] {
                        for x in from[0]..to[0] {
                            let (k, d) = (f.at(x, y, z), b.away(f.place(x, y, z)));
                            if d < reach {
                                if own[k] == f32::MAX {
                                    touched.push(k as u32);
                                }
                                own[k] = own[k].min(d);
                            }
                        }
                    }
                }
            }
            for k in touched {
                let k = k as usize;
                let d = own[k];
                own[k] = f32::MAX;
                if d < near[k] {
                    (near[k], f.of[k]) = (d, kind as u16);
                }
                f.far[k] += if soft > 0.0 { (-(d / soft).max(-60.0)).exp() } else { 0.0 };
            }
        }
        for (v, near) in f.far.iter_mut().zip(&near) {
            *v = if *near == f32::MAX { reach } else if soft > 0.0 && *near > -50.0 * soft { -soft * v.ln() } else { *near };
        }
        Some(f)
    }

    fn span(&self, (lo, hi): (V3, V3)) -> ([usize; 3], [usize; 3]) {
        ([0, 1, 2].map(|i| ((lo[i] - self.lo[i]) / self.cell).floor().max(0.0) as usize), [0, 1, 2].map(|i| (((hi[i] - self.lo[i]) / self.cell).ceil().max(0.0) as usize + 1).min(self.n[i])))
    }

    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }

    fn place(&self, x: usize, y: usize, z: usize) -> V3 {
        [x, y, z].iter().zip(self.lo).map(|(k, lo)| lo + *k as f32 * self.cell).collect::<Vec<_>>().try_into().unwrap()
    }

    fn slope(&self, p: [usize; 3]) -> V3 {
        [0, 1, 2].map(|i| {
            let (mut a, mut b) = (p, p);
            a[i] = p[i].saturating_sub(1);
            b[i] = (p[i] + 1).min(self.n[i] - 1);
            (self.far[self.at(b[0], b[1], b[2])] - self.far[self.at(a[0], a[1], a[2])]) / (b[i] - a[i]).max(1) as f32
        })
    }
}

pub fn skin(bones: &[Bone], soft: f32, cell: f32) -> Skin {
    let mut out = Skin::default();
    let Some(f) = Field::new(bones, soft, cell) else { return out };
    let mut made: HashMap<usize, u32> = HashMap::new();
    let corner = |c: usize| [c & 1, c >> 1 & 1, c >> 2];
    for z in 0..f.n[2] - 1 {
        for y in 0..f.n[1] - 1 {
            for x in 0..f.n[0] - 1 {
                let v: [f32; 8] = std::array::from_fn(|c| f.far[f.at(x + (c & 1), y + (c >> 1 & 1), z + (c >> 2))]);
                let inside = v.iter().filter(|d| **d < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut many) = ([0.0; 3], 0.0);
                for a in 0..8 {
                    for bit in [1, 2, 4] {
                        let b = a | bit;
                        if b != a && (v[a] < 0.0) != (v[b] < 0.0) {
                            let k = v[a] / (v[a] - v[b]);
                            let (p, q) = (corner(a).map(|c| c as f32), corner(b).map(|c| c as f32));
                            sum = add(sum, add(p, mul(sub(q, p), k)));
                            many += 1.0;
                        }
                    }
                }
                let on = mul(sum, 1.0 / many);
                let mut lean = [0.0; 3];
                for c in 0..8 {
                    let p = corner(c);
                    let w: f32 = (0..3).map(|i| if p[i] == 1 { on[i] } else { 1.0 - on[i] }).product();
                    lean = add(lean, mul(f.slope([x + p[0], y + p[1], z + p[2]]), w));
                }
                let near = (0..8).min_by(|a, b| v[*a].total_cmp(&v[*b])).map(corner).unwrap();
                made.insert(f.at(x, y, z), out.pos.len() as u32);
                out.pos.push(add(f.place(x, y, z), mul(on, f.cell)));
                out.nor.push(norm(lean));
                out.of.push(f.of[f.at(x + near[0], y + near[1], z + near[2])] as usize);
            }
        }
    }
    for z in 1..f.n[2] - 1 {
        for y in 1..f.n[1] - 1 {
            for x in 1..f.n[0] - 1 {
                let here = f.far[f.at(x, y, z)] < 0.0;
                for (next, round) in [
                    ([x + 1, y, z], [[x, y - 1, z - 1], [x, y, z - 1], [x, y, z], [x, y - 1, z]]),
                    ([x, y + 1, z], [[x - 1, y, z - 1], [x - 1, y, z], [x, y, z], [x, y, z - 1]]),
                    ([x, y, z + 1], [[x - 1, y - 1, z], [x, y - 1, z], [x, y, z], [x - 1, y, z]]),
                ] {
                    if here == (f.far[f.at(next[0], next[1], next[2])] < 0.0) {
                        continue;
                    }
                    let Some(mut q) = round.iter().map(|c| made.get(&f.at(c[0], c[1], c[2])).copied()).collect::<Option<Vec<u32>>>() else { continue };
                    if !here {
                        q.reverse();
                    }
                    let side = |a: usize, b: usize| {
                        let d = sub(out.pos[q[a] as usize], out.pos[q[b] as usize]);
                        dot(d, d)
                    };
                    out.tri.extend(if side(0, 2) <= side(1, 3) { [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] } else { [[q[1], q[2], q[3]], [q[1], q[3], q[0]]] });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(at: V3, r: f32, of: usize) -> Bone {
        Bone { from: at, to: at, thick: [r, r], of }
    }

    fn lumps(s: &Skin) -> usize {
        let mut up: Vec<usize> = (0..s.pos.len()).collect();
        fn root(up: &mut [usize], mut k: usize) -> usize {
            while up[k] != k {
                up[k] = up[up[k]];
                k = up[k];
            }
            k
        }
        for t in &s.tri {
            for k in 1..3 {
                let (a, b) = (root(&mut up, t[0] as usize), root(&mut up, t[k] as usize));
                up[a] = b;
            }
        }
        (0..up.len()).filter(|k| up[*k] == *k).count()
    }

    fn whole(s: &Skin) {
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &s.tri {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
        }
        assert!(!s.tri.is_empty() && edges.values().all(|n| *n == 0), "the skin has a hole");
        let mut wrong = 0;
        for t in &s.tri {
            let p = t.map(|k| s.pos[k as usize]);
            let face = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let lean = t.iter().fold([0.0; 3], |a, k| add(a, s.nor[*k as usize]));
            wrong += (dot(face, lean) < 0.0) as usize;
        }
        assert!(wrong * 200 <= s.tri.len(), "{wrong} of {} triangles look inwards", s.tri.len());
    }

    #[test]
    fn a_ball_alone_keeps_its_size_and_looks_outwards() {
        for soft in [0.0, 0.1, 0.3] {
            let s = skin(&[ball([0.3, 1.0, -2.0], 0.5, 0)], soft, 0.05);
            whole(&s);
            for (p, n) in s.pos.iter().zip(&s.nor) {
                let out = sub(*p, [0.3, 1.0, -2.0]);
                assert!((dot(out, out).sqrt() - 0.5).abs() < 0.006, "{}", dot(out, out).sqrt());
                assert!(dot(norm(out), *n) > 0.99, "{}", dot(norm(out), *n));
            }
        }
    }

    #[test]
    fn the_way_to_a_bone_is_the_shortest_to_any_ball_along_it() {
        for thick in [[0.6, 0.2], [0.2, 0.6], [0.3, 0.3], [0.9, 0.1]] {
            let b = Bone { from: [0.1, 0.2, 0.0], to: [1.0, 0.9, 0.4], thick, of: 0 };
            for i in 0..400 {
                let p = [(i * 37 % 101) as f32 / 40.0 - 0.8, (i * 53 % 103) as f32 / 40.0 - 0.8, (i * 71 % 107) as f32 / 50.0 - 1.0];
                let tried = (0..=4000).map(|k| k as f32 / 4000.0).map(|k| {
                    let d = sub(p, add(b.from, mul(sub(b.to, b.from), k)));
                    dot(d, d).sqrt() - (thick[0] + (thick[1] - thick[0]) * k)
                });
                let best = tried.fold(f32::MAX, f32::min);
                assert!((b.away(p) - best).abs() < 0.001, "{thick:?} {p:?}: {} and {best}", b.away(p));
            }
        }
    }

    #[test]
    fn two_balls_that_come_near_become_one_skin_and_part_again() {
        let pair = |far: f32, soft: f32| skin(&[ball([-far / 2.0, 0.0, 0.0], 0.5, 0), ball([far / 2.0, 0.0, 0.0], 0.5, 1)], soft, 0.05);
        for (far, soft, want) in [(1.15, 0.2, 1), (1.15, 0.0, 2), (2.5, 0.2, 2), (0.8, 0.1, 1)] {
            let s = pair(far, soft);
            whole(&s);
            assert_eq!(lumps(&s), want, "{far} {soft}");
            assert!(s.of.contains(&0) && s.of.contains(&1));
            assert!(s.pos.iter().zip(&s.of).all(|(p, k)| p[0].abs() < 0.06 || (p[0] > 0.0) == (*k == 1)));
        }
    }

    #[test]
    fn a_strand_of_many_pieces_is_as_thick_as_it_is_told_with_no_bead_in_it() {
        let spot = |k: f32| [k * 2.0, (k * 3.0).sin() * 0.3, 0.0];
        let wide = |k: f32| 0.2 - 0.12 * k;
        let bones: Vec<Bone> = (0..24).map(|i| (i as f32 / 24.0, (i + 1) as f32 / 24.0)).map(|(a, b)| Bone { from: spot(a), to: spot(b), thick: [wide(a), wide(b)], of: 3 }).collect();
        let s = skin(&bones, 0.15, 0.025);
        whole(&s);
        assert_eq!(lumps(&s), 1);
        let off = s.pos.iter().map(|p| bones.iter().map(|b| b.away(*p)).fold(f32::MAX, f32::min).abs()).fold(0.0, f32::max);
        assert!(off < 0.012, "{off}");
    }

    #[test]
    fn a_body_with_eight_arms_is_one_closed_skin_at_every_moment() {
        for t in 0..6 {
            let mut bones = vec![ball([0.0, 1.0, 0.0], 0.6, 0)];
            for arm in 0..8 {
                let turn = arm as f32 * std::f32::consts::TAU / 8.0;
                let spot = |k: f32| {
                    let far = 0.3 + 1.6 * k;
                    [turn.cos() * far, 0.7 - 0.6 * k + 0.25 * (k * 5.0 + t as f32 * 0.7 + arm as f32).sin() * k, turn.sin() * far]
                };
                bones.extend((0..14).map(|i| (i as f32 / 14.0, (i + 1) as f32 / 14.0)).map(|(a, b)| Bone { from: spot(a), to: spot(b), thick: [0.22 - 0.18 * a, 0.22 - 0.18 * b], of: arm + 1 }));
            }
            let clock = std::time::Instant::now();
            let s = skin(&bones, 0.08, 0.035);
            eprintln!("{} triangles in {:?}", s.tri.len(), clock.elapsed());
            whole(&s);
            assert_eq!(lumps(&s), 1);
        }
    }
}
