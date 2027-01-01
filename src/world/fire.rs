use super::{colour, lathe, morph::twin, norm, nums, smooth, Ink, Lit, Lits, Mat, Mesh, Num, Run, Tex, Thing, World, V3};

pub struct Heat {
    pub who: usize,
    pub color: Option<V3>,
    pub much: Num,
    pub me: usize,
}

pub const GENTLE: f32 = 9.0;

pub fn gentle<'a>(tag: &str, g: &impl Fn(&str) -> Option<&'a str>, mesh: &mut Mesh) -> Result<bool, String> {
    let Some(rest) = g("glow").and_then(|v| v.trim().strip_prefix("soft")) else { return Ok(false) };
    if !rest.trim().is_empty() {
        return Err(format!("glow=\"soft{rest}\": how strong a soft glow is stands in opacity: glow=\"soft\" opacity=\"{}\"", if rest.contains('{') { rest.trim() } else { "0.6" }));
    }
    if tag != "mesh" || g("shape") != Some("sphere") {
        return Err("glow=\"soft\" is a light without an edge, and only a ball can be one: <mesh shape=\"sphere\" size=\"2\" glow=\"soft\" color=\"#ffc440\"/>. Put it behind or inside the thing that shall shine".into());
    }
    if let Some(k) = ["air", "night", "glass", "surface", "metal", "fur", "texture"].into_iter().find(|k| g(k).is_some()) {
        return Err(format!("{k} does nothing on glow=\"soft\": it is only light. Leave {k} out"));
    }
    let half = (0..3).map(|i| mesh.pos.iter().map(|p| p[i].abs()).fold(1e-6, f32::max)).collect::<Vec<_>>();
    for (n, p) in mesh.nor.iter_mut().zip(&mesh.pos) {
        *n = norm([0, 1, 2].map(|i| p[i] / half[i]));
    }
    Ok(true)
}

pub fn heat(said: Option<&str>, who: usize) -> Result<Option<Heat>, String> {
    let Some(said) = said.map(str::trim).filter(|v| v.contains('{')) else { return Ok(None) };
    let (ink, much) = said.split_at(said.find('{').unwrap_or(0));
    let like = "glow=\"{ramp(t, 1, 2)}\" is how much it glows, from 0 to 1, and glow=\"#ff6a1f {ramp(t, 1, 2)}\" also gives the colour of the glow";
    let color = Some(ink.trim()).filter(|v| !v.is_empty()).map(|v| colour(v).map_err(|m| format!("glow: {m}. {like}"))).transpose()?;
    Ok(Some(Heat { who, color, much: nums(much, 1, 0.0).map_err(|m| format!("glow: {m}. {like}"))?.remove(0), me: 0 }))
}

const JET: &str = "0 0, 0.09 0.05, 0.13 0.18, 0.115 0.4, 0.065 0.7, 0.022 0.9, 0 1";

pub fn jets(ring: f32, tall: f32, tip: V3) -> Result<Mesh, String> {
    let n = ((std::f32::consts::TAU * ring / (tall * 0.3)).round() as usize).clamp(6, 40);
    let mut out = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat { glow: true, blend: true, alpha: 0.94, texture: Some(std::sync::Arc::new(ink(tip))), ..Mat::plain([1.0; 3]) }], tri_mat: vec![] };
    for (high, wide, side) in [(1.0, 1.0, 0.25), (0.4, 0.5, 0.75)] {
        let one = lathe(JET, 12, tall)?;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let (s, c) = crate::exact::sin_cos(a as f64);
            let (s, c) = (s as f32, c as f32);
            let from = out.pos.len() as u32;
            for (p, nor) in one.pos.iter().zip(&one.nor) {
                let k = p[1] / tall;
                let r = ring + p[0] * wide + tall * 0.3 * high * k * k;
                let z = p[2] * wide;
                out.pos.push([r * c - z * s, p[1] * high, r * s + z * c]);
                out.nor.push([nor[0] * c - nor[2] * s, nor[1], nor[0] * s + nor[2] * c]);
                out.uv.push([side, 1.0 - k]);
            }
            out.tri.extend(one.tri.iter().map(|t| t.map(|v| v + from)));
        }
    }
    out.tri_mat = vec![0; out.tri.len()];
    Ok(out)
}

fn ink(tip: V3) -> Tex {
    const TALL: usize = 64;
    let (root, body) = ([0.05, 0.22, 1.0], [0.16, 0.34, 1.0]);
    let blend = |a: V3, b: V3, k: f32| -> V3 { [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * k) };
    let mut px = vec![];
    let mut a = vec![];
    for y in 0..TALL {
        let k = 1.0 - (y as f32 + 0.5) / TALL as f32;
        for x in 0..4 {
            let (c, v) = if x < 2 {
                let c = blend(blend(root, body, smooth(0.0, 0.25, k)), tip, smooth(0.12, 0.5, k));
                (c, 0.5 + 0.45 * smooth(0.1, 0.5, k) - 0.35 * smooth(0.75, 1.0, k))
            } else {
                (blend([0.05, 0.3, 1.0], [0.3, 0.72, 1.0], smooth(0.1, 0.8, k)), 0.85)
            };
            px.push(c);
            a.push((v * 255.0) as u8);
        }
    }
    Tex { w: 4, h: TALL as u32, px: Ink::Full(px), a: Some(a) }
}

pub fn lick(m: &Mesh, seed: u32, t: f32) -> Vec<V3> {
    let top = m.pos.iter().map(|p| p[1]).fold(0.0, f32::max).max(1e-4);
    let s = seed as f32 * 5.3;
    m.pos.iter().map(|p| {
        let r = (p[0] * p[0] + p[2] * p[2]).sqrt().max(1e-5);
        let (c, d) = (p[0] / r, p[2] / r);
        let k = p[1] / top;
        let at = |fast: f32, far: f32| super::noise([c * 2.6 + far, d * 2.6 + s, k * 0.8 - t * fast]);
        let tall = 1.0 + 0.24 * at(7.0, 0.0);
        let (out, along) = (top * 0.2 * k * k * at(5.0, 11.0), top * 0.2 * k * k * at(4.3, 23.0));
        [p[0] + c * out - d * along, p[1] * tall, p[2] + d * out + c * along]
    }).collect()
}

impl World {
    pub(super) fn heated(&mut self, asked: Vec<Heat>) {
        for h in asked {
            let me = self.things.len();
            let th = &self.things[h.who];
            let base = th.mesh.mats.first().map_or([1.0; 3], |m| m.color);
            let made = Thing { shadow: false, ..twin(th, vec![Mat { glow: true, ..Mat::plain(h.color.unwrap_or(base)) }], Some(0.0), None) };
            self.props.iter_mut().filter(|p| p.who.contains(&h.who)).for_each(|p| p.who.push(me));
            self.shots.iter_mut().flat_map(|s| s.keys.iter_mut()).filter(|k| k.contains(&h.who)).for_each(|k| k.push(me));
            self.bulk.push(self.bulk[h.who]);
            self.heirs.push((h.who, me));
            self.shy.push(self.shy[h.who]);
            self.pieces.push(self.pieces[h.who].clone());
            self.things.push(made);
            self.heats.push(Heat { me, ..h });
        }
    }

    pub(super) fn warm<'a>(&'a self, t: f64, rough: bool, pick: Option<&[bool]>, fades: &[f32], mut all: Lits<'a>) -> Lits<'a> {
        let on: Vec<&Heat> = self.heats.iter().filter(|h| fades[h.me] > 0.0 && pick.is_none_or(|p| p[h.me])).collect();
        if on.is_empty() {
            return all;
        }
        let (mut under, mut over) = (vec![false; self.things.len()], vec![false; self.things.len()]);
        on.iter().for_each(|h| (under[h.who], over[h.me]) = (true, true));
        let mut own = self.moved(t, self.alone(t, rough, &|who| under[who], None));
        self.heats(t, &mut own);
        own.retain(|l| over[l.who]);
        let mut from = all.loose.len();
        for run in own.chunk_by(|a, b| a.who == b.who) {
            all.runs.push(Run::Loose(from..from + run.len()));
            from += run.len();
        }
        all.loose.extend(own);
        all
    }

    pub(super) fn heats(&self, t: f64, out: &mut Vec<Lit>) {
        let mut places: Vec<Vec<std::ops::Range<usize>>> = vec![vec![]; self.things.len()];
        let mut from = 0;
        for run in out.chunk_by(|a, b| a.who == b.who) {
            places[run[0].who].push(from..from + run.len());
            from += run.len();
        }
        for h in self.heats.iter().filter(|h| h.much.at(t) > 0.001) {
            let (a, b) = self.bulk[h.who];
            let off = (0..3).map(|i| b[i] - a[i]).fold(0.0, f32::max) * 0.0015;
            let over: Vec<Lit> = places[h.who].iter().flat_map(|r| &out[r.clone()]).map(|l| Lit { who: h.me, mat: 0, p: std::array::from_fn(|c| std::array::from_fn(|i| l.p[c][i] + l.n[c][i] * off)), ..*l }).collect();
            places[h.me].push(out.len()..out.len() + over.len());
            out.extend(over);
        }
    }
}
