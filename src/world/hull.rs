use super::{Fixed, Lit, V3, World, add, cross, dot, joined, mul, norm, sub};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const NONE: u32 = u32::MAX;
const ROOM: f32 = 0.25;
const THICK: f64 = 1e-4;
const LOOKS: usize = 4_000_000;
const ALONE: usize = 50_000;
const HANDS: usize = 8;
const PIECE: usize = 60_000;

pub(super) fn boxed<'a>(points: impl Iterator<Item = &'a V3>) -> [V3; 2] {
    points.fold([[f32::MAX; 3], [f32::MIN; 3]], |[lo, hi], p| [[0, 1, 2].map(|c| lo[c].min(p[c])), [0, 1, 2].map(|c| hi[c].max(p[c]))])
}

fn root(up: &mut [u32], mut k: u32) -> u32 {
    while up[k as usize] != k {
        up[k as usize] = up[up[k as usize] as usize];
        k = up[k as usize];
    }
    k
}

fn closed(lits: &[Lit], corners: &[V3], fan: &[[u32; 3]], covers: &dyn Fn(usize, u16) -> bool) -> Vec<u32> {
    let mut up: Vec<u32> = (0..corners.len() as u32).collect();
    for t in fan {
        for k in 1..3 {
            let (a, b) = (root(&mut up, t[0]), root(&mut up, t[k]));
            up[a.max(b) as usize] = a.min(b);
        }
    }
    let size = (fan.len() * 4).next_power_of_two().max(4);
    let mut edges: Vec<(u64, i32)> = vec![(u64::MAX, 0); size];
    let mut good = vec![true; corners.len()];
    for (t, l) in fan.iter().zip(lits) {
        if !covers(l.who, l.mat) {
            good[root(&mut up, t[0]) as usize] = false;
        }
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if a == b {
                continue;
            }
            let key = (a.min(b) as u64) << 32 | a.max(b) as u64;
            let mut at = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 20) as usize & (size - 1);
            while edges[at].0 != key && edges[at].0 != u64::MAX {
                at = (at + 1) & (size - 1);
            }
            edges[at].0 = key;
            edges[at].1 += if a < b { 1 } else { -1 };
        }
    }
    for (key, sum) in edges {
        if key != u64::MAX && sum != 0 {
            good[root(&mut up, (key >> 32) as u32) as usize] = false;
        }
    }
    fan.iter().map(|t| Some(root(&mut up, t[0])).filter(|r| good[*r as usize]).unwrap_or(NONE)).collect()
}

fn side(tris: &[[V3; 3]]) -> f32 {
    let from = tris[0][0];
    tris.iter().map(|[a, b, c]| dot(sub(*a, from), cross(sub(*b, from), sub(*c, from))) as f64).sum::<f64>().signum() as f32
}

fn outward(tris: &[[V3; 3]]) -> f32 {
    let from = tris[0][0];
    let [lo, hi] = boxed(tris.iter().flatten());
    let (mut room, mut skin) = (0.0f64, 0.0f64);
    for [a, b, c] in tris {
        let n = cross(sub(*b, *a), sub(*c, *a));
        room += dot(sub(*a, from), cross(sub(*b, from), sub(*c, from))) as f64;
        skin += dot(n, n).sqrt() as f64;
    }
    let long = dot(sub(hi, lo), sub(hi, lo)).sqrt();
    if room.abs() <= THICK * skin * long as f64 {
        return 0.0;
    }
    let out = side(tris);
    let every = (tris.len() * tris.len()).div_ceil(LOOKS).max(1);
    if tris.iter().step_by(every).any(|t| folded(tris, t, out, long)) { 0.0 } else { out }
}

fn folded(tris: &[[V3; 3]], t: &[V3; 3], out: f32, long: f32) -> bool {
    let n = mul(cross(sub(t[1], t[0]), sub(t[2], t[0])), out);
    let size = dot(n, n).sqrt();
    if size <= 1e-12 * long * long {
        return false;
    }
    let way = norm(add(mul(n, 1.0 / size), [0.213, 0.137, -0.171]));
    let mid = [0, 1, 2].map(|k| t[0][k] * 0.34 + t[1][k] * 0.37 + t[2][k] * 0.29);
    let from = add(mid, mul(n, 1e-5 * long / size));
    let turns: f32 = tris.iter().map(|[a, b, c]| {
        let (p, q, r) = (sub(*a, from), sub(*b, from), sub(*c, from));
        let (u, v, w) = (dot(way, cross(r, q)), dot(way, cross(p, r)), dot(way, cross(q, p)));
        let same = (u >= 0.0 && v >= 0.0 && w >= 0.0) || (u <= 0.0 && v <= 0.0 && w <= 0.0);
        let n = cross(sub(*b, *a), sub(*c, *a));
        let face = dot(n, way);
        if same && face != 0.0 && dot(n, p) * face > 0.0 { face.signum() } else { 0.0 }
    }).sum();
    turns * out < -0.5
}

const MANY: usize = 2048;

pub(super) struct Block {
    pub lits: Range<usize>,
    pub corners: Range<usize>,
    pub size: [V3; 2],
    out: f32,
}

impl Block {
    pub fn seen_from(&self, eye: V3) -> f32 {
        let [lo, hi] = self.size;
        if (0..3).any(|k| eye[k] < lo[k] - ROOM || eye[k] > hi[k] + ROOM) { self.out } else { 0.0 }
    }
}

#[inline(always)]
pub(super) fn turned(p: &[V3; 3], eye: V3, out: f32) -> bool {
    out * dot(cross(sub(p[1], p[0]), sub(p[2], p[0])), sub(eye, p[0])) < 0.0
}

fn mark(from: usize, all: impl Iterator<Item = f32>) -> u64 {
    all.fold(from as u64, |h, v| (h ^ v.to_bits() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(27))
}

fn exact(tris: &[Lit]) -> u64 {
    mark(tris.len(), tris.iter().flat_map(|l| l.rest).flatten())
}

static PROVEN: Mutex<BTreeMap<u64, bool>> = Mutex::new(BTreeMap::new());
const PROOFS: usize = 200_000;

fn proven(tris: &[[V3; 3]]) -> bool {
    let key = mark(tris.len(), tris.iter().flatten().flatten().copied());
    if let Some(good) = PROVEN.lock().ok().and_then(|p| p.get(&key).copied()) {
        return good;
    }
    let good = outward(tris) != 0.0;
    if let Ok(mut p) = PROVEN.lock() {
        if p.len() >= PROOFS {
            p.clear();
        }
        p.insert(key, good);
    }
    good
}

fn blocks(run: &[Lit], corners: &[V3], fan: &[[u32; 3]], covers: &dyn Fn(usize, u16) -> bool, known: &Mutex<HashMap<u64, bool>>) -> Vec<Block> {
    let of = closed(run, corners, fan, covers);
    let mut count = vec![0; corners.len()];
    of.iter().filter(|k| **k != NONE).for_each(|k| count[*k as usize] += 1);
    let (mut all, mut at) = (vec![], 0);
    for same in of.chunk_by(|a, b| a == b) {
        let whole = same[0] != NONE && same.len() == count[same[0] as usize];
        for some in same.chunks(if whole { same.len() } else { MANY }) {
            let lits = at..at + some.len();
            at = lits.end;
            let own = &fan[lits.clone()];
            let (lo, hi) = own.iter().flatten().fold((u32::MAX, 0), |(a, b), k| (a.min(*k), b.max(*k)));
            let out = if whole {
                let tris: Vec<[V3; 3]> = run[lits.clone()].iter().map(|l| l.p).collect();
                let key = exact(&run[lits.clone()]);
                let told = known.lock().ok().and_then(|k| k.get(&key).copied());
                let good = told.unwrap_or_else(|| {
                    let good = proven(&tris);
                    if let Ok(mut k) = known.lock() {
                        k.insert(key, good);
                    }
                    good
                });
                if good { side(&tris) } else { 0.0 }
            } else {
                0.0
            };
            all.push(Block { lits, corners: lo as usize..hi as usize + 1, size: boxed(own.iter().flatten().map(|k| &corners[*k as usize])), out });
        }
    }
    all
}

struct Piece {
    runs: Vec<(usize, usize, Vec<Block>)>,
    corners: Vec<V3>,
    fan: Vec<[u32; 3]>,
}

impl World {
    pub(super) fn still_parts(&self, t: f64) -> Fixed {
        let firm: Vec<bool> = self.things.iter().map(|th| th.fur.is_none() && self.firm(th)).collect();
        let many: Vec<usize> = self.things.iter().zip(&firm).map(|(th, f)| if *f { th.mesh.tri.len() } else { 0 }).collect();
        let plain = self.presses.is_empty() && self.things.iter().zip(&firm).all(|(th, f)| !f || (th.remake.is_none() && th.bend.is_none()));
        let all: usize = many.iter().sum();
        let hands = if cfg!(target_arch = "wasm32") || !plain || all < ALONE { 1 } else { crate::room::cores(std::thread::available_parallelism().map_or(1, |n| n.get())).clamp(1, HANDS) };
        if hands > 1 && let Some(made) = self.pieces(t, &firm, &many, hands, PIECE) {
            return made;
        }
        let lits = self.moved(t, self.alone(t, false, &|who| firm[who], None));
        let piece = self.still_piece(&lits, &Default::default());
        self.still_whole(&firm, lits, vec![piece])
    }

    fn pieces(&self, t: f64, firm: &[bool], many: &[usize], hands: usize, most: usize) -> Option<Fixed> {
        let all: usize = many.iter().sum();
        let mut lits: Vec<Lit> = Vec::with_capacity(all);
        let (mut parts, mut left, mut from) = (vec![], &mut lits.spare_capacity_mut()[..all], 0);
        while from < many.len() {
            let (mut to, mut sum) = (from, 0);
            while to < many.len() && (to == from || sum + many[to] <= most) {
                sum += many[to];
                to += 1;
            }
            let (room, rest) = left.split_at_mut(sum);
            parts.push(Mutex::new(Some((from..to, room))));
            (left, from) = (rest, to);
        }
        let (next, known) = (AtomicUsize::new(0), Mutex::new(HashMap::new()));
        let work = || {
            let mut made = vec![];
            loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(part) = parts.get(k) else { return Some(made) };
                let (whos, room) = part.lock().ok()?.take()?;
                let lits = self.moved(t, self.alone(t, false, &|who| whos.contains(&who) && firm[who], None));
                if lits.len() != room.len() {
                    return None;
                }
                made.push((k, self.still_piece(&lits, &known)));
                room.iter_mut().zip(lits).for_each(|(to, l)| {
                    to.write(l);
                });
            }
        };
        let made: Option<Vec<_>> = std::thread::scope(|s| (0..hands).map(|_| s.spawn(work)).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect());
        let mut made: Vec<(usize, Piece)> = made?.into_iter().flatten().collect();
        if made.len() != parts.len() {
            return None;
        }
        drop(parts);
        made.sort_unstable_by_key(|m| m.0);
        unsafe { lits.set_len(all) };
        Some(self.still_whole(firm, lits, made.into_iter().map(|m| m.1).collect()))
    }

    fn still_piece(&self, lits: &[Lit], known: &Mutex<HashMap<u64, bool>>) -> Piece {
        let mut own = Piece { runs: vec![], corners: vec![], fan: Vec::with_capacity(lits.len()) };
        for run in lits.chunk_by(|a, b| a.who == b.who) {
            let (from, first) = (own.corners.len(), own.fan.len());
            joined(run, &mut own.corners, &mut own.fan);
            let made = blocks(run, &own.corners[from..], &own.fan[first..], &|who, mat| self.covers(who, mat), known);
            own.runs.push((run[0].who, own.corners.len() - from, made));
        }
        own
    }

    fn still_whole(&self, firm: &[bool], lits: Vec<Lit>, made: Vec<Piece>) -> Fixed {
        let empty = || vec![0..0; firm.len()];
        let mut f = Fixed { parts: firm.iter().map(|f| f.then_some(0..0)).collect(), corners: vec![], fan: Vec::with_capacity(lits.len()), spans: empty(), boxes: vec![], hulls: vec![], of: empty(), lits };
        let mut from = 0;
        for piece in made {
            let mut start = f.corners.len();
            f.corners.extend(piece.corners);
            f.fan.extend(piece.fan);
            for (who, corners, blocks) in piece.runs {
                let first = f.hulls.len();
                let many: usize = blocks.iter().map(|b| b.lits.len()).sum();
                f.hulls.extend(blocks.into_iter().map(|b| Block { lits: from + b.lits.start..from + b.lits.end, ..b }));
                f.parts[who] = Some(from..from + many);
                f.spans[who] = start..start + corners;
                f.of[who] = first..f.hulls.len();
                from += many;
                start += corners;
            }
        }
        f.boxes = f.spans.iter().map(|s| boxed(f.corners[s.clone()].iter())).collect();
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lits(tris: &[[V3; 3]]) -> Vec<Lit> {
        tris.iter().map(|p| Lit { p: *p, rest: *p, n: [[0.0, 1.0, 0.0]; 3], uv: [[0.0; 2]; 3], who: 0, mat: 0 }).collect()
    }

    fn prism(outline: &[[f32; 2]], caps: &[[usize; 3]], tall: f32) -> Vec<[V3; 3]> {
        let at = |k: usize, z: f32| [outline[k][0], outline[k][1], z];
        let mut all = vec![];
        for [a, b, c] in caps {
            all.push([at(*a, tall), at(*b, tall), at(*c, tall)]);
            all.push([at(*a, 0.0), at(*c, 0.0), at(*b, 0.0)]);
        }
        for a in 0..outline.len() {
            let b = (a + 1) % outline.len();
            all.push([at(a, 0.0), at(b, 0.0), at(b, tall)]);
            all.push([at(a, 0.0), at(b, tall), at(a, tall)]);
        }
        all
    }

    fn sides(tris: &[[V3; 3]], covers: bool) -> Vec<f32> {
        let lits = lits(tris);
        let (mut corners, mut fan) = (vec![], vec![]);
        joined(&lits, &mut corners, &mut fan);
        blocks(&lits, &corners, &fan, &|_, _| covers, &Default::default()).iter().map(|b| b.out).collect()
    }

    #[test]
    fn a_proof_that_is_kept_says_what_a_new_one_says() {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let caps = [[0, 1, 2], [0, 2, 3]];
        for (body, good) in [(prism(&square, &caps, 0.7), true), (prism(&square, &caps, 0.000011), false)] {
            let key = mark(body.len(), body.iter().flatten().flatten().copied());
            assert!(!PROVEN.lock().unwrap().contains_key(&key));
            assert_eq!((proven(&body), outward(&body) != 0.0), (good, good));
            assert_eq!(PROVEN.lock().unwrap().get(&key), Some(&good));
            assert_eq!(proven(&body), good);
            let moved: Vec<[V3; 3]> = body.iter().map(|t| t.map(|p| [p[0] + 1.0, p[1], p[2]])).collect();
            assert_ne!(key, mark(moved.len(), moved.iter().flatten().flatten().copied()));
        }
    }

    #[test]
    fn only_a_body_with_a_sure_outside_loses_its_far_side() {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let caps = [[0, 1, 2], [0, 2, 3]];
        let block = prism(&square, &caps, 1.0);
        assert_eq!(sides(&block, true), [1.0]);
        assert_eq!(sides(&block, false), [0.0], "a see-through body shows its far side");
        let inside_out: Vec<[V3; 3]> = block.iter().map(|[a, b, c]| [*a, *c, *b]).collect();
        assert_eq!(sides(&inside_out, true), [-1.0]);
        assert_eq!(sides(&block[1..], true), [0.0], "a body with a hole shows its far side");
        assert_eq!(sides(&prism(&square, &caps, 0.00001), true), [0.0], "a sheet has no inside");
        let crossed = prism(&[[0.0, 0.0], [3.0, 2.0], [3.0, 0.0], [0.0, 1.0]], &[[0, 1, 2], [0, 2, 3]], 1.0);
        assert_eq!(sides(&crossed, true), [0.0], "a body that crosses itself has a part turned inside out");
    }

    #[test]
    fn still_things_stand_the_same_whether_one_hand_or_many_set_them_up() {
        let many: String = (0..70).map(|i| format!(r#"<mesh shape="{}" size="0.5" pos="{} {} 0" turn="{} 20 0"></mesh>"#, ["sphere", "torus", "box"][i % 3], i % 9, i / 9, i * 7)).collect();
        let page = scraper::Html::parse_fragment(&format!("<world camera=\"0 2 8\">{many}<group pos=\"1 0 0\" turn=\"0 30 0\"><mesh shape=\"cone\"></mesh></group></world>"));
        let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        let w = super::super::read(e, std::path::Path::new("."), 3.0, (360, 200, 30.0), &[]).unwrap_or_else(|m| panic!("{m}"));
        let firm = vec![true; w.things.len()];
        let count: Vec<usize> = w.things.iter().map(|th| th.mesh.tri.len()).collect();
        let lits = w.moved(0.0, w.alone(0.0, false, &|_| true, None));
        let one = w.still_whole(&firm, lits.clone(), vec![w.still_piece(&lits, &Default::default())]);
        let split = w.pieces(0.0, &firm, &count, 4, 500).expect("the count of triangles is known");
        assert!(count.iter().sum::<usize>() > 5000 && one.hulls.len() > 70, "{} {}", count.iter().sum::<usize>(), one.hulls.len());
        let told = |f: &Fixed| format!("{:?} {:?} {:?} {:?} {:?}", f.parts, f.spans, f.boxes, f.of, f.hulls.iter().map(|b| (b.lits.clone(), b.corners.clone(), b.size, b.out)).collect::<Vec<_>>());
        assert!(one.corners == split.corners && one.fan == split.fan && told(&one) == told(&split));
        assert!(one.lits.iter().zip(&split.lits).all(|(a, b)| (a.p, a.rest, a.n, a.uv, a.who, a.mat) == (b.p, b.rest, b.n, b.uv, b.who, b.mat)) && one.lits.len() == split.lits.len());
    }

    #[test]
    fn the_far_side_goes_only_for_an_eye_well_outside() {
        let block = Block { lits: 0..0, corners: 0..0, size: [[0.0; 3], [1.0; 3]], out: 1.0 };
        assert_eq!([[0.5, 0.5, 3.0], [0.5, 0.5, 1.1], [0.5; 3]].map(|e| block.seen_from(e)), [1.0, 0.0, 0.0]);
    }
}
