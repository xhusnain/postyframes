use crate::mouth::{Face, Speech};
use crate::figure::{Bone, M};
use crate::world::{Ink, Mat, Mesh, Tex, lin};
use std::path::Path;
use std::sync::Arc;

pub const MAKER: &str = "postyframes object";

type V3 = [f32; 3];
type M4 = [[f32; 4]; 4];

const ONE: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

fn mm(a: &M4, b: &M4) -> M4 {
    let mut o = [[0.0; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            o[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    o
}

fn trs(t: V3, q: [f32; 4], s: V3) -> M4 {
    let [x, y, z, w] = q;
    [
        [(1.0 - 2.0 * (y * y + z * z)) * s[0], 2.0 * (x * y + z * w) * s[0], 2.0 * (x * z - y * w) * s[0], 0.0],
        [2.0 * (x * y - z * w) * s[1], (1.0 - 2.0 * (x * x + z * z)) * s[1], 2.0 * (y * z + x * w) * s[1], 0.0],
        [2.0 * (x * z + y * w) * s[2], 2.0 * (y * z - x * w) * s[2], (1.0 - 2.0 * (x * x + y * y)) * s[2], 0.0],
        [t[0], t[1], t[2], 1.0],
    ]
}

fn point(m: &M4, v: V3) -> V3 {
    [0, 1, 2].map(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2] + m[3][r])
}

fn dir(m: &M4, v: V3) -> V3 {
    [0, 1, 2].map(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2])
}

fn unit(a: V3) -> V3 {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l > 1e-9 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 1.0, 0.0] }
}

fn wide(m: &M4) -> M {
    std::array::from_fn(|r| std::array::from_fn(|c| m[c][r] as f64))
}

fn slim(m: &M) -> M4 {
    std::array::from_fn(|c| std::array::from_fn(|r| if r < 3 { m[r][c] as f32 } else if c == 3 { 1.0 } else { 0.0 }))
}

struct Node {
    name: String,
    parent: Option<usize>,
    t: V3,
    r: [f32; 4],
    s: V3,
    w: Vec<f32>,
}

struct Prim {
    node: usize,
    skin: Option<usize>,
    pos: Vec<V3>,
    nor: Vec<V3>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    targets: Vec<(Vec<V3>, Vec<V3>)>,
}

struct Skin {
    joints: Vec<usize>,
    inv: Vec<M4>,
}

#[derive(Clone, Copy)]
enum Prop {
    T,
    R,
    S,
    W,
}

struct Chan {
    node: usize,
    prop: Prop,
    times: Vec<f32>,
    vals: Vec<f32>,
    how: u8,
}

struct Anim {
    chans: Vec<Chan>,
    length: f32,
}

pub struct Rig {
    nodes: Vec<Node>,
    order: Vec<usize>,
    prims: Vec<Prim>,
    skins: Vec<Skin>,
    play: Vec<(Anim, f64)>,
    fit: (V3, f32),
    faces: Vec<(usize, usize, Face)>,
    head: Option<usize>,
    says: Option<Vec<(f64, f64)>>,
    pub speech: Speech,
}

fn sample(c: &Chan, t: f32) -> Vec<f32> {
    let keys = c.times.len();
    let per = if c.how == 2 { 3 } else { 1 };
    let n = c.vals.len() / (keys * per).max(1);
    let at = |k: usize, part: usize| -> &[f32] {
        let o = (k * per + part) * n;
        &c.vals[o..o + n]
    };
    let mid = if c.how == 2 { 1 } else { 0 };
    let after = c.times.partition_point(|x| *x <= t);
    if after == 0 {
        return at(0, mid).to_vec();
    }
    if after >= keys {
        return at(keys - 1, mid).to_vec();
    }
    let (i, j) = (after - 1, after);
    let dt = (c.times[j] - c.times[i]).max(1e-6);
    let s = ((t - c.times[i]) / dt).clamp(0.0, 1.0);
    let mut out: Vec<f32> = match c.how {
        1 => at(i, 0).to_vec(),
        2 => {
            let (s2, s3) = (s * s, s * s * s);
            let (v0, b0, a1, v1) = (at(i, 1), at(i, 2), at(j, 0), at(j, 1));
            (0..n).map(|k| (2.0 * s3 - 3.0 * s2 + 1.0) * v0[k] + (s3 - 2.0 * s2 + s) * dt * b0[k] + (-2.0 * s3 + 3.0 * s2) * v1[k] + (s3 - s2) * dt * a1[k]).collect()
        }
        _ => {
            let (a, b) = (at(i, 0), at(j, 0));
            if matches!(c.prop, Prop::R) {
                let sign = if (0..4).map(|k| a[k] * b[k]).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
                (0..n).map(|k| a[k] + (sign * b[k] - a[k]) * s).collect()
            } else {
                (0..n).map(|k| a[k] + (b[k] - a[k]) * s).collect()
            }
        }
    };
    if matches!(c.prop, Prop::R) && out.len() == 4 {
        let l = out.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        out.iter_mut().for_each(|v| *v /= l);
    }
    out
}

fn turned(r: [f32; 4], by: [f64; 3]) -> [f32; 4] {
    let half = by.map(|a| (a.to_radians() / 2.0) as f32);
    let axis = |i: usize| {
        let mut q = [0.0, 0.0, 0.0, half[i].cos()];
        q[i] = half[i].sin();
        q
    };
    let times = |a: [f32; 4], b: [f32; 4]| [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ];
    times(times(times(r, axis(1)), axis(0)), axis(2))
}

impl Rig {
    fn locals(&self, a: &Anim, tt: f64) -> Vec<(V3, [f32; 4], V3, Vec<f32>)> {
        let mut local: Vec<(V3, [f32; 4], V3, Vec<f32>)> = self.nodes.iter().map(|n| (n.t, n.r, n.s, n.w.clone())).collect();
        let tt = if a.length > 0.0 { (tt as f32).rem_euclid(a.length) } else { 0.0 };
        for c in &a.chans {
            let v = sample(c, tt);
            let l = &mut local[c.node];
            match c.prop {
                Prop::T if v.len() == 3 => l.0 = [v[0], v[1], v[2]],
                Prop::R if v.len() == 4 => l.1 = [v[0], v[1], v[2], v[3]],
                Prop::S if v.len() == 3 => l.2 = [v[0], v[1], v[2]],
                Prop::W => l.3 = v,
                _ => {}
            }
        }
        local
    }

    fn raw(&self, t: f64, clock: &dyn Fn(f64) -> f64, bend: Option<&dyn Fn(&mut [M])>) -> (Vec<V3>, Vec<V3>) {
        let fade = 0.4;
        let now = self.play.iter().rposition(|p| p.1 <= t).unwrap_or(0);
        let local: Vec<(V3, [f32; 4], V3, Vec<f32>)> = match self.play.get(now) {
            None => self.nodes.iter().map(|n| (n.t, n.r, n.s, n.w.clone())).collect(),
            Some((a, start)) => {
                let here = self.locals(a, clock(t) - clock(*start));
                match (now.checked_sub(1).and_then(|k| self.play.get(k)), t - start) {
                    (Some((b, from)), gone) if gone < fade => {
                        let was = self.locals(b, clock(t) - clock(*from));
                        let k = (gone / fade) as f32;
                        let k = k * k * (3.0 - 2.0 * k);
                        let mix = |x: V3, y: V3| [0, 1, 2].map(|i| x[i] + (y[i] - x[i]) * k);
                        was.into_iter()
                            .zip(here)
                            .map(|(p, q)| {
                                let sign = if (0..4).map(|i| p.1[i] * q.1[i]).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
                                let r = [0, 1, 2, 3].map(|i| p.1[i] + (sign * q.1[i] - p.1[i]) * k);
                                let l = r.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
                                let w = (0..p.3.len().max(q.3.len())).map(|i| {
                                    let (a, b) = (p.3.get(i).copied().unwrap_or(0.0), q.3.get(i).copied().unwrap_or(0.0));
                                    a + (b - a) * k
                                }).collect();
                                (mix(p.0, q.0), r.map(|v| v / l), mix(p.2, q.2), w)
                            })
                            .collect()
                    }
                    _ => here,
                }
            }
        };
        let mut local = local;
        if !self.speech.bits.is_empty() {
            for (node, k, face) in &self.faces {
                let w = &mut local[*node].3;
                if w.len() <= *k {
                    w.resize(k + 1, 0.0);
                }
                w[*k] = self.speech.weight(*face, t) as f32;
            }
            if let Some(h) = self.head {
                let r = &mut local[h].1;
                *r = turned(*r, self.speech.sway(t));
            }
        }
        let mut world = vec![ONE; self.nodes.len()];
        for &i in &self.order {
            let m = trs(local[i].0, local[i].1, local[i].2);
            world[i] = match self.nodes[i].parent {
                Some(p) => mm(&world[p], &m),
                None => m,
            };
        }
        if let Some(bend) = bend {
            let mut all: Vec<M> = world.iter().map(wide).collect();
            bend(&mut all);
            world = all.iter().map(slim).collect();
        }
        let joints: Vec<Vec<M4>> = self.skins.iter().map(|s| s.joints.iter().zip(&s.inv).map(|(j, inv)| mm(&world[*j], inv)).collect()).collect();
        let (mut pos, mut nor) = (vec![], vec![]);
        for p in &self.prims {
            let w = &local[p.node].3;
            for v in 0..p.pos.len() {
                let (mut q, mut n) = (p.pos[v], p.nor[v]);
                for (k, (tp, tn)) in p.targets.iter().enumerate() {
                    let wk = w.get(k).copied().unwrap_or(0.0);
                    if wk != 0.0 {
                        if let Some(d) = tp.get(v) {
                            q = [q[0] + d[0] * wk, q[1] + d[1] * wk, q[2] + d[2] * wk];
                        }
                        if let Some(d) = tn.get(v) {
                            n = [n[0] + d[0] * wk, n[1] + d[1] * wk, n[2] + d[2] * wk];
                        }
                    }
                }
                let m = match p.skin.and_then(|s| joints.get(s)) {
                    Some(js) if v < p.joints.len() && v < p.weights.len() => {
                        let mut m = [[0.0; 4]; 4];
                        for k in 0..4 {
                            let wk = p.weights[v][k];
                            if let Some(j) = js.get(p.joints[v][k] as usize).filter(|_| wk != 0.0) {
                                for c in 0..4 {
                                    for r in 0..4 {
                                        m[c][r] += j[c][r] * wk;
                                    }
                                }
                            }
                        }
                        m
                    }
                    _ => world[p.node],
                };
                pos.push(point(&m, q));
                nor.push(unit(dir(&m, n)));
            }
        }
        (pos, nor)
    }

    pub fn speak(&mut self, words: &[(String, f64, f64)], lang: &str) -> Result<(), String> {
        let Some(spans) = &self.says else { return Ok(()) };
        self.speech = Speech::new(&crate::mouth::within(words, spans), lang);
        if self.speech.bits.is_empty() { Err("nobody speaks at that time. says= follows the words of a <voice> in this scene".into()) } else { Ok(()) }
    }

    pub fn moves(&self) -> bool {
        !self.play.is_empty()
    }

    pub fn stop(&mut self) {
        self.play.clear();
    }

    pub fn fit(&self) -> (V3, f32) {
        self.fit
    }

    pub fn bones(&self) -> Vec<Bone> {
        let mut world = vec![ONE; self.nodes.len()];
        for &i in &self.order {
            let n = &self.nodes[i];
            let m = trs(n.t, n.r, n.s);
            world[i] = n.parent.map_or(m, |p| mm(&world[p], &m));
        }
        let mut turn = vec![usize::MAX; self.nodes.len()];
        self.order.iter().enumerate().for_each(|(k, i)| turn[*i] = k);
        let above = |i: usize, p: usize| turn[p] < turn[i];
        let mut out: Vec<Bone> = self.nodes.iter().zip(&world).enumerate().map(|(i, (n, m))| Bone { name: n.name.clone(), parent: n.parent.filter(|p| above(i, *p)), at: wide(m), skin: vec![] }).collect();
        for p in &self.prims {
            let skin = p.skin.and_then(|s| self.skins.get(s));
            for (v, at) in p.pos.iter().enumerate() {
                let (who, at) = match (skin, p.joints.get(v), p.weights.get(v)) {
                    (Some(s), Some(j), Some(w)) => {
                        let k = (0..4).fold(0, |a, b| if w[b] > w[a] { b } else { a });
                        let Some(i) = s.joints.get(j[k] as usize) else { continue };
                        (*i, point(&mm(&world[*i], &s.inv[j[k] as usize]), *at))
                    }
                    _ => (p.node, point(&world[p.node], *at)),
                };
                out[who].skin.push(at.map(f64::from));
            }
        }
        out
    }

    pub fn pose(&self, t: f64, clock: &dyn Fn(f64) -> f64, bend: Option<&dyn Fn(&mut [M])>) -> (Vec<V3>, Vec<V3>) {
        let (mut pos, nor) = self.raw(t, clock, bend);
        let (mid, k) = self.fit;
        for p in &mut pos {
            *p = [(p[0] - mid[0]) * k, (p[1] - mid[1]) * k, (p[2] - mid[2]) * k];
        }
        (pos, nor)
    }
}

pub fn credit(glb: &[u8]) -> Option<String> {
    let n = u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?) as usize;
    let doc: serde_json::Value = serde_json::from_slice(glb.get(20..20 + n)?).ok()?;
    (doc["asset"]["generator"] == MAKER).then(|| doc["asset"]["copyright"].as_str().map(str::to_string)).flatten()
}

pub fn full(glb: &[u8]) -> bool {
    text_of(glb).is_some_and(|t| t["asset"]["extras"]["pictures"] == "all")
}

type Raw = Option<Arc<Vec<[u8; 3]>>>;

fn dots(img: &gltf::image::Data) -> Option<(Vec<[u8; 3]>, Option<Vec<u8>>)> {
    use gltf::image::Format::*;
    let (parts, wide) = match img.format {
        R8 => (1, 1),
        R8G8 => (2, 1),
        R8G8B8 => (3, 1),
        R8G8B8A8 => (4, 1),
        R16 => (1, 2),
        R16G16 => (2, 2),
        R16G16B16 => (3, 2),
        R16G16B16A16 => (4, 2),
        _ => return None,
    };
    let high = if wide == 2 && cfg!(target_endian = "little") { 1 } else { 0 };
    let each = || img.pixels.chunks_exact(parts * wide);
    let color = each().map(|c| [0, 1, 2].map(|i| c[if parts < 3 { 0 } else { i } * wide + high])).collect();
    Some((color, (parts % 2 == 0).then(|| each().map(|c| c[(parts - 1) * wide + high]).collect())))
}

fn raw(img: &gltf::image::Data) -> Raw {
    Some(Arc::new(crate::world::levels(img.width, img.height, dots(img)?.0)))
}

fn text_of(bytes: &[u8]) -> Option<serde_json::Value> {
    if !bytes.starts_with(b"glTF") {
        return serde_json::from_slice(bytes).ok();
    }
    let n = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
    serde_json::from_slice(bytes.get(20..20 + n)?).ok()
}

pub fn left(dir: &Path, src: &str, filmed: bool) -> Vec<String> {
    let bytes = match src.strip_prefix("object:") {
        Some(name) => crate::objects::read(dir, name).ok().map(|b| b.to_vec()),
        None => crate::film::fetch(dir, src).ok().map(|b| b.to_vec()),
    };
    let Some(text) = bytes.as_deref().and_then(text_of) else { return vec![] };
    let all = text["materials"].as_array().cloned().unwrap_or_default();
    let felt = |m: &serde_json::Value| m["pbrMetallicRoughness"]["metallicRoughnessTexture"].clone();
    let named = |m: &serde_json::Value, i: usize| m["name"].as_str().filter(|n| !n.is_empty()).map_or(format!("material {}", i + 1), |n| format!("material \"{n}\""));
    let mut out = vec![];
    if !filmed && all.iter().any(|m| felt(m).is_object() || m["normalTexture"].is_object()) {
        out.push(format!("{src} brings pictures of how rough, metallic and uneven its surface is, and this world does not use them: write finish=\"filmed\" on the <world>, then it looks as its maker meant it"));
    }
    for (i, m) in all.iter().enumerate() {
        let lead = crate::light::lead(m);
        let other = |t: &serde_json::Value| filmed && t.is_object() && Some(crate::light::shift(t)) != lead;
        let mut lost = vec![];
        if other(&felt(m)) {
            lost.push("its picture of roughness and metal lies otherwise than its colours, so one average is used");
        }
        if other(&m["normalTexture"]) {
            lost.push("its picture of the relief lies otherwise than its colours, so the surface is smooth");
        }
        if m["emissiveTexture"].is_object() && m["emissiveFactor"].as_array().is_some_and(|v| v.iter().any(|x| x.as_f64().unwrap_or(0.0) > 0.0)) {
            lost.push("its picture of what glows is not drawn; a <light> at that place helps");
        }
        if !filmed && m["extensions"]["KHR_materials_transmission"]["transmissionFactor"].as_f64().unwrap_or(0.0) > 0.3 && m["alphaMode"] != "BLEND" {
            lost.push("it is glass and is drawn solid; finish=\"filmed\" on the <world> makes it clear");
        }
        out.extend(lost.into_iter().map(|l| format!("{src}, {}: {l}", named(m, i))));
    }
    out
}

fn texture(img: &gltf::image::Data, kept: &mut Raw, tint: [f32; 4], holes: bool) -> Option<Arc<Tex>> {
    if kept.is_none() {
        *kept = raw(img);
    }
    let px = Ink::small(kept.clone()?, [tint[0], tint[1], tint[2]]);
    let a = if holes { dots(img)?.1 } else { None };
    Some(Arc::new(Tex { w: img.width, h: img.height, px, a }))
}

pub fn load(dir: &Path, src: &str, play: Option<&str>, own: bool, alive: bool, rich: bool, says: Option<&str>, paint: Option<[f32; 3]>) -> Result<(Mesh, Option<Rig>, f32), String> {
    let read = |e: gltf::Error| format!("the model \"{src}\" can't be read: {}", crate::unpack::why(&e.to_string()).unwrap_or(e.to_string()));
    let bytes = match src.strip_prefix("object:") {
        Some(name) => crate::objects::read(dir, name)?,
        None => crate::film::fetch(dir, src)?,
    };
    let broken = |m: String| format!("the model \"{src}\" can't be read: {m}");
    let bytes = if bytes.starts_with(b"glTF") { crate::unpack::opened(bytes).map_err(broken)? } else { crate::unpack::gathered(&bytes, src, &|u| crate::film::fetch(dir, u)).map_err(broken)? };
    let text = text_of(&bytes);
    let (doc, buffers, mut images) = gltf::import_slice(bytes).map_err(read)?;
    let painted = paint.map(|to| crate::paint::paint(&doc, &buffers, &mut images, to)).transpose().map_err(|m| format!("paint on \"{src}\": {m}"))?.unwrap_or_default();
    let text = text.unwrap_or_default();
    let said = |m: &gltf::Material| m.index().map_or(&serde_json::Value::Null, |i| &text["materials"][i]);
    let ours = doc.as_json().asset.generator.as_deref() == Some(MAKER);
    let mut kept: Vec<Raw> = vec![None; images.len()];
    let mut mats: Vec<Mat> = doc
        .materials()
        .map(|m| {
            let p = m.pbr_metallic_roughness();
            let f = p.base_color_factor();
            let f = m.index().and_then(|i| painted.get(&i)).map_or(f, |c| [c[0], c[1], c[2], f[3]]);
            let tint = if ours { f } else { [lin(f[0]), lin(f[1]), lin(f[2]), f[3]] };
            let said = said(&m);
            let dense = || p.metallic_factor() * p.metallic_roughness_texture().and_then(|t| dots(images.get(t.texture().source().index())?)).map_or(1.0, |d| d.0.iter().map(|c| c[2] as f32).sum::<f32>() / (d.0.len().max(1) as f32 * 255.0));
            let pane = rich && crate::light::pane(said) && p.base_color_texture().is_none_or(|t| images.get(t.texture().source().index()).and_then(dots).is_none_or(|d| d.1.is_none_or(|a| a.iter().all(|v| *v > 247))));
            let through = said["extensions"]["KHR_materials_transmission"]["transmissionFactor"].as_f64().filter(|v| rich && *v > 0.3 && m.alpha_mode() != gltf::material::AlphaMode::Blend && dense() < 0.5).or(pane.then_some(1.0));
            let tint = if pane { [1.0; 4] } else { tint };
            let (cut, blend) = match m.alpha_mode() {
                _ if through.is_some() => (None, true),
                gltf::material::AlphaMode::Mask => (Some(m.alpha_cutoff().unwrap_or(0.5)), false),
                gltf::material::AlphaMode::Blend => (None, true),
                _ => (None, false),
            };
            let tex = p.base_color_texture().filter(|_| !pane).map(|t| t.texture().source().index()).and_then(|k| texture(images.get(k)?, &mut kept[k], tint, blend || cut.is_some()));
            let lead = crate::light::lead(said);
            let same = |t: &serde_json::Value| Some(crate::light::shift(t)) == lead;
            let (mut metal, mut rough, mut feel, mut bump) = (p.metallic_factor(), p.roughness_factor(), None, None);
            if through.is_some() {
                metal = 0.0;
            } else if rich || ours {
                let taken = |k: usize| images.get(k).and_then(|i| Some((i.width, i.height, dots(i)?.0)));
                let felt = p.metallic_roughness_texture().and_then(|t| taken(t.texture().source().index()));
                let open = m.occlusion_texture().filter(|_| same(&said["occlusionTexture"])).and_then(|t| taken(t.texture().source().index()));
                let fits = felt.is_none() || same(&said["pbrMetallicRoughness"]["metallicRoughnessTexture"]);
                if rich && fits && let Some((w, h, _)) = felt.as_ref().or(open.as_ref()) {
                    let px = (0..*h).flat_map(|y| (0..*w).map(move |x| (x, y))).map(|(x, y)| {
                        let near = |(a, b, px): &(u32, u32, Vec<[u8; 3]>)| px[((y as u64 * *b as u64 / *h as u64) * *a as u64 + x as u64 * *a as u64 / *w as u64) as usize];
                        let q = felt.as_ref().map_or([255; 3], near);
                        [q[1], q[2], open.as_ref().map_or(255, |o| near(o)[0])]
                    });
                    feel = Some(Arc::new(Tex::feel(*w, *h, px.collect(), rough, metal)));
                }
                if let Some((.., px)) = &felt {
                    let n = px.len().max(1) as f64 * 255.0;
                    let (r, b) = px.iter().fold((0.0, 0.0), |s, c| (s.0 + c[1] as f64, s.1 + c[2] as f64));
                    (rough, metal) = (rough * (r / n) as f32, metal * (b / n) as f32);
                }
                if let Some(t) = m.normal_texture().filter(|_| rich && same(&said["normalTexture"])) {
                    bump = images.get(t.texture().source().index()).and_then(|i| Some(Arc::new(Tex::bump(i.width, i.height, dots(i)?.0, t.scale()))));
                }
            }
            Mat { color: [tint[0], tint[1], tint[2]], texture: tex, metal: metal.clamp(0.0, 1.0), rough: rough.clamp(0.0, 1.0), alpha: if let Some(v) = through { 1.0 - 0.75 * v.min(1.0) as f32 } else if blend { tint[3] } else { 1.0 }, cut, blend, glow: ours && m.emissive_factor().iter().any(|v| *v > 0.0), screen: None, feel, bump }
        })
        .collect();
    let plain = mats.len();
    mats.push(Mat::plain([0.8, 0.8, 0.8]));
    let mut nodes: Vec<Node> = doc
        .nodes()
        .map(|n| {
            let (t, r, s) = n.transform().decomposed();
            let w = n.weights().or_else(|| n.mesh().and_then(|m| m.weights())).map(|w| w.to_vec()).unwrap_or_default();
            Node { name: n.name().unwrap_or("").to_string(), parent: None, t, r, s, w }
        })
        .collect();
    for n in doc.nodes() {
        for c in n.children() {
            nodes[c.index()].parent = Some(n.index());
        }
    }
    let scene = doc.default_scene().or_else(|| doc.scenes().next()).ok_or("the model has no scene")?;
    let mut order = vec![];
    let mut stack: Vec<gltf::Node> = scene.nodes().collect();
    stack.reverse();
    while let Some(n) = stack.pop() {
        if order.contains(&n.index()) {
            continue;
        }
        order.push(n.index());
        let mut kids: Vec<gltf::Node> = n.children().collect();
        kids.reverse();
        stack.extend(kids);
    }
    let mut mesh = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![], tri_mat: vec![] };
    let mut prims = vec![];
    let skinned = doc.skins().count() > 0;
    for &i in &order {
        let n = doc.nodes().nth(i).ok_or("bad node")?;
        let Some(m) = n.mesh() else { continue };
        for p in m.primitives() {
            if p.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let r = p.reader(|b| Some(&buffers[b.index()]));
            let Some(pos) = r.read_positions() else { continue };
            let pos: Vec<V3> = pos.collect();
            let base = mesh.uv.len() as u32;
            let count = pos.len();
            let tri: Vec<[u32; 3]> = match r.read_indices() {
                Some(ix) => ix.into_u32().collect::<Vec<_>>().chunks_exact(3).filter(|c| c.iter().all(|v| (*v as usize) < count)).map(|c| [c[0], c[1], c[2]]).collect(),
                None => (0..count as u32 / 3).map(|k| [3 * k, 3 * k + 1, 3 * k + 2]).collect(),
            };
            let nor: Vec<V3> = match r.read_normals() {
                Some(nn) => nn.collect(),
                None => {
                    let mut acc = vec![[0.0f32; 3]; count];
                    for t in &tri {
                        let [a, b, c] = t.map(|k| pos[k as usize]);
                        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                        let f = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                        for k in t {
                            let s = &mut acc[*k as usize];
                            *s = [s[0] + f[0], s[1] + f[1], s[2] + f[2]];
                        }
                    }
                    acc.into_iter().map(unit).collect()
                }
            };
            let (moved, set) = crate::light::lead(said(&p.material())).unwrap_or(crate::light::UNMOVED);
            match r.read_tex_coords(set as u32) {
                Some(t) => mesh.uv.extend(t.into_f32().map(|v| if moved == crate::light::UNMOVED.0 { v } else { crate::light::place(moved, v) }).take(count).chain(std::iter::repeat([0.0, 0.0])).take(count)),
                None => mesh.uv.extend(std::iter::repeat_n([0.0, 0.0], count)),
            }
            let mi = p.material().index().unwrap_or(plain) as u16;
            mesh.tri_mat.extend(std::iter::repeat_n(mi, tri.len()));
            mesh.tri.extend(tri.iter().map(|t| [base + t[0], base + t[1], base + t[2]]));
            let skin = n.skin().map(|s| s.index());
            let joints = if skin.is_some() { r.read_joints(0).map(|j| j.into_u16().collect()).unwrap_or_default() } else { vec![] };
            let weights = if skin.is_some() { r.read_weights(0).map(|w| w.into_f32().collect()).unwrap_or_default() } else { vec![] };
            let targets = r.read_morph_targets().map(|(tp, tn, _)| (tp.map(|x| x.collect()).unwrap_or_default(), tn.map(|x| x.collect()).unwrap_or_default())).collect();
            prims.push(Prim { node: i, skin, pos, nor, joints, weights, targets });
        }
    }
    if mesh.tri.is_empty() {
        return Err(format!("the model \"{src}\" has no triangles"));
    }
    mesh.mats = mats;
    let skins = doc
        .skins()
        .map(|s| {
            let joints: Vec<usize> = s.joints().map(|j| j.index()).collect();
            let inv: Vec<M4> = s.reader(|b| Some(&buffers[b.index()])).read_inverse_bind_matrices().map(|m| m.collect()).unwrap_or_default();
            let inv = (0..joints.len()).map(|k| inv.get(k).copied().unwrap_or(ONE)).collect();
            Skin { joints, inv }
        })
        .collect();
    let names: Vec<String> = doc.animations().enumerate().map(|(i, a)| a.name().map(str::to_string).unwrap_or(format!("{}", i + 1))).collect();
    let find = |w: &str| -> Result<usize, String> {
        names.iter().position(|n| n.eq_ignore_ascii_case(w)).or_else(|| w.parse::<usize>().ok().filter(|k| *k >= 1 && *k <= names.len()).map(|k| k - 1)).ok_or_else(|| {
            if names.is_empty() { format!("play=\"{w}\": this model has no animations") } else { format!("play=\"{w}\" is not one of its animations: {}", names.join(", ")) }
        })
    };
    let chosen: Vec<(usize, f64)> = match play.map(str::trim) {
        Some("none") => vec![],
        None | Some("") => if names.is_empty() { vec![] } else { vec![(0, 0.0)] },
        Some(list) => {
            let mut out = vec![];
            for (n, part) in list.split(',').map(str::trim).filter(|p| !p.is_empty()).enumerate() {
                let (name, at) = match part.rsplit_once(char::is_whitespace) {
                    Some((a, b)) if b.trim_end_matches('s').parse::<f64>().is_ok() => (a.trim(), b.trim_end_matches('s').parse::<f64>().unwrap_or(0.0)),
                    _ => (part, 0.0),
                };
                if n > 0 && at <= out.last().map_or(0.0, |x: &(usize, f64)| x.1) {
                    return Err(format!("play=\"{list}\": give each next animation a later start, like play=\"Run, Walk 6.5s\""));
                }
                out.push((find(name)?, if n == 0 { 0.0 } else { at }));
            }
            out
        }
    };
    let grab = |k: usize| doc.animations().nth(k).map(|a| {
        let chans: Vec<Chan> = a
            .channels()
            .filter_map(|c| {
                let r = c.reader(|b| Some(&buffers[b.index()]));
                let times: Vec<f32> = r.read_inputs()?.collect();
                let vals: Vec<f32> = match r.read_outputs()? {
                    gltf::animation::util::ReadOutputs::Translations(x) => x.flatten().collect(),
                    gltf::animation::util::ReadOutputs::Rotations(x) => x.into_f32().flatten().collect(),
                    gltf::animation::util::ReadOutputs::Scales(x) => x.flatten().collect(),
                    gltf::animation::util::ReadOutputs::MorphTargetWeights(x) => x.into_f32().collect(),
                };
                let prop = match c.target().property() {
                    gltf::animation::Property::Translation => Prop::T,
                    gltf::animation::Property::Rotation => Prop::R,
                    gltf::animation::Property::Scale => Prop::S,
                    gltf::animation::Property::MorphTargetWeights => Prop::W,
                };
                let how = match c.sampler().interpolation() {
                    gltf::animation::Interpolation::Step => 1,
                    gltf::animation::Interpolation::CubicSpline => 2,
                    _ => 0,
                };
                (!times.is_empty() && !vals.is_empty()).then_some(Chan { node: c.target().node().index(), prop, times, vals, how })
            })
            .collect();
        let length = chans.iter().filter_map(|c| c.times.last().copied()).fold(0.0, f32::max);
        Anim { chans, length }
    });
    let play: Vec<(Anim, f64)> = chosen.into_iter().filter_map(|(k, at)| grab(k).map(|a| (a, at))).collect();
    let says = says.map(crate::mouth::spans).transpose()?;
    let named: Vec<(usize, usize, String)> = doc.nodes().filter_map(|n| Some((n.index(), n.mesh()?.index()))).flat_map(|(node, mesh)| {
        let m = &text["meshes"][mesh];
        let list = [&m["extras"]["targetNames"], &m["primitives"][0]["extras"]["targetNames"]].into_iter().find_map(|v| v.as_array()).cloned().unwrap_or_default();
        list.into_iter().enumerate().map(move |(k, v)| (node, k, v.as_str().unwrap_or("").to_string())).collect::<Vec<_>>()
    }).collect();
    let known = if says.is_some() { crate::mouth::faces(&named.iter().map(|n| n.2.clone()).collect::<Vec<_>>()) } else { vec![] };
    let faces: Vec<(usize, usize, Face)> = named.iter().zip(&known).filter_map(|(n, f)| Some((n.0, n.1, (*f)?))).collect();
    if says.is_some() && faces.is_empty() {
        return Err(format!("says: the model \"{src}\" has no mouth that can speak. {}", if named.is_empty() { "It has no shapes to change at all".to_string() } else { format!("Its shapes are {}. A mouth needs viseme_PP, viseme_aa and so on, or jawOpen and mouthPucker, or A, I, U, E, O", named.iter().map(|n| n.2.as_str()).take(12).collect::<Vec<_>>().join(", ")) }));
    }
    let head = nodes.iter().position(|n| n.name.rsplit([':', '_', '.']).next().is_some_and(|w| w.eq_ignore_ascii_case("head")));
    let moving = !play.is_empty() || skinned || alive || says.is_some();
    let mut rig = Rig { nodes: std::mem::take(&mut nodes), order, prims, skins, play, fit: ([0.0; 3], 1.0), faces, head, says, speech: Speech::default() };
    let (pos, nor) = rig.raw(0.0, &|t| t, None);
    let (lo, hi) = pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let big = (0..3).map(|i| hi[i] - lo[i]).fold(0.0, f32::max).max(1e-6);
    if !own {
        rig.fit = ([(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0], 1.0 / big);
    }
    let (mid, k) = rig.fit;
    mesh.pos = pos.iter().map(|p| [(p[0] - mid[0]) * k, (p[1] - mid[1]) * k, (p[2] - mid[2]) * k]).collect();
    mesh.nor = nor;
    Ok((mesh, moving.then_some(rig), big))
}
