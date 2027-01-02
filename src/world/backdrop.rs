use super::{V3, View, World, dot, sub};
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

const GRID: usize = 48;

type Cells = [u64; GRID];

struct Part {
    who: usize,
    corners: Vec<V3>,
    tris: Vec<[u32; 3]>,
}

#[derive(Default)]
pub(super) struct Behind {
    laid: OnceLock<Vec<Part>>,
    last: Mutex<Option<(Vec<u32>, Cells)>>,
}

fn part(who: usize, faces: impl Iterator<Item = [V3; 3]>) -> Part {
    let (mut corners, mut known) = (vec![], HashMap::new());
    let tris = faces.map(|face| face.map(|p| *known.entry(p.map(f32::to_bits)).or_insert_with(|| {
        corners.push(p);
        corners.len() as u32 - 1
    }))).collect();
    Part { who, corners, tris }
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

impl World {
    pub fn backdrop(&self, t: f64, w: usize, h: usize) -> Vec<[f32; 4]> {
        if std::env::var_os("PB_NONE").is_some() {
            return vec![];
        }
        let began = std::time::Instant::now();
        let hit = self.cells(t, w, h, std::env::var_os("PB_OLD").is_none() && !self.busy() && self.heats.is_empty());
        eprintln!("BACK {:.2}", began.elapsed().as_secs_f64() * 1000.0);
        if std::env::var_os("PB_SAME").is_some() {
            eprintln!("SAME {}", hit == self.cells(t, w, h, false));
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

    fn cells(&self, t: f64, w: usize, h: usize, keep: bool) -> Cells {
        let pick: Vec<bool> = self.things.iter().map(|th| !th.ground && th.inside.iter().any(|g| self.groups[*g].scenery)).collect();
        if !pick.contains(&true) {
            return [0; GRID];
        }
        let v = self.view(t, w, h);
        if !keep {
            return self.cells_now(t, &v, &pick);
        }
        let firm: Vec<bool> = self.things.iter().zip(&pick).map(|(th, p)| *p && self.firm(th)).collect();
        let laid = self.behind.laid.get_or_init(|| (0..self.things.len()).into_par_iter().filter(|k| firm[*k]).map(|k| part(k, self.moved(t, self.alone(t, false, &|who| who == k, None)).iter().map(|l| l.p))).collect());
        let fades = self.fades(t);
        let key: Vec<u32> = [v.eye, v.fwd, v.right, v.up, [v.f, v.aspect, 0.0]].iter().flatten().map(|x| x.to_bits()).chain(laid.iter().map(|p| (fades[p.who] > 0.0) as u32)).collect();
        let last = self.behind.last.lock().unwrap_or_else(PoisonError::into_inner).as_ref().filter(|l| l.0 == key).map(|l| l.1);
        let still = last.unwrap_or_else(|| {
            let made = laid.par_iter().filter(|p| fades[p.who] > 0.0).map(|p| {
                let on: Vec<Option<(f32, f32)>> = p.corners.iter().map(|c| seen_at(&v, *c)).collect();
                let mut hit = [0; GRID];
                for tri in &p.tris {
                    if let [Some(a), Some(b), Some(c)] = tri.map(|k| on[k as usize]) {
                        mark(&mut hit, [a, b, c]);
                    }
                }
                hit
            }).reduce(|| [0; GRID], both);
            *self.behind.last.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, made));
            made
        });
        let loose: Vec<bool> = pick.iter().zip(&firm).map(|(p, f)| *p && !*f).collect();
        if loose.contains(&true) { both(still, self.cells_now(t, &v, &loose)) } else { still }
    }

    fn cells_now(&self, t: f64, v: &View, pick: &[bool]) -> Cells {
        let mut hit = [0; GRID];
        for tri in self.set_of(t, false, Some(pick)).iter() {
            if let [Some(a), Some(b), Some(c)] = tri.p.map(|p| seen_at(v, p)) {
                mark(&mut hit, [a, b, c]);
            }
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenery_laid_once_gives_the_cells_of_scenery_laid_at_every_moment() {
        let inside = r#"<mesh shape="sphere" size="2 2 2" pos="-1.5 3 -1"></mesh><mesh shape="fir" size="1.6 5 1.6" pos="1 1.6 -1"></mesh><mesh shape="box" size="1 1 1" pos="{t - 1} 5 0"></mesh><mesh shape="sphere" size="1 1 1" pos="0 1 0" opacity="{t < 1 ? 0 : 1}"></mesh><mesh shape="grass" size="3 1 3" pos="0 0 1" wind="1"></mesh>"#;
        let page = scraper::Html::parse_fragment(&format!("<world camera=\"{{t}} 3 12\" look=\"0 3 0\"><group scenery=\"on\">{inside}</group></world>"));
        let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        let w = super::super::read(e, std::path::Path::new("."), 3.0, (1080, 1920, 30.0), &[]).unwrap_or_else(|m| panic!("{m}"));
        for frame in (0..90).step_by(6).chain([84, 84]) {
            let t = frame as f64 / 30.0;
            let kept = w.cells(t, 1080, 1920, true);
            assert_eq!(kept, w.cells(t, 1080, 1920, false), "{t}");
            assert!(kept.iter().any(|r| *r != 0), "{t}");
        }
        assert!(w.behind.laid.get().is_some_and(|l| l.len() >= 2));
    }
}
