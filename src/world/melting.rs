use super::{Lit, Lits, Pose, Run, Spin, V3, World, add, dot, melt, mul, norm, sub};
use std::sync::OnceLock;

const FINE: f32 = 120.0;
const PIECE: f32 = 2.5;
const ROUGH: f32 = 2.5;
const THIN: f32 = 1.0;
const DOT: f32 = 10.0;
const FINEST: [f32; 2] = [70.0, 160.0];
const LOOKS: usize = 16;
pub(super) const TOLD: &str = "melt=\"0.1\" on a <group> joins its parts into one smooth skin: the number is how far, in units, two parts reach for each other";

enum Lump {
    Ball,
    Pill,
    Line,
}

pub(super) struct Melt {
    from: usize,
    soft: f32,
    parts: Vec<(usize, Lump)>,
    long: f64,
    grained: Option<String>,
    cell: f32,
    still: OnceLock<Vec<Lit>>,
}

const LOST: [(&str, &str); 7] = [
    ("texture", "a picture has no place on a skin that several parts share. Give each part a color"),
    ("fur", "hairs grow on a part that stands alone. Put the furry part beside that group"),
    ("hair", "hairs grow on a part that stands alone. Put the hairy part beside that group"),
    ("end", "the hand or shoe would be missing. Put a sphere where the limb ends, like pos=\"…\" with the same formula as the end of its path"),
    ("arc", "only whole shapes join"),
    ("sway", "a part that sways in itself does not join. Move it with pos or turn, or use a strand with wave"),
    ("soft", "a soft part that gives way needs its own skin. Let it stand alone"),
];

pub(super) fn join(all: &mut Vec<Melt>, group: scraper::ElementRef, who: usize, place: &str, shape: Option<&str>, g: &dyn Fn(&str) -> Option<String>, long: f64) -> Result<(), String> {
    let said = group.value().attr("melt").unwrap_or("").trim();
    let soft = if said.is_empty() { Some(0.1) } else { said.parse::<f32>().ok().filter(|v| (0.0..=2.0).contains(v)) }.ok_or_else(|| format!("<group> melt=\"{said}\" is a number from 0 to 2: {TOLD}"))?;
    let lump = match shape {
        Some("sphere") => Lump::Ball,
        Some("capsule") => Lump::Pill,
        Some("limb" | "strand") => Lump::Line,
        _ => return Err(format!("{place}{} can't melt with the others: a <group melt> joins sphere, capsule, limb and strand. Put everything else, like eyes of another shape, beside that group in a <group> around both", shape.map_or(String::new(), |s| format!(" shape=\"{s}\"")))),
    };
    if let Some((word, why)) = LOST.iter().find(|(word, _)| g(word).is_some()) {
        return Err(format!("{place} {word}=\"{}\" does nothing in a <group melt>: {why}", g(word).unwrap_or_default()));
    }
    if g("<skin>").is_some() {
        return Err(format!("{place} has a <skin> inside, which does nothing in a <group melt>: {}", LOST[0].1));
    }
    if g("bend").is_some() && !matches!(lump, Lump::Line) {
        return Err(format!("{place} bend= does nothing in a <group melt>: use shape=\"strand\" or \"limb\" for a part that bends"));
    }
    let grained = g("surface").map(|v| format!("{place} surface=\"{v}\""));
    let from = group.value() as *const _ as usize;
    match all.iter_mut().find(|m| m.from == from) {
        Some(m) => {
            m.parts.push((who, lump));
            m.grained = m.grained.take().or(grained);
        }
        None => all.push(Melt { from, soft, parts: vec![(who, lump)], long, grained, cell: 0.0, still: OnceLock::new() }),
    }
    Ok(())
}

impl World {
    fn lump(&self, who: usize, lump: &Lump, (of, cell): (usize, f32), t: f64, at: &[Pose]) -> Vec<melt::Bone> {
        let th = &self.things[who];
        let now = |v: &[super::Num]| -> V3 { [0, 1, 2].map(|i| v[i].at(t)) };
        let (pos, spin, scale) = (now(&th.pos), Spin::new(now(&th.turn)), now(&th.scale));
        let size = th.size.as_ref().map_or([1.0; 3], |s| now(s));
        let put = |v: V3| self.outward(who, add(spin.turn([0, 1, 2].map(|c| v[c] * scale[c] * size[c])), pos), at);
        let long = |v: V3| dot(v, v).sqrt();
        if let Lump::Line = lump {
            let Some(l) = &th.limb else { return vec![] };
            let all = l.spine(t);
            let last = all.len().saturating_sub(1);
            let seam = all.iter().position(|p| p.2).unwrap_or(last);
            let mut spots: Vec<(V3, f32, bool)> = vec![];
            for (k, (p, r, far)) in all.iter().enumerate() {
                let here = put(*p);
                if k == last || k == seam || spots.last().is_none_or(|s| long(sub(s.0, here)) >= PIECE * cell) {
                    spots.push((here, [0, 1, 2].map(|c| long(sub(put(std::array::from_fn(|i| p[i] + if i == c { *r } else { 0.0 })), here))).iter().sum::<f32>() / 3.0, *far));
                }
            }
            let ways: Vec<V3> = (0..spots.len()).map(|k| if k == 0 || k + 1 == spots.len() { [0.0; 3] } else { norm(sub(spots[k + 1].0, spots[k - 1].0)) }).collect();
            return spots.windows(2).enumerate().map(|(k, w)| melt::Bone { from: w[0].0, to: w[1].0, thick: [w[0].1, w[1].1], of, mark: w[0].2 as u16, along: [ways[k], ways[k + 1]], round: None }).collect();
        }
        let (lo, hi) = self.bulk[who];
        let mid = mul(add(lo, hi), 0.5);
        let here = put(mid);
        let axes = [0, 1, 2].map(|c| sub(put(std::array::from_fn(|i| if i == c { hi[i] } else { mid[i] })), here));
        let [x, y, z] = axes.map(long);
        if x.min(y).min(z) < 1e-4 {
            return vec![];
        }
        if let Lump::Pill = lump {
            let thick = x.min(z).min(y);
            let way = mul(axes[1], (y - thick) / y);
            return vec![melt::Bone { from: sub(here, way), to: add(here, way), thick: [thick; 2], of, mark: 0, along: [[0.0; 3]; 2], round: None }];
        }
        let (least, most) = (x.min(y).min(z), x.max(y).max(z));
        vec![melt::Bone { from: here, to: here, thick: [most; 2], of, mark: 0, along: [[0.0; 3]; 2], round: (most > least * 1.01).then_some(axes) }]
    }

    pub(super) fn rounds(&mut self, long: f64) {
        let strands: Vec<usize> = (0..self.things.len()).filter(|k| self.things[*k].limb.as_ref().is_some_and(|l| l.kind() == "strand")).collect();
        if strands.is_empty() {
            return;
        }
        let mut pixels = vec![0.0f32; strands.len()];
        for k in 0..=LOOKS {
            let t = long * k as f64 / LOOKS as f64;
            let (at, v) = (self.poses(t), self.view(t, 1000, 1000));
            for (who, most) in strands.iter().zip(&mut pixels) {
                for b in self.lump(*who, &Lump::Line, (0, 0.0), t, &at) {
                    for (p, r) in [(b.from, b.thick[0]), (b.to, b.thick[1])] {
                        let gap = sub(v.eye, p);
                        *most = most.max(1000.0 * v.f * r / dot(gap, gap).sqrt().max(1e-6));
                    }
                }
            }
        }
        for (who, pixels) in strands.into_iter().zip(pixels) {
            let th = &mut self.things[who];
            if let Some(l) = th.limb.as_mut() {
                let before = th.mesh.tri.len();
                l.seen(pixels);
                th.mesh = super::Mesh { mats: std::mem::take(&mut th.mesh.mats), ..l.mesh(None) };
                eprintln!("zzcount {pixels} {before} {}", th.mesh.tri.len());
            }
        }
    }

    pub(super) fn wefts(&mut self, near: bool) {
        let cells: Vec<f32> = self.melts.iter().map(|m| {
            let looks: Vec<(f32, f32)> = (0..=LOOKS).filter_map(|k| {
                let t = m.long * k as f64 / LOOKS as f64;
                let at = self.poses(t);
                let all = m.parts.iter().flat_map(|(who, lump)| self.lump(*who, lump, (0, 0.0), t, &at));
                let (lo, hi) = all.map(|b| b.room(0.0)).reduce(|a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))))?;
                let wide = (0..3).map(|i| hi[i] - lo[i]).fold(0.0, f32::max);
                let dot_wide = if near {
                    let v = self.view(t, 1000, 1000);
                    let gap = [0, 1, 2].map(|i| v.eye[i] - v.eye[i].clamp(lo[i], hi[i]));
                    dot(gap, gap).sqrt() / (500.0 * v.f)
                } else {
                    0.0
                };
                Some((wide, dot_wide))
            }).collect();
            let wide = looks.iter().fold(1e-3, |a: f32, l| a.max(l.0));
            let close = looks.iter().fold(f32::MAX, |a, l| a.min(l.1));
            if near { (close * DOT).clamp(wide / FINEST[1], wide / FINEST[0]) } else { wide / FINE }
        }).collect();
        for (m, cell) in self.melts.iter_mut().zip(cells) {
            m.cell = cell;
            m.still = OnceLock::new();
        }
    }

    pub(super) fn slides(&self) -> Result<(), String> {
        for m in &self.melts {
            if let Some(what) = m.grained.as_ref().filter(|_| !m.parts.iter().all(|(who, _)| self.steady(&self.things[*who]))) {
                return Err(format!("{what} would slide over a skin that moves: a <group melt> with parts that move takes colors only. Leave surface out, or let the group rest and move the camera"));
            }
        }
        Ok(())
    }

    fn skin_of(&self, m: &Melt, t: f64, fades: &[f32], cell: f32) -> Vec<Lit> {
        let at = self.poses(t);
        let mut bones: Vec<melt::Bone> = m.parts.iter().enumerate().filter(|(_, p)| fades[p.0] > 0.0).flat_map(|(k, (who, lump))| self.lump(*who, lump, (k, cell), t, &at)).collect();
        if bones.is_empty() {
            return vec![];
        }
        bones.iter_mut().filter(|b| b.round.is_none()).for_each(|b| b.thick = b.thick.map(|r| r.max(cell * THIN)));
        let home = bones[0].from;
        let s = melt::skin(&bones, m.soft / 3.0, cell);
        let mut out: Vec<Lit> = s.tri.iter().map(|k| {
            let k = k.map(|k| k as usize);
            let own = |k: usize| (s.of[k], s.mark[k]);
            let (of, mat) = if own(k[1]) == own(k[2]) { own(k[1]) } else { own(k[0]) };
            let p = k.map(|k| s.pos[k]);
            Lit { p, rest: p.map(|p| sub(p, home)), n: k.map(|k| s.nor[k]), uv: [[0.0; 2]; 3], who: m.parts[of].0, mat }
        }).collect();
        out.sort_by_key(|l| l.who);
        out
    }

    pub(super) fn melted(&self, t: f64, fades: &[f32], rough: bool) -> Vec<Lit> {
        let first = self.fades(0.0);
        self.melts.iter().flat_map(|m| {
            let rests = m.parts.iter().all(|(who, _)| self.steady(&self.things[*who]) && fades[*who] == first[*who] && self.things[*who].show.is_none());
            if rough { self.skin_of(m, t, fades, m.cell * ROUGH) } else if rests { m.still.get_or_init(|| self.skin_of(m, t, fades, m.cell)).clone() } else { self.skin_of(m, t, fades, m.cell) }
        }).collect()
    }

    pub(super) fn grown_over<'a>(&'a self, t: f64, fades: &[f32], rough: bool, mut all: Lits<'a>) -> Lits<'a> {
        if self.melts.is_empty() {
            return all;
        }
        let own = self.melted(t, fades, rough);
        let mut from = all.loose.len();
        for run in own.chunk_by(|a, b| a.who == b.who) {
            all.runs.push(Run::Loose(from..from + run.len()));
            from += run.len();
        }
        all.loose.extend(own);
        all
    }
}
