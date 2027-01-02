use super::{World, dot, sub};

const GRID: usize = 48;

impl World {
    pub fn backdrop(&self, t: f64, w: usize, h: usize) -> Vec<[f32; 4]> {
        let began = std::time::Instant::now();
        let v = self.view(t, w, h);
        let pick: Vec<bool> = self.things.iter().map(|th| !th.ground && th.inside.iter().any(|g| self.groups[*g].scenery)).collect();
        if !pick.contains(&true) {
            return vec![];
        }
        let mut hit = [[false; GRID]; GRID];
        let cells = GRID as f32;
        for tri in self.set_of(t, std::env::var_os("PB_ROUGH").is_some(), Some(&pick)).iter() {
            let depth = tri.p.map(|p| dot(sub(p, v.eye), v.fwd));
            if depth.iter().any(|z| *z < 0.05) {
                continue;
            }
            let on: [(f32, f32); 3] = std::array::from_fn(|k| {
                let d = sub(tri.p[k], v.eye);
                ((dot(d, v.right) * v.f / v.aspect / depth[k] + 1.0) * 0.5 * cells, (1.0 - dot(d, v.up) * v.f / depth[k]) * 0.5 * cells)
            });
            let middle = ((on[0].0 + on[1].0 + on[2].0) / 3.0, (on[0].1 + on[1].1 + on[2].1) / 3.0);
            for (x, y) in on.into_iter().chain([middle]) {
                if x >= 0.0 && y >= 0.0 && x < cells && y < cells {
                    hit[y as usize][x as usize] = true;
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
                        hit[y][x] = true;
                    }
                }
            }
        }
        let (across, down) = (w as f32 / cells, h as f32 / cells);
        let mut out = vec![];
        for (y, row) in hit.iter().enumerate() {
            let mut x = 0;
            while x < GRID {
                let from = x;
                while x < GRID && row[x] {
                    x += 1;
                }
                if x > from {
                    out.push([from as f32 * across, y as f32 * down, x as f32 * across, (y + 1) as f32 * down]);
                }
                x += 1;
            }
        }
        eprintln!("BACK {:.1}", began.elapsed().as_secs_f64() * 1000.0);
        out
    }
}
