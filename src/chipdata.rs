use super::super::{Ink, Tex};
use super::*;
use std::sync::Weak;


const WORN: u32 = 1 << 23;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GTri {
    pub scr: [V3; 3],
    pub p: [V3; 3],
    pub n: [V3; 3],
    pub rest: [V3; 3],
    pub uv: [[f32; 2]; 3],
    pub area: f32,
    pub who: u32,
    pub mat: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GThing {
    pub flags: u32,
    pub shine: f32,
    pub fade: f32,
    pub loud: f32,
    pub tint: V3,
    pub keep: u32,
    pub skin: u32,
    pub along: u32,
    pub grain: f32,
    pub snow: f32,
    pub top: f32,
    pub amp: f32,
    pub wave: f32,
    pub speed: f32,
    pub deep: f32,
    pub shore: u32,
    pub wet: f32,
    pub air: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GLamp {
    pub p: V3,
    pub reach: f32,
    pub c: V3,
    pub flags: u32,
    pub aim: V3,
    pub out: f32,
    pub full: f32,
    pub beam: f32,
    pub right: V3,
    pub up: V3,
    pub dir: V3,
    pub k: f32,
    pub size: u32,
    pub at: u32,
}

fn cut_out(world: &World, job: &Job, s: &Sub) -> bool {
    let ms = &world.things[s.who as usize].mesh.mats;
    let i = (s.mat as usize).min(ms.len() - 1);
    job.worn[s.who as usize].as_ref().filter(|_| i == 0).unwrap_or(&ms[i]).cut.is_some()
}

#[derive(Clone, Copy)]
pub struct Parts {
    pub plain: usize,
    pub holes: usize,
    pub panes: usize,
    pub clears: usize,
}

pub fn parts(world: &World, job: &Job) -> Parts {
    let mut p = Parts { plain: 0, holes: 0, panes: 0, clears: 0 };
    for s in job.subs {
        *match (s.clear, world.things[s.who as usize].glass.is_some()) {
            (true, true) => &mut p.panes,
            (true, false) => &mut p.clears,
            _ if cut_out(world, job, s) => &mut p.holes,
            _ => &mut p.plain,
        } += 1;
    }
    p
}

pub fn tris_into(world: &World, job: &Job, first: &[u32], p: Parts, mut put: impl FnMut(usize, GTri)) {
    let moved = job.lits.places();
    let mut lives = 0;
    let live: Vec<Option<u32>> = job.worn.iter().map(|w| w.as_ref().map(|_| { lives += 1; lives - 1 })).collect();
    let (mut a, mut b, mut c, mut d) = (0, p.plain, p.plain + p.holes, p.plain + p.holes + p.panes);
    for s in job.subs {
        let to = match (s.clear, world.things[s.who as usize].glass.is_some()) {
            (true, true) => &mut c,
            (true, false) => &mut d,
            _ if p.holes > 0 && cut_out(world, job, s) => &mut b,
            _ => &mut a,
        };
        let at = *to;
        *to += 1;
        let l = job.lits.at(s, job.extra, &moved);
        let many = world.things[s.who as usize].mesh.mats.len() as u32 - 1;
        put(at, GTri { scr: s.scr, p: l.p, n: l.n, rest: l.rest, uv: l.uv, area: s.area, who: s.who, mat: live[s.who as usize].filter(|_| (s.mat as u32).min(many) == 0).map_or(first[s.who as usize] + (s.mat as u32).min(many), |k| k | WORN) | (s.mat as u32).min(255) << 24 });
    }
}

pub fn things_of(world: &World, job: &Job) -> Vec<GThing> {
    world
        .things
        .iter()
        .enumerate()
        .map(|(i, th)| {
            let (sf, sea) = (th.surface.as_ref(), th.sea.as_ref());
            let flags = [th.unturned(), th.ground, th.endless, th.emit.is_some(), th.soft, th.mirror, th.flame.is_some(), sf.is_some(), sea.is_some(), job.tints[i].is_some(), th.shine.is_some(), sf.is_some_and(|s| s.snow.is_some()), job.pond.is_some_and(|p| p.on[i]), th.block == 1, th.block == 2, th.night, th.liquid, th.thin, sf.is_some_and(|s| s.along().is_some())];
            GThing {
                flags: bits(&flags),
                shine: th.shine.unwrap_or(0.0),
                fade: job.fades[i],
                loud: job.loud[i],
                tint: job.tints[i].map_or([0.0; 3], |x| x.0),
                keep: job.tints[i].map_or(256, |x| x.1.min(256) as u32),
                skin: sf.map_or(0, |s| s.skin as u32),
                along: sf.map_or(0, |s| s.long as u32),
                grain: sf.map_or(1.0, |s| s.grain),
                snow: sf.and_then(|s| s.snow).unwrap_or(0.0),
                top: sf.map_or(1.0, |s| s.top),
                amp: sea.map_or(0.0, |s| s.amp),
                wave: sea.map_or(1.0, |s| s.long),
                speed: sea.map_or(0.0, |s| s.speed),
                deep: sea.map_or(0.0, |s| s.deep),
                shore: sea.is_some_and(|s| s.shore) as u32,
                wet: th.wet,
                air: th.air,
            }
        })
        .collect()
}

pub fn lamps_of(job: &Job) -> (Vec<GLamp>, Vec<f32>) {
    let mut cones: Vec<f32> = vec![];
    let lamps = job
        .lamps
        .iter()
        .map(|l| {
            let (aim, out, full, beam) = l.aim.unwrap_or(([0.0; 3], 0.0, 1.0, 0.0));
            let mut g = GLamp { p: l.p, reach: l.reach, c: l.c, flags: l.aim.is_some() as u32 | (l.shade.is_some() as u32) << 1 | (l.shafts as u32) << 2, aim, out, full, beam, right: [0.0; 3], up: [0.0; 3], dir: [0.0; 3], k: 1.0, size: 0, at: cones.len() as u32 };
            if let Some(s) = &l.shade {
                (g.right, g.up, g.dir, g.k, g.size) = (s.right, s.up, s.dir, s.k, s.size as u32);
                cones.extend_from_slice(&s.depth);
            }
            g
        })
        .collect();
    (lamps, cones)
}

pub fn bits(flags: &[bool]) -> u32 {
    flags.iter().enumerate().map(|(k, on)| (*on as u32) << k).sum()
}

pub fn kept(all: &mut Vec<std::sync::Arc<crate::world::Tex>>, x: &std::sync::Arc<crate::world::Tex>) -> u32 {
    let at = all.iter().position(|k| std::sync::Arc::ptr_eq(k, x)).unwrap_or(all.len());
    if at == all.len() {
        all.push(x.clone());
    }
    at as u32
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SAir(pub [[f32; 4]; 7]);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SScene {
    pub places: [[f32; 4]; 15],
    pub n: [u32; 4],
    pub airs: [SAir; 3],
    pub floor: [f32; 4],
    pub sizes: [u32; 11],
    pub blend: f32,
    pub at: [u32; 16],
    pub sizes_of_glass: [f32; 4],
    pub fill: [f32; 4],
    pub more: [u32; 8],
    pub panes: [[f32; 4]; 6],
    pub rings: [[f32; 4]; 8],
    pub ringed: [u32; 8],
}

impl SAir {
    pub fn new(a: &Air) -> SAir {
        let has = f32::from_bits(a.back.is_some() as u32 | (a.zenith.is_some() as u32) << 1 | (a.pano.is_some() as u32) << 2);
        let (pano, turn) = a.pano.map_or((0, 0.0), |p| (p.0 as u32, p.1.to_radians()));
        SAir([(a.sun, has), (a.sky, f32::from_bits(pano)), (a.sunlight, turn), (a.ground, 0.0), (a.back.unwrap_or([0.0; 3]), 0.0), (a.zenith.unwrap_or([0.0; 3]), 0.0), (a.horizon, 0.0)].map(four))
    }
}

pub fn four((v, k): (V3, f32)) -> [f32; 4] {
    [v[0], v[1], v[2], k]
}

pub fn raw<T: Copy>(x: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(x.as_ptr().cast(), std::mem::size_of_val(x)) }
}

pub const TRIS: usize = 0;
pub const THINGS: usize = 1;
pub const LAMPS: usize = 2;
pub const SINGLES: usize = 3;
pub const QUADS: usize = 4;
pub const MADE: usize = 5;
pub const BACK: usize = 6;

pub fn words(m: &Mat, [tex, holes, ink]: [u32; 3], live: bool) -> [u32; 16] {
    let x = m.texture.as_ref();
    let flags = bits(&[m.blend, m.glow, m.cut.is_some(), x.is_some(), x.is_some_and(|x| x.a.is_some()), x.is_some_and(|x| matches!(x.px, Ink::Small(..))), live, m.screen.is_some()]);
    [m.color[0].to_bits(), m.color[1].to_bits(), m.color[2].to_bits(), m.screen.unwrap_or(m.metal).to_bits(), m.rough.to_bits(), m.alpha.to_bits(), m.cut.unwrap_or(0.0).to_bits(), flags, tex, holes, x.map_or(1, |x| x.w), x.map_or(1, |x| x.h), ink, 0, 0, 0]
}

pub fn bytes(all: &mut Vec<u32>, x: &[u8]) -> u32 {
    let at = all.len() as u32 * 4;
    all.extend(x.chunks(4).map(|c| c.iter().enumerate().map(|(i, v)| (*v as u32) << (i * 8)).sum::<u32>()));
    at
}

pub fn quads_of(x: &Tex) -> usize {
    match &x.px {
        Ink::Full(px) => px.len(),
        Ink::Small(px, tone) => px.len().div_ceil(4) + tone.as_flattened().len() / 4,
    }
}

pub fn worn(job: &Job, at: usize) -> (Vec<[f32; 4]>, Vec<(usize, Arc<Tex>)>, usize) {
    let mut head = vec![];
    let mut next = at + job.worn.iter().flatten().count() * 4;
    let mut all = vec![];
    for m in job.worn.iter().flatten() {
        let (mut tex, mut ink) = (0, 0);
        if let Some(x) = &m.texture {
            tex = next;
            next += quads_of(x);
            if let Ink::Small(_, tone) = &x.px {
                ink = next - tone.as_flattened().len() / 4;
            }
            all.push((tex, x.clone()));
        }
        head.extend_from_slice(words(m, [tex as u32, 0, ink as u32], true).map(f32::from_bits).as_chunks::<4>().0);
    }
    (head, all, next)
}

pub fn woven(x: &Tex) -> Vec<[f32; 4]> {
    let mut all = Vec::with_capacity(quads_of(x));
    let alpha = |i: usize| x.a.as_ref().and_then(|a| a.get(i)).copied().unwrap_or(255);
    match &x.px {
        Ink::Full(px) => all.extend(px.iter().enumerate().map(|(i, p)| [p[0], p[1], p[2], alpha(i) as f32 / 255.0])),
        Ink::Small(px, tone) => {
            all.extend(px.chunks(4).enumerate().map(|(i, c)| std::array::from_fn(|k| c.get(k).map_or(0.0, |p| f32::from_bits(u32::from_le_bytes([p[0], p[1], p[2], alpha(i * 4 + k)]))))));
            all.extend_from_slice(tone.as_flattened().as_chunks::<4>().0);
        }
    }
    all
}

pub struct Baked {
    pub all: Vec<u32>,
    pub first: Vec<u32>,
    pub mats_at: u32,
}

pub fn baked(world: &World) -> Baked {
    let mut all = vec![];
    bytes(&mut all, super::super::shades());
    let mats_at = all.len();
    let many: usize = world.panos.len() + world.things.iter().map(|t| t.mesh.mats.len()).sum::<usize>();
    let mut more: Vec<Arc<Tex>> = vec![];
    if world.felt() {
        world.things.iter().flat_map(|t| &t.mesh.mats).flat_map(|m| [&m.feel, &m.bump]).flatten().for_each(|x| { super::chipdata::kept(&mut more, x); });
    }
    all.resize(mats_at + (many + more.len()) * 16, 0);
    let (mut first, mut k) = (vec![], 0);
    let mut known: Vec<(*const super::super::Tex, [u32; 3])> = vec![];
    let mut inks: Vec<(*const Vec<[u8; 3]>, u32)> = vec![];
    let mut lay = |all: &mut Vec<u32>, x: &Arc<Tex>| -> [u32; 3] {
        let p = Arc::as_ptr(x);
        if let Some(k) = known.iter().find(|k| k.0 == p) {
            return k.1;
        }
        let tex = all.len() as u32;
        let ink = match &x.px {
            Ink::Full(px) => {
                all.extend(px.as_flattened().iter().map(|v| v.to_bits()));
                0
            }
            Ink::Small(px, tone) => {
                all.extend(tone.as_flattened().iter().map(|v| v.to_bits()));
                let q = Arc::as_ptr(px);
                inks.iter().find(|k| k.0 == q).map(|k| k.1).unwrap_or_else(|| {
                    let at = bytes(all, px.as_flattened());
                    inks.push((q, at));
                    at
                })
            }
        };
        let holes = x.a.as_ref().map_or(0, |a| bytes(all, a));
        known.push((p, [tex, holes, ink]));
        [tex, holes, ink]
    };
    for p in &world.panos {
        let at = lay(&mut all, &p.tex);
        all[mats_at + k * 16..][..16].copy_from_slice(&words(&Mat { texture: Some(p.tex.clone()), ..Mat::plain([0.0; 3]) }, at, false));
        k += 1;
    }
    for th in &world.things {
        first.push(k as u32);
        for m in &th.mesh.mats {
            let at = m.texture.as_ref().map_or([0; 3], |x| lay(&mut all, x));
            let mut one = words(m, at, false);
            for (i, x) in [&m.feel, &m.bump].into_iter().enumerate() {
                one[13 + i] = x.as_ref().filter(|_| world.felt()).map_or(0, |x| super::chipdata::kept(&mut more, x) + many as u32);
            }
            all[mats_at + k * 16..][..16].copy_from_slice(&one);
            k += 1;
        }
    }
    for x in more.clone() {
        let at = lay(&mut all, &x);
        let one = words(&Mat { texture: Some(x), ..Mat::plain([0.0; 3]) }, at, false);
        all[mats_at + k * 16..][..16].copy_from_slice(&one);
        k += 1;
    }
    Baked { all, first, mats_at: mats_at as u32 }
}

#[derive(Clone)]
pub struct Strips {
    pub span: usize,
    pub tall: usize,
    pub each: Vec<(usize, usize)>,
}

pub fn strips(job: &Job, edge: usize, most: usize, cuts: usize) -> Strips {
    let (h, ss, bw) = (job.h, job.ss, job.w * job.ss);
    let tall = (most / (bw * ss)).min(edge / ss) / 8 * 8;
    let span = tall.clamp(8, h.next_multiple_of(8)).min(h);
    let tall = span.div_ceil(cuts).next_multiple_of(8).min(span);
    let each = (0..h).step_by(span).flat_map(|top| (top..(top + span).min(h)).step_by(tall).map(move |from| (top, from))).collect();
    Strips { span, tall, each }
}

#[derive(Default)]
pub struct Held {
    shadow: Option<Arc<ShadowMap>>,
    nook: Option<Arc<Nook>>,
    near_at: usize,
    mid_at: usize,
    worn: Vec<(usize, Weak<Tex>)>,
}

pub trait Bytes {
    fn bytes(&self) -> &[u8];
}

struct Own<T>(Vec<T>);
struct Lent<'a, T>(&'a [T]);

impl<T: Copy> Bytes for Own<T> {
    fn bytes(&self) -> &[u8] {
        raw(&self.0)
    }
}

impl<T: Copy> Bytes for Lent<'_, T> {
    fn bytes(&self) -> &[u8] {
        raw(self.0)
    }
}

pub type Load<'a> = (usize, usize, Box<dyn Bytes + 'a>);

pub struct Laid<'a> {
    pub loads: Vec<Load<'a>>,
    pub scenes: Vec<SScene>,
    pub words: usize,
    pub panes: usize,
}

#[allow(clippy::too_many_arguments)]
pub fn laid<'a>(world: &World, job: &'a Job, p: Parts, mats_at: u32, room: usize, strips: &Strips, held: &mut Held, hold: &mut dyn FnMut(usize, usize) -> Option<bool>) -> Option<Laid<'a>> {
    let (w, h, ss) = (job.w, job.h, job.ss);
    let (bw, bh) = (w * ss, h * ss);
    let glass = job.glass.as_ref().filter(|_| p.panes > 0);
    let nodes_at = 1 + bw * strips.tall * ss;
    let mut loads: Vec<Load> = vec![];
    hold(TRIS, std::mem::size_of::<GTri>() * job.subs.len())?;
    let things = things_of(world, job);
    hold(THINGS, std::mem::size_of_val(&things[..]))?;
    loads.push((THINGS, 0, Box::new(Own(things))));
    let (lamps, cones) = lamps_of(job);
    hold(LAMPS, std::mem::size_of_val(&lamps[..]))?;
    let many = lamps.len();
    loads.push((LAMPS, 0, Box::new(Own(lamps))));
    let (floor, shadow, nook) = (job.floor, job.shadow, job.nook);
    let new_nook = nook.is_some_and(|n| held.nook.as_ref().is_none_or(|o| !Arc::ptr_eq(o, n)));
    let new_shadow = shadow.is_some_and(|n| held.shadow.as_ref().is_none_or(|o| !Arc::ptr_eq(o, n)));
    let least_at = shadow.map_or(0, |s| s.size * s.size);
    let near_at = least_at + shadow.map_or(0, |s| s.least.len());
    let cones_at = near_at + nook.map_or(0, |n| n.near.len());
    let rough_at = shadow.map_or(0, |s| s.fine.len());
    let mid_at = rough_at + shadow.map_or(0, |s| s.rough.len());
    let far_at = mid_at + nook.map_or(0, |n| n.mid.len());
    let grown = hold(SINGLES, (cones_at + cones.len()) * 4)?;
    if grown || new_shadow {
        if let Some(s) = shadow {
            let mut all = vec![0.0f32; s.size * s.size];
            s.whole(&mut all);
            loads.push((SINGLES, 0, Box::new(Own(all))));
            loads.push((SINGLES, least_at * 4, Box::new(Lent(&s.least))));
        }
    }
    if grown || new_nook || held.near_at != near_at {
        if let Some(n) = nook {
            loads.push((SINGLES, near_at * 4, Box::new(Lent(&n.near))));
        }
    }
    loads.push((SINGLES, cones_at * 4, Box::new(Own(cones))));
    let kinds_at = far_at + nook.map_or(0, |n| n.far.len());
    let sides_at = kinds_at + glass.map_or(0, |g| g.kinds.len());
    let boxes_at = sides_at + glass.map_or(0, |g| g.panes.flat().0.len());
    let fall_at = boxes_at + glass.map_or(0, |g| g.panes.flat().1.len());
    let pond_at = fall_at + glass.map_or(0, |g| g.fall.as_ref().map_or(0, |f| f.flat.len()));
    let live_at = pond_at + job.pond.map_or(0, |p| p.px.len().div_ceil(16));
    let (skin, faces, end) = worn(job, live_at);
    let grown = hold(QUADS, end.max(1) * 16)?;
    let lies: Vec<(usize, Weak<Tex>)> = faces.iter().map(|(at, x)| (*at, Arc::downgrade(x))).collect();
    let same = !grown && lies.len() == held.worn.len() && lies.iter().zip(&held.worn).all(|(a, b)| a.0 == b.0 && a.1.ptr_eq(&b.1));
    let faces: Vec<(usize, Vec<[f32; 4]>)> = if same { vec![] } else { faces.iter().map(|(at, x)| (*at, woven(x))).collect() };
    crate::world::screen::SENT.fetch_add(faces.len(), Ordering::Relaxed);
    held.worn = lies;
    if let Some(p) = job.pond {
        loads.push((QUADS, pond_at * 16, Box::new(Lent(&p.px))));
    }
    loads.push((QUADS, live_at * 16, Box::new(Own(skin))));
    faces.into_iter().for_each(|(at, x)| loads.push((QUADS, at * 16, Box::new(Own(x)))));
    if let Some(g) = glass {
        loads.push((QUADS, kinds_at * 16, Box::new(Lent(&g.kinds))));
        loads.push((QUADS, sides_at * 16, Box::new(Lent(&g.panes.flat().0))));
        loads.push((QUADS, boxes_at * 16, Box::new(Lent(&g.panes.flat().1))));
        if let Some(f) = &g.fall {
            loads.push((QUADS, fall_at * 16, Box::new(Lent(&f.flat))));
        }
    }
    if grown || new_shadow {
        if let Some(s) = shadow {
            loads.push((QUADS, 0, Box::new(Lent(&s.fine))));
            loads.push((QUADS, rough_at * 16, Box::new(Lent(&s.rough))));
        }
    }
    if grown || new_nook || held.mid_at != mid_at {
        if let Some(n) = nook {
            loads.push((QUADS, mid_at * 16, Box::new(Lent(&n.mid))));
            loads.push((QUADS, far_at * 16, Box::new(Lent(&n.far))));
        }
    }
    (held.shadow, held.nook, held.near_at, held.mid_at) = (shadow.cloned(), nook.cloned(), near_at, mid_at);
    let (hw, hh) = (w.div_ceil(8), h.div_ceil(8));
    let kept_at = w * h;
    let halo_at = kept_at + if job.glowing { hw * h * 2 } else { 0 };
    let deep_at = halo_at + if job.glowing { hw * hh * 3 } else { 0 };
    let words = deep_at + if job.deep { w * h } else { 0 };
    hold(MADE, words * 4)?;
    hold(BACK, (words + strips.each.len()) * 4)?;
    let mut ends = [SAir::new(job.air); 3];
    if let Some(s) = job.sides {
        (ends[1], ends[2]) = (SAir::new(&s.0), SAir::new(&s.1));
    }
    let v = job.view;
    let flags = [floor.is_some(), nook.is_some(), shadow.is_some(), job.air.haze.is_some(), job.air.spot.is_some(), job.sides.is_some(), job.glowing, job.beams, job.lenses, world.shadows, nook.is_some_and(|n| n.floor.is_some()), p.clears > 0, job.soil.is_some(), job.deep, job.pane.is_some(), job.rig.filmed, job.rig.faithful, job.rig.gentle];
    let rings = world.rings(job.t);
    let mut scene = SScene {
        places: [
            (v.eye, v.f),
            (v.focus, v.aspect),
            (v.fwd, job.t as f32),
            (v.right, job.faint),
            (v.up, world.cell),
            (job.rig.key, job.rig.home),
            (job.rig.side, job.bands),
            (job.rig.lamp, floor.map_or(0.0, |f| f.y)),
            (floor.map_or([0.0; 3], |f| f.color), nook.and_then(|n| n.floor).unwrap_or(0.0)),
            (job.soil.unwrap_or([0.0; 3]), shadow.map_or(1.0, |s| s.reach)),
            (nook.map_or([0.0; 3], |n| n.low), shadow.map_or(0.1, |s| s.soft)),
            (shadow.map_or([0.0; 3], |s| s.right), job.bright),
            (shadow.map_or([0.0; 3], |s| s.up), job.air.haze.unwrap_or(1.0)),
            (shadow.map_or([0.0; 3], |s| s.dir), job.air.spot.unwrap_or(1.0)),
            (shadow.map_or([0.0; 3], |s| s.centre), job.air.dim),
        ]
        .map(four),
        n: nook.map_or([4; 3], |n| n.n).into_iter().map(|v| v as u32).chain([job.air.stars.to_bits()]).collect::<Vec<_>>().try_into().ok()?,
        airs: ends,
        floor: floor.map_or([1.0, 1.0, 0.0, 0.0], |f| [f.half[0], f.half[1], f.mid[0], f.mid[1]]),
        sizes: [w, h, ss, bw, bh, 0, strips.tall, bits(&flags) as usize, shadow.map_or(16, |s| s.size), many, hw].map(|x| x as u32),
        blend: job.sides.map_or(0.0, |s| s.2),
        at: [least_at, near_at, cones_at, rough_at, mid_at, far_at, mats_at as usize, kept_at, halo_at, nodes_at, 0, kinds_at, sides_at, boxes_at, glass.is_some_and(|g| g.busy) as usize, rings.len()].map(|x| x as u32),
        sizes_of_glass: glass.map_or([0.0; 4], |g| [g.panes.tiny, g.small, if g.fall.is_none() { 0.0 } else { fall_at as f32 }, 0.0]),
        fill: four((job.fill, 0.0)),
        more: [pond_at, job.pond.map_or(1, |p| p.w), job.pond.map_or(1, |p| p.h), 0, 0, strips.span, deep_at, live_at].map(|x| x as u32),
        panes: job.pane.map_or([[0.0; 4]; 6], |p| p.packed()),
        rings: std::array::from_fn(|i| rings.get(i).map_or([0.0; 4], |r| r.1)),
        ringed: std::array::from_fn(|i| rings.get(i).map_or(0, |r| r.0)),
    };
    scene.at[10] = room as u32;
    let scenes: Vec<SScene> = strips.each.iter().map(|&(top, from)| {
        scene.sizes[5] = from as u32;
        (scene.more[3], scene.more[4]) = (top as u32, strips.tall.min((top + strips.span).min(h) - from) as u32);
        scene
    }).collect();
    Some(Laid { loads, scenes, words, panes: if glass.is_some() { p.panes } else { 0 } })
}

pub fn word(view: &[u8], i: usize) -> usize {
    view.get(i * 4..i * 4 + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes) as usize
}

pub fn drawn(view: &[u8], (w, h): (usize, usize), glowing: bool, words: usize) -> Drawn {
    let (hw, hh) = (w.div_ceil(8), h.div_ceil(8));
    let kept_at = w * h;
    let halo_at = kept_at + if glowing { hw * h * 2 } else { 0 };
    let deep_at = halo_at + if glowing { hw * hh * 3 } else { 0 };
    let out = view[..kept_at * 4].to_vec();
    let deep = view[deep_at * 4..words * 4].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    if !glowing {
        return Drawn { out, kept: vec![], halo: vec![], deep };
    }
    let mut kept = Vec::with_capacity(w * h);
    (0..h).for_each(|y| kept.extend_from_slice(&view[(kept_at + y * hw * 2) * 4..][..w]));
    let halo = view[halo_at * 4..deep_at * 4].chunks_exact(12).map(|c| [0, 4, 8].map(|i| f32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]))).collect();
    Drawn { out, kept, halo, deep }
}
