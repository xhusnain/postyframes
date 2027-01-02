use super::clash::{Bounds, Still};
use super::{V3, View, World, dot, sub};
use rayon::prelude::*;
use std::sync::{Mutex, PoisonError};

const GRID: usize = 48;

type Cells = [u64; GRID];

#[derive(Default)]
pub(super) struct Behind {
    still: Mutex<Option<Still>>,
    last: Mutex<Option<(Vec<u32>, Cells)>>,
}

fn seen_at(v: &View, p: V3) -> Option<(f32, f32)> {
    let d = sub(p, v.eye);
    let z = dot(d, v.fwd);
    let cells = GRID as f32;
    (z >= 0.05).then(|| ((dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5 * cells, (1.0 - dot(d, v.up) * v.f / z) * 0.5 * cells))
}

fn mark(hit: &mut Cells, on: [(f32, f32); 3]) {
    let cells = GRID as f32;
    let middle = ((on[0].0 + on[1].0 + on[2].0) / 3.0, (on[0].1 + on[1].1 + on[2].1) / 3.0);
    for (x, y) in on.into_iter().chain([middle]) {
        if x >= 0.0 && y >= 0.0 && x < cells && y < cells {
            hit[y as usize] |= 1 << x as usize;
        }
    }
    let span = |all: [f32; 3]| {
        let (lo, hi) = (all.iter().copied().fold(f32::MAX, f32::min), all.iter().copied().fold(f32::MIN, f32::max));
        (lo - 0.5).ceil().clamp(0.0, cells) as usize..(hi + 0.5).floor().clamp(0.0, cells) as usize
    };
    for y in span(on.map(|p| p.1)) {
        for x in span(on.map(|p| p.0)) {
            let at = (x as f32 + 0.5, y as f32 + 0.5);
            let side: [f32; 3] = std::array::from_fn(|k| {
                let (a, b) = (on[k], on[(k + 1) % 3]);
                (b.0 - a.0) * (at.1 - a.1) - (b.1 - a.1) * (at.0 - a.0)
            });
            if side.iter().all(|s| *s >= 0.0) || side.iter().all(|s| *s <= 0.0) {
                hit[y] |= 1 << x;
            }
        }
    }
}

fn both(mut a: Cells, b: Cells) -> Cells {
    a.iter_mut().zip(b).for_each(|(a, b)| *a |= b);
    a
}

fn outside(v: &View, (lo, hi): &Bounds) -> bool {
    let on: Vec<Option<(f32, f32)>> = (0..8).map(|k| seen_at(v, [0, 1, 2].map(|c| if k >> c & 1 == 1 { hi[c] } else { lo[c] }))).collect();
    if on.iter().all(Option::is_none) {
        return true;
    }
    let past = |out: &dyn Fn((f32, f32)) -> bool| on.iter().all(|p| p.is_some_and(out));
    let far = GRID as f32 + 1.0;
    past(&|p| p.0 < -1.0) || past(&|p| p.0 > far) || past(&|p| p.1 < -1.0) || past(&|p| p.1 > far)
}

fn drawn<'a>(v: &View, faces: impl Iterator<Item = &'a [V3; 3]>) -> Cells {
    let mut hit = [0; GRID];
    for face in faces {
        if let [Some(a), Some(b), Some(c)] = face.map(|p| seen_at(v, p)) {
            mark(&mut hit, [a, b, c]);
        }
    }
    hit
}

impl World {
    pub fn backdrop(&self, t: f64, w: usize, h: usize, moving: bool) -> Vec<[f32; 4]> {
        let set = |k: &str| std::env::var_os(k).is_some();
        if set("PB_NONE") || (!moving && (set("PB_FULL") || set("PB_OLD"))) {
            return vec![];
        }
        let reference = |rough: bool| {
            let pick: Vec<bool> = (0..self.things.len()).map(|k| self.scenery().contains(&k)).collect();
            let laid: Vec<[V3; 3]> = self.set_of(t, rough, Some(&pick)).iter().map(|l| l.p).collect();
            drawn(&self.view(t, w, h), laid.iter())
        };
        let began = std::time::Instant::now();
        let hit = if set("PB_OLD") { reference(false) } else if !moving && set("PB_ROUGH") { reference(true) } else { self.cells(t, w, h, moving) };
        eprintln!("BACK {:.2}", began.elapsed().as_secs_f64() * 1000.0);
        if set("PB_SAME") && moving {
            eprintln!("SAME {}", hit == reference(false));
        }
        let (across, down) = (w as f32 / GRID as f32, h as f32 / GRID as f32);
        let mut out = vec![];
        for (y, row) in hit.iter().enumerate() {
            let mut x = 0;
            while x < GRID {
                let from = x;
                while x < GRID && row >> x & 1 == 1 {
                    x += 1;
                }
                if x > from {
                    out.push([from as f32 * across, y as f32 * down, x as f32 * across, (y + 1) as f32 * down]);
                }
                x += 1;
            }
        }
        out
    }

    fn scenery(&self) -> Vec<usize> {
        (0..self.things.len()).filter(|k| !self.things[*k].ground && self.things[*k].inside.iter().any(|g| self.groups[*g].scenery)).collect()
    }

    fn cells(&self, t: f64, w: usize, h: usize, moving: bool) -> Cells {
        let busy = self.busy();
        let (rest, loose): (Vec<usize>, Vec<usize>) = self.scenery().into_iter().partition(|k| !busy && self.firm(&self.things[*k]) && !self.heats.iter().any(|h| h.me == *k));
        if rest.is_empty() && (loose.is_empty() || !moving) {
            return [0; GRID];
        }
        let v = self.view(t, w, h);
        let fades = self.fades(t);
        let key: Vec<u32> = [v.eye, v.fwd, v.right, v.up, [v.f, v.aspect, 0.0]].iter().flatten().map(|x| x.to_bits()).chain(rest.iter().map(|k| (fades[*k] > 0.0) as u32)).collect();
        let last = self.behind.last.lock().unwrap_or_else(PoisonError::into_inner).as_ref().filter(|l| l.0 == key).map(|l| l.1);
        let mut kept = self.behind.still.lock().unwrap_or_else(PoisonError::into_inner).take().unwrap_or_else(|| self.at_rest(&[]));
        let mut hit = last.unwrap_or_else(|| {
            let walls = self.walls_at(t, &rest, &mut kept);
            let made = walls.par_iter().filter(|w| fades[w.who] > 0.0 && !outside(&v, &w.around)).map(|w| drawn(&v, w.tri.iter())).reduce(|| [0; GRID], both);
            *self.behind.last.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, made));
            made
        });
        if moving && !loose.is_empty() {
            let walls = self.walls_at(t, &loose, &mut kept);
            hit = both(hit, walls.par_iter().filter(|w| !outside(&v, &w.around)).map(|w| drawn(&v, w.tri.iter())).reduce(|| [0; GRID], both));
        }
        *self.behind.still.lock().unwrap_or_else(PoisonError::into_inner) = Some(kept);
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenery_from_the_store_of_what_rests_gives_the_cells_of_scenery_laid_at_every_moment() {
        let inside = r#"<mesh shape="sphere" size="2 2 2" pos="-1.5 3 -1"></mesh><mesh shape="fir" size="1.6 5 1.6" pos="1 1.6 -1"></mesh><mesh shape="box" size="1 1 1" pos="{t - 1} 5 0"></mesh><mesh shape="sphere" size="1 1 1" pos="0 1 0" opacity="{t < 1 ? 0 : 1}"></mesh><mesh shape="sphere" size="1 1 1" pos="30 1 0"></mesh><mesh shape="grass" size="3 1 3" pos="0 0 1" wind="1"></mesh>"#;
        let page = scraper::Html::parse_fragment(&format!("<world camera=\"{{t}} 3 12\" look=\"0 3 0\"><group scenery=\"on\">{inside}</group></world>"));
        let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        let w = super::super::read(e, std::path::Path::new("."), 3.0, (1080, 1920, 30.0), &[]).unwrap_or_else(|m| panic!("{m}"));
        for frame in (0..90).step_by(6).chain([84, 84]) {
            let t = frame as f64 / 30.0;
            let pick: Vec<bool> = (0..w.things.len()).map(|k| w.scenery().contains(&k)).collect();
            let laid: Vec<[V3; 3]> = w.set_of(t, false, Some(&pick)).iter().map(|l| l.p).collect();
            let want = drawn(&w.view(t, 1080, 1920), laid.iter());
            assert_eq!(w.cells(t, 1080, 1920, true), want, "{t}");
            let first = w.cells(t, 1080, 1920, false);
            assert!(first.iter().zip(want).all(|(a, b)| *a & !b == 0) && first.iter().any(|r| *r != 0), "{t}");
        }
        assert!(w.behind.still.lock().unwrap().is_some());
    }
}
