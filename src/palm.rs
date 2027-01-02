use crate::world::{Ink, Mat, Mesh, Tex};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

type V = [f32; 3];
type Q = [f32; 4];

pub const POSES: [&str; 6] = ["open", "point", "fist", "thumb", "pinch", "hold"];
const CROSSED: [bool; 6] = [false, true, true, false, false, false];
const HOLD: usize = 5;
const GRIPS: [(f32, f32); 4] = [(0.06, 0.52), (0.18, 0.52), (0.3, 0.47), (0.42, 0.47)];
const THICK: f32 = 0.3;
const FRONT: f32 = 0.094;
const DATA: &[u8] = include_bytes!("../assets/palm.bin");
const SKIN: &[u8] = include_bytes!("../assets/skin.bin");
pub const PORES: f32 = 0.15;
const BONES: usize = 15;
const TIME: f64 = 0.45;
const ROUND: usize = 64;
pub const CAP: usize = ROUND * 2;

struct Shape {
    pos: Vec<V>,
    weights: Vec<Vec<(u8, f32)>>,
    heads: Vec<V>,
    poses: Vec<Vec<Q>>,
    faces: Vec<Vec<u32>>,
    edges: Vec<[u32; 2]>,
    beside: Vec<Vec<u32>>,
    quads: Vec<[u32; 4]>,
    around: Vec<Vec<u32>>,
    joined: Vec<Vec<u32>>,
    again: Vec<u32>,
    spread: Vec<[f32; 2]>,
    tiles: Vec<[u32; 4]>,
}

fn shape() -> &'static Shape {
    static KEPT: OnceLock<Shape> = OnceLock::new();
    KEPT.get_or_init(|| {
        let mut at = 0;
        let mut byte = || {
            at += 1;
            DATA[at - 1]
        };
        let mut two = || u16::from_le_bytes([byte(), byte()]);
        let (points, count, rim) = (two() as usize, two() as usize, two() as usize);
        let place = |two: &mut dyn FnMut() -> u16| -> V { std::array::from_fn(|_| two() as i16 as f32 / 16000.0) };
        let pos: Vec<V> = (0..points).map(|_| place(&mut two)).collect();
        let mut faces: Vec<Vec<u32>> = (0..count).map(|_| (0..4).map(|_| two() as u32).collect()).collect();
        faces.push((0..rim).map(|_| two() as u32).collect());
        (0..count).for_each(|_| { byte(); });
        let weights = (0..points).map(|_| (0..byte()).map(|_| (byte(), byte() as f32 / 255.0)).collect()).collect();
        let mut two = || i16::from_le_bytes([byte(), byte()]) as f32;
        let heads = (0..BONES).map(|_| std::array::from_fn(|_| two() / 16000.0)).collect();
        let poses = (0..HOLD + GRIPS.len()).map(|_| (0..BONES).map(|_| std::array::from_fn(|_| two() / 32000.0)).collect()).collect();
        let mut known: HashMap<[u32; 2], usize> = HashMap::new();
        let (mut edges, mut beside): (Vec<[u32; 2]>, Vec<Vec<u32>>) = (vec![], vec![]);
        let mut quads = vec![];
        let mut around = vec![vec![]; points];
        for (k, f) in faces.iter().enumerate() {
            let own: Vec<usize> = (0..f.len()).map(|i| {
                let (a, b) = (f[i], f[(i + 1) % f.len()]);
                let e = *known.entry([a.min(b), a.max(b)]).or_insert_with(|| {
                    edges.push([a, b]);
                    beside.push(vec![]);
                    edges.len() - 1
                });
                beside[e].push(k as u32);
                e
            }).collect();
            for i in 0..f.len() {
                around[f[i] as usize].push(k as u32);
                quads.push([f[i], own[i] as u32, k as u32, own[(i + f.len() - 1) % f.len()] as u32]);
            }
        }
        let mut joined = vec![vec![]; points];
        for (e, [a, b]) in edges.iter().enumerate() {
            joined[*a as usize].push(e as u32);
            joined[*b as usize].push(e as u32);
        }
        let (n, m) = (points as u32, edges.len() as u32);
        quads.iter_mut().for_each(|q| *q = [q[0], n + q[1], n + m + q[2], n + q[3]]);
        let word = |i: usize| u16::from_le_bytes([SKIN[i * 2], SKIN[i * 2 + 1]]) as u32;
        let (more, moved) = (word(0) as usize, word(1) as usize);
        let whole = points + edges.len() + faces.len() + more;
        let again = (0..more).map(|i| word(2 + i)).collect();
        let spread = (0..whole).map(|i| [0, 1].map(|c| word(2 + more + i * 2 + c) as f32 / 65535.0)).collect();
        let mut tiles = quads.clone();
        for i in 0..moved {
            let (corner, to) = (word(2 + more + whole * 2 + i * 2) as usize, word(3 + more + whole * 2 + i * 2));
            tiles[corner / 4][corner % 4] = to;
        }
        Shape { pos, weights, heads, poses, faces, edges, beside, quads, around, joined, again, spread, tiles }
    })
}

fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn less(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn times(a: V, k: f32) -> V {
    a.map(|v| v * k)
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn middle(all: impl ExactSizeIterator<Item = V>) -> V {
    let n = all.len().max(1) as f32;
    times(all.fold([0.0; 3], plus), 1.0 / n)
}

fn joint(a: Q, b: Q) -> Q {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}

fn turned(q: Q, v: V) -> V {
    let u = [q[0], q[1], q[2]];
    let t = times(cross(u, v), 2.0);
    plus(plus(v, times(t, q[3])), cross(u, t))
}

fn between(a: Q, b: Q, k: f32) -> Q {
    let near = (0..4).map(|i| a[i] * b[i]).sum::<f32>();
    let (b, near) = if near < 0.0 { (b.map(|v| -v), -near) } else { (b, near) };
    let (p, q) = if near > 0.9995 { (1.0 - k, k) } else {
        let w = near.clamp(-1.0, 1.0).acos();
        (((1.0 - k) * w).sin() / w.sin(), (k * w).sin() / w.sin())
    };
    let r: Q = std::array::from_fn(|i| a[i] * p + b[i] * q);
    let long = r.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    r.map(|v| v / long)
}

#[derive(Clone)]
pub struct Palm {
    stops: Vec<(usize, f64, f64)>,
    left: bool,
    size: f32,
    held: Vec<Q>,
}

fn thick(given: Option<&str>, size: f32) -> Result<f32, String> {
    let Some(v) = given else { return Ok(THICK) };
    let (least, most) = (GRIPS[0].0 * size, GRIPS[GRIPS.len() - 1].0 * size);
    let k = v.trim().parse::<f32>().map_err(|_| format!("thick=\"{v}\" is how thick the held thing is where the hand holds it, in units, like thick=\"0.3\""))?;
    if k < least - 1e-4 || k > most + 1e-4 {
        return Err(format!("thick=\"{v}\": a hand of this size closes around things {least:.2} to {most:.2} thick. Make the thing {}, or the hand {} with size=", if k > most { "thinner" } else { "thicker" }, if k > most { "larger" } else { "smaller" }));
    }
    Ok(k / size)
}

fn grip(thick: f32) -> (usize, f32) {
    let i = GRIPS.partition_point(|g| g.0 <= thick).clamp(1, GRIPS.len() - 1) - 1;
    (i, ((thick - GRIPS[i].0) / (GRIPS[i + 1].0 - GRIPS[i].0)).clamp(0.0, 1.0))
}

pub fn told() -> String {
    format!("does= is what a hand in a <world> does: a pose, then others with their time, like does=\"open, point at 1s, fist at 2.4s\". There are: {}. Each pose is reached exactly at its second", POSES.join(", "))
}

impl Palm {
    pub fn read(does: Option<&str>, side: Option<&str>, size: f32, about: Option<&str>) -> Result<Palm, String> {
        let left = match side.map(str::trim) {
            None | Some("right") => false,
            Some("left") => true,
            Some(v) => return Err(format!("side=\"{v}\": write left or right")),
        };
        let does = does.unwrap_or("open");
        let mut stops: Vec<(usize, f64, f64)> = vec![];
        for s in crate::people::said(does)? {
            let Some(pose) = POSES.iter().position(|p| *p == s.name) else {
                let more = match s.name {
                    "tap" | "swipe" => ". For a press turn does=\"point\" and move the hand with path= or pos=".to_string(),
                    "leave" => ". A hand goes away with to=\"3s\", or with path=".to_string(),
                    _ => crate::known::closest(s.name, &POSES).map_or(String::new(), |k| format!(". Did you mean {k}?")),
                };
                return Err(format!("does=\"{}\": a hand in a <world> has no pose \"{}\"{more}. {}", s.deed, s.name, told()));
            };
            if !s.rest.is_empty() {
                return Err(format!("does=\"{}\": after {} comes only its time, like {} at 1s. {}", s.deed, s.name, s.name, told()));
            }
            let at = s.late.map(|w| crate::style::seconds(w).map_err(|m| format!("does=\"{}\": {m}", s.deed))).transpose()?;
            match (at, stops.last()) {
                (None, Some(_)) => return Err(format!("does=\"{}\" needs its time, like {} at 1s: only the first pose is there from the start", s.deed, s.name)),
                (Some(at), last) => {
                    let free = last.map_or(0.0, |l| l.1);
                    if at < free + 0.15 && last.is_some() {
                        return Err(format!("does=\"{}\" is at {at:.2}s, and the pose before it is reached at {free:.2}s. A hand needs 0.15s or more from one pose to the next", s.deed));
                    }
                    if last.is_none() && at > 0.0 {
                        stops.push((0, 0.0, 0.0));
                    }
                    stops.push((pose, at, s.long.unwrap_or(TIME).min((at - free).max(0.0))));
                }
                (None, None) => stops.push((pose, 0.0, 0.0)),
            }
        }
        if stops.is_empty() {
            return Err(told());
        }
        if about.is_some() && !stops.iter().any(|s| s.0 == HOLD) {
            return Err("thick does nothing without does=\"hold\"".into());
        }
        let (i, k) = grip(thick(about, size)?);
        let s = shape();
        let held = (0..BONES).map(|b| between(s.poses[HOLD + i][b], s.poses[HOLD + i + 1][b], k)).collect();
        Ok(Palm { stops, left, size, held })
    }

    pub fn moves(&self) -> bool {
        self.stops.len() > 1
    }

    fn pose(&self, k: usize) -> &[Q] {
        if k == HOLD { &self.held } else { &shape().poses[k] }
    }

    fn bent(&self, t: f64) -> Vec<Q> {
        let next = self.stops.partition_point(|x| x.1 <= t);
        let was = self.stops[next.saturating_sub(1)].0;
        let Some((to, at, long)) = self.stops.get(next).copied().filter(|_| next > 0) else { return self.pose(was).to_vec() };
        let u = 1.0 - (at - t) / long.max(1e-6);
        if u <= 0.0 {
            return self.pose(was).to_vec();
        }
        (0..BONES).map(|b| {
            let finger = b / 3;
            let (from, till) = match (CROSSED[was], CROSSED[to]) {
                (false, true) => if finger == 0 { (0.35, 1.0) } else { (0.05 * (4 - finger) as f64, 0.66 + 0.05 * (4 - finger) as f64) },
                (true, _) => if finger == 0 { (0.0, 0.62) } else { (0.2 + 0.03 * finger as f64, 0.88 + 0.03 * finger as f64) },
                _ => (0.03 * finger as f64, 0.88 + 0.03 * finger as f64),
            };
            let k = ((u - from) / (till - from)).clamp(0.0, 1.0) as f32;
            between(self.pose(was)[b], self.pose(to)[b], k * k * k * (k * (k * 6.0 - 15.0) + 10.0))
        }).collect()
    }

    fn points(&self, t: f64) -> Vec<V> {
        let s = shape();
        let own = self.bent(t);
        let mut world: Vec<(Q, V)> = vec![([0.0, 0.0, 0.0, 1.0], [0.0; 3]); BONES + 1];
        for b in 0..BONES {
            let up = if b % 3 == 0 { world[BONES] } else { world[b - 1] };
            let q = joint(up.0, own[b]);
            let head = plus(turned(up.0, s.heads[b]), up.1);
            world[b] = (q, less(head, turned(q, s.heads[b])));
        }
        s.pos.iter().zip(&s.weights).map(|(p, w)| w.iter().fold([0.0; 3], |o, (b, k)| plus(o, times(plus(turned(world[*b as usize].0, *p), world[*b as usize].1), *k)))).collect()
    }

    pub fn bend(&self, t: f64) -> (Vec<V>, Vec<V>) {
        self.smooth(self.points(t))
    }

    fn smooth(&self, p: Vec<V>) -> (Vec<V>, Vec<V>) {
        let s = shape();
        let mid: Vec<V> = s.faces.iter().map(|f| middle(f.iter().map(|i| p[*i as usize]))).collect();
        let half: Vec<V> = s.edges.iter().map(|[a, b]| times(plus(p[*a as usize], p[*b as usize]), 0.5)).collect();
        let mut out: Vec<V> = p.iter().enumerate().map(|(i, v)| {
            let n = s.around[i].len() as f32;
            let f = middle(s.around[i].iter().map(|k| mid[*k as usize]));
            let e = middle(s.joined[i].iter().map(|k| half[*k as usize]));
            times(plus(plus(f, times(e, 2.0)), times(*v, n - 3.0)), 1.0 / n)
        }).collect();
        out.extend(half.iter().zip(&s.beside).map(|(h, f)| times(plus(times(*h, 2.0), plus(mid[f[0] as usize], mid[f[1] as usize])), 0.25)));
        out.extend(mid);
        let flip = if self.left { 1.0 } else { -1.0 };
        out.iter_mut().for_each(|v| *v = [v[0] * flip * self.size, v[1] * self.size, v[2] * self.size]);
        let mut nor = vec![[0.0; 3]; out.len()];
        for q in &s.quads {
            let [a, b, c, d] = q.map(|i| out[i as usize]);
            let n = times(cross(less(c, a), less(d, b)), flip);
            q.iter().for_each(|i| nor[*i as usize] = plus(nor[*i as usize], n));
        }
        nor.iter_mut().for_each(|n| *n = times(*n, 1.0 / n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12)));
        for i in &s.again {
            out.push(out[*i as usize]);
            nor.push(nor[*i as usize]);
        }
        (out, nor)
    }

    pub fn bulk(&self, t: f64) -> (V, V) {
        self.bend(t).0.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))))
    }

    pub fn mesh(&self) -> Mesh {
        let s = shape();
        let (pos, nor) = self.bend(0.0);
        let turn = |[a, b, c]: [u32; 3]| if self.left { [a, b, c] } else { [a, c, b] };
        let tri = s.tiles.iter().flat_map(|[a, b, c, d]| [turn([*a, *b, *c]), turn([*a, *c, *d])]).collect();
        let mats = vec![Mat { rough: 2.0 / 3.0, ..Mat::plain([0.6, 0.6, 0.6]) }];
        Mesh { uv: s.spread.clone(), pos, nor, tri, mats, tri_mat: vec![0; s.quads.len() * 2] }
    }
}

struct Sheets {
    side: u32,
    tone: Vec<[u8; 3]>,
    mark: Vec<[u8; 3]>,
}

fn both<A: Send, B: Send>(a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B + Send) -> (A, B) {
    if cfg!(target_arch = "wasm32") || crate::room::cores(std::thread::available_parallelism().map_or(1, |n| n.get())) < 2 {
        return (a(), b());
    }
    std::thread::scope(|s| {
        let a = s.spawn(a);
        let b = b();
        (a.join().unwrap_or_else(|e| std::panic::resume_unwind(e)), b)
    })
}

fn sheet(which: usize) -> (u32, Vec<[u8; 3]>) {
    let s = shape();
    let moved = u16::from_le_bytes([SKIN[2], SKIN[3]]) as usize;
    let mut at = 4 + s.again.len() * 2 + s.spread.len() * 4 + moved * 4;
    let mut next = || {
        let long = u32::from_le_bytes(std::array::from_fn(|i| SKIN[at + i])) as usize;
        at += 4 + long;
        &SKIN[at - long..at]
    };
    (0..which).for_each(|_| { next(); });
    let p = image::load_from_memory(next()).expect("the sheets of the skin open").to_rgb8();
    (p.width(), p.into_raw().as_chunks::<3>().0.to_vec())
}

fn sheets(filmed: bool) -> &'static Sheets {
    static KEPT: [OnceLock<Sheets>; 2] = [OnceLock::new(), OnceLock::new()];
    KEPT[filmed as usize].get_or_init(|| {
        let ((side, tone), (_, mark)) = both(|| sheet(1), || sheet(if filmed { 3 } else { 2 }));
        Sheets { side, tone, mark }
    })
}

fn relief() -> &'static (Arc<Tex>, Arc<Tex>) {
    static KEPT: OnceLock<(Arc<Tex>, Arc<Tex>)> = OnceLock::new();
    KEPT.get_or_init(|| {
        let ((side, form), s) = both(|| sheet(0), || sheets(true));
        let feel = || Tex::feel(side, side, form.iter().zip(&s.mark).map(|(f, m)| [f[2], 0, 255 - (m[2] as f32 * 0.45) as u8]).collect(), 1.0, 1.0);
        let bump = || Tex::bump(side, side, form.iter().map(|f| {
            let [x, y] = [f[0], f[1]].map(|v| v as f32 / 127.5 - 1.0);
            [f[0], f[1], (((1.0 - x * x - y * y).max(0.05).sqrt() + 1.0) * 127.5 + 0.5) as u8]
        }).collect(), 1.0);
        let (feel, bump) = both(feel, bump);
        (Arc::new(feel), Arc::new(bump))
    })
}

fn toned(skin: V, filmed: bool) -> Vec<[u8; 3]> {
    let light = 0.3 * skin[0] + 0.59 * skin[1] + 0.11 * skin[2];
    let mix = |a: V, b: V, k: f32| -> V { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) };
    let palm = mix(skin, [0.9, 0.68, 0.6], 0.1 + 0.95 * (1.0 - light).powi(2));
    let blood = if light > 0.5 { [1.0, 0.8, 0.87] } else { [1.1, 0.92, 0.92] };
    let bed = mix(skin, [0.93, 0.7, 0.66], 0.35 + 0.25 * (1.0 - light));
    let edge = mix(skin, [0.97, 0.91, 0.85], 0.75);
    let s = sheets(filmed);
    let paint = |from: usize, to: usize| s.tone[from..to].iter().zip(&s.mark[from..to]).map(|(t, m)| {
        let ([inner, red, bright], [nail, tip, fold]) = (t.map(|v| v as f32 / 255.0), m.map(|v| v as f32 / 255.0));
        let (red, bright) = (red * 3.03 - 1.0, 1.0 + (bright - 0.5) * 0.625);
        let flow = if red > 0.0 { mix([1.0; 3], blood, red) } else { mix([1.0; 3], [0.94, 1.0, 0.985], -red) };
        let deep = mix([1.0; 3], [0.5, 0.36, 0.32], fold * 0.8);
        let base = mix(skin, palm, inner);
        mix(std::array::from_fn(|i| base[i] * flow[i] * bright * deep[i]), mix(bed, edge, tip), nail).map(|v| (v * 255.0 + 0.5) as u8)
    }).collect::<Vec<[u8; 3]>>();
    let (half, all) = (s.tone.len() / 2, s.tone.len());
    let ((a, b), (c, d)) = both(|| both(|| paint(0, half / 2), || paint(half / 2, half)), || both(|| paint(half, half + half / 2), || paint(half + half / 2, all)));
    [a, b, c, d].concat()
}

pub fn dress(mat: &mut Mat, skin: V, filmed: bool) {
    static WORN: Mutex<Vec<((V, bool), Arc<Tex>)>> = Mutex::new(Vec::new());
    if filmed {
        let (feel, bump) = relief();
        (mat.feel, mat.bump) = (Some(feel.clone()), Some(bump.clone()));
    }
    let s = sheets(filmed);
    let mut worn = WORN.lock().unwrap_or_else(|e| e.into_inner());
    let known = worn.iter().find(|w| w.0 == (skin, filmed)).map(|w| w.1.clone());
    let paint = known.unwrap_or_else(|| {
        let px = crate::world::levels(s.side, s.side, toned(skin, filmed));
        let made = Arc::new(Tex { w: s.side, h: s.side, px: Ink::small(Arc::new(px), [1.0; 3]), a: None });
        worn.truncate(3);
        worn.insert(0, ((skin, filmed), made.clone()));
        made
    });
    mat.texture = Some(paint);
}

const FOLDS: [[f32; 6]; 11] = [
    [0.66, 0.5, 0.07, 0.05, 1.3, 0.05],
    [0.74, 3.4, -0.09, 0.055, 1.5, 0.07],
    [0.84, 1.9, 0.12, 0.05, 1.2, 0.075],
    [0.87, 5.2, -0.06, 0.06, 1.6, 0.08],
    [0.98, 0.2, -0.13, 0.055, 1.4, 0.1],
    [1.03, 2.9, 0.08, 0.06, 1.7, 0.11],
    [1.14, 4.6, 0.11, 0.055, 1.3, 0.12],
    [1.17, 1.2, -0.07, 0.06, 1.6, 0.12],
    [1.29, 3.0, -0.1, 0.06, 1.7, 0.13],
    [1.33, 5.9, 0.09, 0.06, 1.6, 0.13],
    [1.45, 1.7, 0.1, 0.06, 1.8, 0.13],
];

pub fn sleeve(size: f32, left: bool) -> Mesh {
    const DOWN: V = [-0.051, -0.968, 0.244];
    const WIDE: V = [0.9986, -0.0525, 0.0];
    const DEEP: V = [0.0128, 0.2439, 0.9697];
    let cuts: Vec<(f32, f32)> = [(0.34, 0.9), (0.225, 0.93), (0.205, 0.96), (0.2, 0.995), (0.21, 1.03), (0.235, 1.045), (0.3, 1.05), (0.42, 1.055), (0.45, 1.05), (0.46, 1.03), (0.47, 1.035)].into_iter()
        .chain((1..=80).map(|k| 0.47 + k as f32 * 0.015).map(|x| (x, 1.04 + (x - 0.47) * 0.16))).chain([(1.7, 1.2), (1.71, 0.6), (1.71, 0.0)]).collect();
    let flip = if left { 1.0 } else { -1.0 };
    let mut pos: Vec<V> = vec![];
    for (x, r) in &cuts {
        for k in 0..ROUND {
            let a = k as f32 / ROUND as f32 * std::f32::consts::TAU;
            let loose = if *r < 1.0 { 0.0 } else { ((x - 0.47) / 0.3).clamp(0.0, 1.0) };
            let fold = loose * FOLDS.iter().map(|[at, side, lean, wide, reach, high]| {
                let turn = (a - side + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                let off = (x - at - lean * turn - 0.02 * (turn * 2.3 + side).sin()) / wide;
                let edge = (1.0 - (turn / reach).powi(2)).max(0.0);
                0.45 * high * edge * edge * if off > 0.0 { (-off * off * 0.45).exp() } else { (-off * off * 1.8).exp() }
            }).sum::<f32>();
            let (u, v) = (0.166 * a.cos() * (r + fold), 0.156 * a.sin() * (r + fold) + 0.03);
            let p = plus(plus(times(DOWN, *x), times(WIDE, u)), times(DEEP, v));
            pos.push([p[0] * flip * size, p[1] * size, p[2] * size]);
        }
    }
    let n = ROUND as u32;
    let mut tri = vec![];
    for r in 0..cuts.len() as u32 - 1 {
        for k in 0..n {
            let (a, b) = (r * n + k, r * n + (k + 1) % n);
            for t in [[a, b, b + n], [a, b + n, a + n]] {
                tri.push(if left { t } else { [t[0], t[2], t[1]] });
            }
        }
    }
    let mut nor = vec![[0.0; 3]; pos.len()];
    for t in &tri {
        let [a, b, c] = t.map(|i: u32| pos[i as usize]);
        let m = cross(less(b, a), less(c, a));
        t.iter().for_each(|i| nor[*i as usize] = plus(nor[*i as usize], m));
    }
    nor.iter_mut().for_each(|n| *n = times(*n, 1.0 / n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12)));
    Mesh { uv: vec![[0.0; 2]; pos.len()], pos, nor, tri_mat: vec![0; tri.len()], tri, mats: vec![Mat::plain([0.6, 0.6, 0.6])] }
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>) -> String {
    let mut out = String::with_capacity(src.len() + 512);
    let mut rest = src;
    while let Some(i) = rest.find("<hand") {
        let Some(end) = crate::parts::tag_end(&rest[i..]).map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let whole = !rest[i + 5..].starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>');
        if whole || out.matches("<world").count() <= out.matches("</world").count() || out.matches("<skin").count() > out.matches("</skin").count() {
            out.push_str(&rest[i..=end]);
            rest = &rest[end + 1..];
            continue;
        }
        let attrs = rest[i + 5..end].trim_end_matches('/');
        let own = crate::parts::attrs(attrs);
        let given = |k: &str| own.get(k).map(|v| &**v);
        let tone = |k: &str, usual: &str| {
            let v = given(k).unwrap_or(usual);
            const SKINS: [&str; 6] = ["#f0d0bf", "#dfb49d", "#bf917a", "#9c735c", "#6f5142", "#4c352b"];
            let own = v.trim().parse::<usize>().ok().and_then(|n| SKINS.get(n.wrapping_sub(1))).copied();
            let read = if k == "skin" { crate::people::tone(own.unwrap_or(v)) } else { crate::style::color(v).map_err(|m| format!("{k}: {m}")) };
            read.map(|c| {
                let c = c.to_rgba8();
                format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
            })
        };
        let alone = rest[..end].ends_with('/');
        let close = rest[end + 1..].find("</hand>").filter(|c| !alone && !rest[end + 1..end + 1 + c].contains("<hand"));
        let inner = close.map_or("", |c| &rest[end + 1..end + 1 + c]);
        let made = tone("skin", "3").and_then(|skin| Ok((skin, tone("sleeve", "#e4572e")?))).and_then(|(skin, sleeve)| {
            let inner = inner.trim();
            if let Some(k) = ["x", "y"].into_iter().find(|k| given(k).is_some()) {
                return Err(format!("{k}= does nothing on a hand in a <world>: its wrist stands at pos=\"0 0 0\""));
            }
            let size = given("size").unwrap_or("1");
            let long = size.trim().parse::<f32>().ok().filter(|s| *s > 0.0).ok_or(format!("size=\"{size}\" is the length from the wrist to the tip of the middle finger, in units, like size=\"1\""))?;
            let side = given("side").map_or(String::new(), |s| format!(" side=\"{s}\""));
            let does = given("does").map_or(String::new(), |s| format!(" does=\"{s}\""));
            let about = given("thick").map_or(String::new(), |s| format!(" thick=\"{s}\""));
            let holds = given("does").is_some_and(|d| d.split([',', ';']).any(|d| d.split_whitespace().next() == Some("hold")));
            if !inner.is_empty() && !holds {
                return Err("only a hand that holds has something inside: <hand does=\"hold\" thick=\"0.3\"><mesh shape=\"cylinder\" size=\"0.3 0.9\"/></hand>".into());
            }
            let held = if inner.is_empty() { String::new() } else {
                let k = thick(given("thick"), long)?;
                let (i, u) = grip(k);
                let up = GRIPS[i].1 + (GRIPS[i + 1].1 - GRIPS[i].1) * u;
                format!("<group pos=\"0 {:.4} {:.4}\" turn=\"0 0 {}\">{inner}</group>", up * long, (FRONT + k / 2.0) * long, if given("side").map(str::trim) == Some("left") { 90 } else { -90 })
            };
            let kept: String = own.iter().filter(|(k, _)| !["skin", "sleeve", "size", "side", "does", "thick"].contains(&&**k)).map(|(k, v)| format!(" {k}=\"{}\"", v.replace('"', "&quot;"))).collect();
            Ok(format!("<group{kept}><mesh shape=\"hand\" size=\"{size}\"{side}{does}{about} color=\"{skin}\" surface=\"skin\" grain=\"{:.4}\"></mesh><mesh shape=\"sleeve\" size=\"{size}\"{side} color=\"{sleeve}\" surface=\"fabric\" grain=\"0.45\"></mesh>{held}</group>", long * PORES))
        });
        match made {
            Ok(x) => out += &x,
            Err(m) => bad.push(("<hand>".into(), m)),
        }
        rest = &rest[end + 1 + close.map_or(0, |c| c + 7)..];
    }
    out + rest
}
