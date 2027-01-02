use super::{V3, add, dot, mul, norm, sub};

const FAR: f32 = 6.0;
const MOST: usize = 6_000_000;
const SWELL: f32 = 0.7;
const WIDE: usize = 16;
const LEAF: usize = 2;
const PULLS: usize = 3;

#[derive(Clone, Copy, Debug)]
pub struct Bone {
    pub from: V3,
    pub to: V3,
    pub thick: [f32; 2],
    pub of: usize,
    pub mark: u16,
    pub along: [V3; 2],
    pub round: Option<[V3; 3]>,
}

#[derive(Default)]
pub struct Skin {
    pub pos: Vec<V3>,
    pub nor: Vec<V3>,
    pub tri: Vec<[u32; 3]>,
    pub of: Vec<usize>,
    pub mark: Vec<u16>,
}

struct Field {
    lo: V3,
    cell: f32,
    n: [usize; 3],
    far: Vec<f32>,
    edge: Vec<([usize; 3], usize, usize)>,
    kept: Vec<Ready>,
}

#[derive(Clone, Copy)]
struct Ready {
    bone: Bone,
    way: V3,
    short: f32,
    lean: f32,
    ball: bool,
}

struct Spot {
    far: f32,
    lean: V3,
    of: usize,
    mark: u16,
}

impl Ready {
    fn new(bone: &Bone) -> Ready {
        let ([a, b], way) = (bone.thick, sub(bone.to, bone.from));
        let (long, less) = (dot(way, way), (a - b) * (a - b));
        let ball = long <= less + 1e-12;
        let bone = if ball && b > a { Bone { from: bone.to, thick: [b, a], ..*bone } } else { *bone };
        Ready { bone, way, short: 1.0 / long.max(1e-12), lean: if ball { 0.0 } else { (a - b) / ((long - less) * long).sqrt() }, ball }
    }

    fn on(&self, p: V3) -> (V3, f32, f32) {
        let [a, b] = self.bone.thick;
        if self.ball {
            return (self.bone.from, a, 0.0);
        }
        let here = sub(p, self.bone.from);
        let along = dot(here, self.way);
        let side = (dot(here, here) - along * along * self.short).max(0.0).sqrt();
        let k = (along * self.short - side * self.lean).clamp(0.0, 1.0);
        (add(self.bone.from, mul(self.way, k)), a + (b - a) * k, k)
    }

    fn egg(&self, p: V3, axes: &[V3; 3]) -> (f32, V3) {
        let d = sub(p, self.bone.from);
        let long = axes.map(|a| dot(a, a));
        let on = [0, 1, 2].map(|i| dot(d, axes[i]) / long[i]);
        let way = (0..3).fold([0.0; 3], |s, i| add(s, mul(axes[i], on[i] / long[i])));
        let (far, lean) = (dot(on, on).sqrt(), dot(way, way).sqrt());
        let least = long[0].min(long[1]).min(long[2]).sqrt();
        if lean < 1e-6 { (-least, [0.0, 1.0, 0.0]) } else { ((far * (far - 1.0) / lean).max(-least), mul(way, 1.0 / lean)) }
    }

    fn away(&self, p: V3) -> f32 {
        if let Some(axes) = &self.bone.round {
            return self.egg(p, axes).0;
        }
        let (on, r, _) = self.on(p);
        let d = sub(p, on);
        dot(d, d).sqrt() - r
    }

    fn lean(&self, p: V3) -> V3 {
        match &self.bone.round {
            Some(axes) => self.egg(p, axes).1,
            None => {
                let (on, _, k) = self.on(p);
                let n = norm(sub(p, on));
                let [a, b] = self.bone.along;
                let way = add(mul(a, 1.0 - k), mul(b, k));
                let long = dot(way, way).sqrt();
                if self.ball || long < 1e-4 {
                    return n;
                }
                let (way, thick) = (mul(way, 1.0 / long), self.bone.thick);
                let slope = (thick[0] - thick[1]) * self.short.sqrt();
                norm(add(n, mul(way, (slope - dot(n, way)) * long.min(1.0))))
            }
        }
    }
}

impl Bone {
    #[cfg(test)]
    fn away(&self, p: V3) -> f32 {
        Ready::new(self).away(p)
    }

    pub fn room(&self, more: f32) -> (V3, V3) {
        let [a, b] = self.thick;
        ([0, 1, 2].map(|i| (self.from[i] - a).min(self.to[i] - b) - more), [0, 1, 2].map(|i| (self.from[i] + a).max(self.to[i] + b) + more))
    }
}

fn each_part(each: &[(usize, f32)], mut tell: impl FnMut(usize, f32)) {
    let mut from = 0;
    for run in each.chunk_by(|a, b| a.0 == b.0) {
        let (k, d) = run.iter().enumerate().fold((0, f32::MAX), |a, (k, e)| if e.1 < a.1 { (k, e.1) } else { a });
        tell(from + k, d);
        from += run.len();
    }
}

fn melted(each: &[(usize, f32)], nearest: f32, soft: f32) -> f32 {
    if soft <= 0.0 || each.first().map(|e| e.0) == each.last().map(|e| e.0) {
        return nearest;
    }
    let (mut wide, mut tight) = (0.0, 0.0);
    each_part(each, |_, d| {
        let x = (nearest - d) / soft;
        if x > -FAR * 2.0 {
            let w = x.exp();
            wide += w;
            tight += (w * w) * (w * w);
        }
    });
    if wide <= 1.0 {
        return nearest;
    }
    let (wide, tight) = (wide.ln() * soft, tight.ln() * soft * 0.25);
    let most = soft * SWELL;
    nearest - tight - most * (1.0 - (-(wide - tight) / most).exp())
}

fn spot(bones: &[Ready], p: V3, soft: f32, each: &mut Vec<(usize, f32)>) -> Spot {
    each.clear();
    each.extend(bones.iter().map(|b| (b.bone.of, b.away(p))));
    let (first, nearest) = each.iter().enumerate().fold((0, f32::MAX), |a, (k, e)| if e.1 < a.1 { (k, e.1) } else { a });
    let Bone { of, mark, .. } = bones[first].bone;
    if soft <= 0.0 || bones[0].bone.of == bones[bones.len() - 1].bone.of {
        return Spot { far: nearest, lean: bones[first].lean(p), of, mark };
    }
    let (mut wide, mut tight, mut by, mut close) = (0.0, 0.0, [0.0; 3], [0.0; 3]);
    each_part(each, |k, d| {
        let x = (nearest - d) / soft;
        if x > -FAR * 2.0 {
            let (w, n) = (x.exp(), bones[k].lean(p));
            let w4 = (w * w) * (w * w);
            (wide, tight) = (wide + w, tight + w4);
            (by, close) = (add(by, mul(n, w)), add(close, mul(n, w4)));
        }
    });
    let (by, close) = (mul(by, 1.0 / wide), mul(close, 1.0 / tight));
    let (wide, tight, most) = (wide.ln() * soft, tight.ln() * soft * 0.25, soft * SWELL);
    let k = (-(wide - tight) / most).exp();
    Spot { far: nearest - tight - most * (1.0 - k), lean: norm(add(mul(close, 1.0 - k), mul(by, k))), of, mark }
}

impl Field {
    fn new(bones: &[Bone], soft: f32, cell: f32) -> Option<Field> {
        let edge = cell * 2.5 + soft;
        let (lo, hi) = bones.iter().map(|b| b.room(edge)).reduce(|a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))))?;
        let long = [0, 1, 2].map(|i| (hi[i] - lo[i]) as f64);
        let cell = cell.max((long.iter().product::<f64>() / MOST as f64).cbrt() as f32);
        let lo = lo.map(|v| (v / cell).floor() * cell);
        let n = [0, 1, 2].map(|i| ((hi[i] - lo[i]) / cell).ceil() as usize + 2);
        let mut f = Field { lo, cell, n, far: vec![0.0; n[0] * n[1] * n[2]], edge: vec![], kept: vec![] };
        let mut sorted: Vec<Ready> = bones.iter().map(Ready::new).collect();
        sorted.sort_by_key(|b| b.bone.of);
        for z in (0..n[2]).step_by(WIDE) {
            for y in (0..n[1]).step_by(WIDE) {
                for x in (0..n[0]).step_by(WIDE) {
                    f.fill([x, y, z], WIDE, &sorted, soft);
                }
            }
        }
        Some(f)
    }

    fn fill(&mut self, from: [usize; 3], wide: usize, bones: &[Ready], soft: f32) {
        if (0..3).any(|i| from[i] >= self.n[i]) {
            return;
        }
        let half = wide as f32 * 0.5;
        let mid = [0, 1, 2].map(|i| self.lo[i] + (from[i] as f32 + half) * self.cell);
        let round = half * self.cell * 3f32.sqrt();
        let each: Vec<(usize, f32)> = bones.iter().map(|b| (b.bone.of, b.away(mid))).collect();
        let nearest = each.iter().fold(f32::MAX, |a, e| a.min(e.1));
        let here = melted(&each, nearest, soft);
        let to = [0, 1, 2].map(|i| (from[i] + wide).min(self.n[i]));
        let round = if bones.iter().any(|b| b.bone.round.is_some()) { round * 1.6 } else { round };
        if here.abs() > round + 1.1 * self.cell {
            for z in from[2]..to[2] {
                for y in from[1]..to[1] {
                    let a = self.at(from[0], y, z);
                    self.far[a..a + to[0] - from[0]].fill(here);
                }
            }
            return;
        }
        let mut kept: Vec<Ready> = Vec::with_capacity(bones.len());
        let mut at = 0;
        for run in each.chunk_by(|a, b| a.0 == b.0) {
            let best = run.iter().fold(f32::MAX, |a, e| a.min(e.1));
            if best <= nearest + FAR * soft + 2.0 * round {
                kept.extend(run.iter().enumerate().filter(|(_, e)| e.1 <= best + 2.0 * round).map(|(k, _)| bones[at + k]));
            }
            at += run.len();
        }
        if wide > LEAF {
            let half = wide / 2;
            for c in 0..8 {
                self.fill([from[0] + (c & 1) * half, from[1] + (c >> 1 & 1) * half, from[2] + (c >> 2) * half], half, &kept, soft);
            }
            return;
        }
        let mut each = vec![(0, 0.0); kept.len()];
        for z in from[2]..to[2] {
            for y in from[1]..to[1] {
                for x in from[0]..to[0] {
                    let p = self.place(x, y, z);
                    let mut nearest = f32::MAX;
                    for (e, b) in each.iter_mut().zip(&kept) {
                        *e = (b.bone.of, b.away(p));
                        nearest = nearest.min(e.1);
                    }
                    let k = self.at(x, y, z);
                    self.far[k] = melted(&each, nearest, soft);
                }
            }
        }
        self.edge.push((from, self.kept.len(), self.kept.len() + kept.len()));
        self.kept.extend(kept);
    }

    fn cells(&self) -> impl Iterator<Item = ([usize; 3], &[Ready])> {
        self.edge.iter().flat_map(move |(e, a, b)| (0..LEAF * LEAF * LEAF).map(move |k| ([e[0] + k % LEAF, e[1] + k / LEAF % LEAF, e[2] + k / (LEAF * LEAF)], &self.kept[*a..*b]))).filter(|(c, _)| (0..3).all(|i| c[i] + 1 < self.n[i]))
    }

    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }

    fn place(&self, x: usize, y: usize, z: usize) -> V3 {
        [self.lo[0] + x as f32 * self.cell, self.lo[1] + y as f32 * self.cell, self.lo[2] + z as f32 * self.cell]
    }
}

pub fn skin(bones: &[Bone], soft: f32, cell: f32) -> Skin {
    let mut out = Skin::default();
    let Some(f) = Field::new(bones, soft, cell) else { return out };
    let mut made = vec![0u32; f.far.len()];
    let mut each = vec![];
    let corner = |c: usize| [c & 1, c >> 1 & 1, c >> 2].map(|k| k as f32);
    for ([x, y, z], near) in f.cells() {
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
                    let (p, q) = (corner(a), corner(b));
                    sum = add(sum, add(p, mul(sub(q, p), v[a] / (v[a] - v[b]))));
                    many += 1.0;
                }
            }
        }
        let p = add(f.place(x, y, z), mul(sum, f.cell / many));
        let (mut p, mut s) = (p, spot(near, p, soft, &mut each));
        for _ in 0..PULLS {
            p = sub(p, mul(s.lean, s.far.clamp(-0.4 * f.cell, 0.4 * f.cell)));
            if s.far.abs() < 0.04 * f.cell {
                break;
            }
            s = spot(near, p, soft, &mut each);
        }
        out.pos.push(p);
        made[f.at(x, y, z)] = out.pos.len() as u32;
        out.nor.push(s.lean);
        out.of.push(s.of);
        out.mark.push(s.mark);
    }
    for ([x, y, z], _) in f.cells().filter(|(c, _)| c.iter().all(|k| *k > 0)) {
        let here = f.far[f.at(x, y, z)] < 0.0;
        for (next, round) in [
            ([x + 1, y, z], [[x, y - 1, z - 1], [x, y, z - 1], [x, y, z], [x, y - 1, z]]),
            ([x, y + 1, z], [[x - 1, y, z - 1], [x - 1, y, z], [x, y, z], [x, y, z - 1]]),
            ([x, y, z + 1], [[x - 1, y - 1, z], [x, y - 1, z], [x, y, z], [x - 1, y, z]]),
        ] {
            if here == (f.far[f.at(next[0], next[1], next[2])] < 0.0) {
                continue;
            }
            let mut q = round.map(|c| made[f.at(c[0], c[1], c[2])]);
            if q.contains(&0) {
                continue;
            }
            q = q.map(|k| k - 1);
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
    out
}

#[cfg(test)]
mod tests {
    use super::{*, super::cross};
    use std::collections::HashMap;

    fn ball(at: V3, r: f32, of: usize) -> Bone {
        Bone { from: at, to: at, thick: [r, r], of, mark: 0, along: [[0.0; 3]; 2], round: None }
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
            let b = Bone { from: [0.1, 0.2, 0.0], to: [1.0, 0.9, 0.4], thick, of: 0, mark: 0, along: [[0.0; 3]; 2], round: None };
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
    fn an_egg_keeps_its_three_sizes_and_is_found_whole() {
        for (a, b, c) in [(0.5f32, 0.8, 0.5), (0.9, 0.3, 0.5), (0.4, 0.4, 1.0)] {
            let egg = Bone { from: [0.2, 1.0, 0.0], to: [0.2, 1.0, 0.0], thick: [a.max(b).max(c); 2], of: 0, mark: 0, along: [[0.0; 3]; 2], round: Some([[a, 0.0, 0.0], [0.0, b, 0.0], [0.0, 0.0, c]]) };
            let s = skin(&[egg], 0.1, 0.03);
            whole(&s);
            assert_eq!(lumps(&s), 1);
            for p in &s.pos {
                let k = [(p[0] - 0.2) / a, (p[1] - 1.0) / b, p[2] / c];
                assert!((dot(k, k).sqrt() - 1.0).abs() < 0.03, "{}", dot(k, k).sqrt());
            }
        }
    }

    #[test]
    fn many_parts_in_one_place_do_not_blow_the_skin_up() {
        let most = |n: usize| {
            let bones: Vec<Bone> = (0..n).map(|k| ball([(k as f32).sin() * 0.02, (k as f32).cos() * 0.02, 0.0], 0.5, k)).collect();
            skin(&bones, 0.05, 0.03).pos.iter().map(|p| dot(*p, *p).sqrt()).fold(0.0, f32::max)
        };
        assert!(most(2) < 0.55 && most(12) < 0.59 && most(40) < 0.5 + 0.02 + 2.0 * 0.05, "{} {} {}", most(2), most(12), most(40));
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
        let bones: Vec<Bone> = (0..24).map(|i| (i as f32 / 24.0, (i + 1) as f32 / 24.0)).map(|(a, b)| Bone { from: spot(a), to: spot(b), thick: [wide(a), wide(b)], of: 3, mark: 0, along: [[0.0; 3]; 2], round: None }).collect();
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
                bones.extend((0..14).map(|i| (i as f32 / 14.0, (i + 1) as f32 / 14.0)).map(|(a, b)| Bone { from: spot(a), to: spot(b), thick: [0.22 - 0.18 * a, 0.22 - 0.18 * b], of: arm + 1, mark: 0, along: [[0.0; 3]; 2], round: None }));
            }
            let clock = std::time::Instant::now();
            let s = skin(&bones, 0.08, 0.035);
            eprintln!("{} triangles in {:?}", s.tri.len(), clock.elapsed());
            whole(&s);
            assert_eq!(lumps(&s), 1);
        }
    }
}
