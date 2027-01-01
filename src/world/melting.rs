use super::{Lit, Lits, Pose, Run, Spin, V3, World, add, dot, melt, mul, sub};
use std::sync::OnceLock;

const FINE: f32 = 110.0;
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
    still: OnceLock<Vec<Lit>>,
}

pub(super) fn join(all: &mut Vec<Melt>, group: scraper::ElementRef, who: usize, place: &str, shape: Option<&str>) -> Result<(), String> {
    let said = group.value().attr("melt").unwrap_or("").trim();
    let soft = if said.is_empty() { Some(0.1) } else { said.parse::<f32>().ok().filter(|v| (0.0..=2.0).contains(v)) }.ok_or_else(|| format!("<group> melt=\"{said}\" is a number from 0 to 2: {TOLD}"))?;
    let lump = match shape {
        Some("sphere") => Lump::Ball,
        Some("capsule") => Lump::Pill,
        Some("limb" | "strand") => Lump::Line,
        _ => return Err(format!("{place}{} can't melt with the others: a <group melt> joins sphere, capsule, limb and strand. Put everything else, like eyes of another shape, beside that group in a <group> around both", shape.map_or(String::new(), |s| format!(" shape=\"{s}\"")))),
    };
    let from = group.value() as *const _ as usize;
    match all.iter_mut().find(|m| m.from == from) {
        Some(m) => m.parts.push((who, lump)),
        None => all.push(Melt { from, soft, parts: vec![(who, lump)], still: OnceLock::new() }),
    }
    Ok(())
}

impl World {
    fn lump(&self, who: usize, lump: &Lump, of: usize, t: f64, at: &[Pose]) -> Vec<melt::Bone> {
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
            let spots: Vec<(V3, f32)> = all.iter().enumerate().filter(|(k, _)| k % 3 == 0 || *k == last).map(|(_, (p, r))| {
                let here = put(*p);
                (here, [0, 1, 2].map(|c| long(sub(put(std::array::from_fn(|i| p[i] + if i == c { *r } else { 0.0 })), here))).iter().sum::<f32>() / 3.0)
            }).collect();
            return spots.windows(2).map(|w| melt::Bone { from: w[0].0, to: w[1].0, thick: [w[0].1, w[1].1], of, round: None }).collect();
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
            return vec![melt::Bone { from: sub(here, way), to: add(here, way), thick: [thick; 2], of, round: None }];
        }
        let (least, most) = (x.min(y).min(z), x.max(y).max(z));
        vec![melt::Bone { from: here, to: here, thick: [most; 2], of, round: (most > least * 1.01).then_some(axes) }]
    }

    fn skin_of(&self, m: &Melt, t: f64, fades: &[f32]) -> Vec<Lit> {
        let at = self.poses(t);
        let mut bones: Vec<melt::Bone> = m.parts.iter().enumerate().filter(|(_, p)| fades[p.0] > 0.0).flat_map(|(k, (who, lump))| self.lump(*who, lump, k, t, &at)).collect();
        let Some((lo, hi)) = bones.iter().map(|b| b.room(0.0)).reduce(|a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i])))) else { return vec![] };
        let cell = (0..3).map(|i| hi[i] - lo[i]).fold(0.0, f32::max) / FINE;
        bones.iter_mut().filter(|b| b.round.is_none()).for_each(|b| b.thick = b.thick.map(|r| r.max(cell * 0.75)));
        let home = bones[0].from;
        let s = melt::skin(&bones, m.soft / 3.0, cell);
        let mut out: Vec<Lit> = s.tri.iter().map(|k| {
            let k = k.map(|k| k as usize);
            let of = if s.of[k[1]] == s.of[k[2]] { s.of[k[1]] } else { s.of[k[0]] };
            let p = k.map(|k| s.pos[k]);
            Lit { p, rest: p.map(|p| sub(p, home)), n: k.map(|k| s.nor[k]), uv: [[0.0; 2]; 3], who: m.parts[of].0, mat: 0 }
        }).collect();
        out.sort_by_key(|l| l.who);
        out
    }

    pub(super) fn melted(&self, t: f64, fades: &[f32]) -> Vec<Lit> {
        self.melts.iter().flat_map(|m| {
            let rests = m.parts.iter().all(|(who, _)| self.steady(&self.things[*who]) && fades[*who] == self.fades(0.0)[*who] && self.things[*who].show.is_none());
            if rests { m.still.get_or_init(|| self.skin_of(m, t, fades)).clone() } else { self.skin_of(m, t, fades) }
        }).collect()
    }

    pub(super) fn grown_over<'a>(&'a self, t: f64, fades: &[f32], mut all: Lits<'a>) -> Lits<'a> {
        if self.melts.is_empty() {
            return all;
        }
        let own = self.melted(t, fades);
        let mut from = all.loose.len();
        for run in own.chunk_by(|a, b| a.who == b.who) {
            all.runs.push(Run::Loose(from..from + run.len()));
            from += run.len();
        }
        all.loose.extend(own);
        all
    }
}
