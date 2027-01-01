use gltf::image::{Data, Format};
use std::collections::HashMap;

type Hsv = [f32; 3];

const VIVID: f32 = 0.42;

fn hsv([r, g, b]: [f32; 3]) -> Hsv {
    let (top, low) = (r.max(g).max(b), r.min(g).min(b));
    let wide = top - low;
    let hue = if wide < 1e-5 {
        0.0
    } else if top == r {
        60.0 * ((g - b) / wide).rem_euclid(6.0)
    } else if top == g {
        60.0 * ((b - r) / wide + 2.0)
    } else {
        60.0 * ((r - g) / wide + 4.0)
    };
    [hue, if top > 0.0 { wide / top } else { 0.0 }, top]
}

fn rgb([h, s, v]: Hsv) -> [f32; 3] {
    [5.0, 3.0, 1.0].map(|n: f32| {
        let k = (n + h / 60.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

fn alike(main: Hsv, c: Hsv) -> bool {
    if main[1] < VIVID {
        return c[1] < VIVID && (c[2] - main[2]).abs() < 0.16 && (c[1] - main[1]).abs() < 0.2;
    }
    let apart = (c[0] - main[0]).rem_euclid(360.0);
    c[1] > 0.3 && c[2] > 0.06 && apart.min(360.0 - apart) < 26.0
}

fn moved(main: Hsv, to: Hsv, c: Hsv) -> [f32; 3] {
    let part = |i: usize| if main[i] > 0.02 { c[i] / main[i] } else { 1.0 };
    rgb([to[0], if main[1] < VIVID { to[1] } else { (to[1] * part(1)).min(1.0) }, (to[2] * part(2)).min(1.0)])
}

fn main_of(seen: &[(Hsv, f32)]) -> Option<Hsv> {
    let all: f32 = seen.iter().map(|s| s.1).sum();
    let mut bins: HashMap<(bool, i32), (f32, Hsv)> = HashMap::new();
    for (c, much) in seen {
        let vivid = c[1] >= VIVID && c[2] > 0.15;
        let b = bins.entry((vivid, if vivid { (c[0] / 15.0) as i32 } else { (c[2] * 8.0) as i32 })).or_insert((0.0, [0.0; 3]));
        b.0 += much;
        (0..3).for_each(|i| b.1[i] += c[i] * much);
    }
    let most = |vivid: bool, least: f32| {
        bins.iter().filter(|(k, b)| k.0 == vivid && b.0 > all * least && (vivid || b.1[2] / b.0 > 0.2)).max_by(|a, b| a.1.0.total_cmp(&b.1.0).then(b.0.cmp(a.0))).map(|(_, b)| b.1.map(|v| v / b.0))
    };
    most(true, 0.04).or_else(|| most(false, 0.0))
}

fn at(img: &Data, u: f32, v: f32) -> Option<[f32; 3]> {
    let wide = match img.format {
        Format::R8G8B8 => 3,
        Format::R8G8B8A8 => 4,
        _ => return None,
    };
    let on = |t: f32, n: u32| ((t.rem_euclid(1.0) * n as f32) as u32).min(n.saturating_sub(1)) as usize;
    let i = (on(v, img.height) * img.width as usize + on(u, img.width)) * wide;
    Some([0, 1, 2].map(|k| img.pixels.get(i + k).map_or(0.0, |p| *p as f32 / 255.0)))
}

pub fn paint(doc: &gltf::Document, buffers: &[gltf::buffer::Data], images: &mut [Data], to: [f32; 3]) -> Result<HashMap<usize, [f32; 3]>, String> {
    let curve = |v: f32| if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    let flat = |m: &gltf::Material| {
        let f = m.pbr_metallic_roughness().base_color_factor();
        [curve(f[0]), curve(f[1]), curve(f[2])]
    };
    let mut seen: Vec<(Hsv, f32)> = vec![];
    for p in doc.meshes().flat_map(|m| m.primitives().collect::<Vec<_>>()) {
        let m = p.material();
        let r = p.reader(|b| Some(&buffers[b.index()]));
        let Some(pos) = r.read_positions().map(|p| p.collect::<Vec<_>>()) else { continue };
        let on: Vec<usize> = r.read_indices().map_or((0..pos.len()).collect(), |i| i.into_u32().map(|k| k as usize).collect());
        let tex = m.pbr_metallic_roughness().base_color_texture();
        let uv: Option<Vec<[f32; 2]>> = tex.as_ref().and_then(|t| r.read_tex_coords(t.tex_coord())).map(|t| t.into_f32().collect());
        for t in on.chunks_exact(3).filter(|t| t.iter().all(|k| *k < pos.len())) {
            let side = |k: usize| [0, 1, 2].map(|i| pos[t[k]][i] - pos[t[0]][i]);
            let (a, b) = (side(1), side(2));
            let area = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]].iter().map(|v| v * v).sum::<f32>().sqrt();
            let c = match (&tex, &uv) {
                (Some(x), Some(uv)) => {
                    let mid = [0, 1].map(|i| t.iter().filter_map(|k| uv.get(*k)).map(|v| v[i]).sum::<f32>() / 3.0);
                    images.get(x.texture().source().index()).and_then(|i| at(i, mid[0], mid[1]))
                }
                _ => Some(flat(&m)),
            };
            seen.extend(c.map(|c| (hsv(c), area)));
        }
    }
    let main = main_of(&seen).ok_or("its colours can't be painted: they come from no picture or colour that can be read")?;
    let to = hsv(to);
    let mut done = vec![];
    let mut own = HashMap::new();
    for m in doc.materials() {
        match m.pbr_metallic_roughness().base_color_texture().map(|t| t.texture().source().index()) {
            Some(k) if !done.contains(&k) => {
                done.push(k);
                let Some(img) = images.get_mut(k) else { continue };
                let wide = match img.format {
                    Format::R8G8B8 => 3,
                    Format::R8G8B8A8 => 4,
                    _ => continue,
                };
                for p in img.pixels.chunks_exact_mut(wide) {
                    let c = hsv([0, 1, 2].map(|i| p[i] as f32 / 255.0));
                    if alike(main, c) {
                        let c = moved(main, to, c);
                        (0..3).for_each(|i| p[i] = (c[i] * 255.0).round().clamp(0.0, 255.0) as u8);
                    }
                }
            }
            None => {
                let c = hsv(flat(&m));
                if let Some(i) = m.index().filter(|_| alike(main, c)) {
                    let line = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
                    own.insert(i, moved(main, to, c).map(line));
                }
            }
            _ => {}
        }
    }
    Ok(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hue_goes_there_and_back_and_shades_stay_shades() {
        for c in [[0.2, 0.5, 0.9], [0.9, 0.6, 0.1], [0.4, 0.4, 0.4], [0.8, 0.1, 0.12]] {
            assert!(rgb(hsv(c)).iter().zip(c).all(|(a, b)| (a - b).abs() < 1e-4), "{c:?}");
        }
        let (main, red) = (hsv([0.95, 0.65, 0.15]), hsv([0.8, 0.15, 0.12]));
        let dark = moved(main, red, hsv([0.475, 0.325, 0.075]));
        assert!((dark[0] - 0.4).abs() < 0.01 && dark[1] < 0.12, "{dark:?}");
        assert!(alike(main, hsv([0.8, 0.5, 0.1])) && !alike(main, hsv([0.35, 0.38, 0.5])) && !alike(main, hsv([0.9, 0.9, 0.88])));
    }

    #[test]
    fn the_main_colour_is_the_vivid_one_even_when_grey_covers_more() {
        let grey = hsv([0.36, 0.38, 0.48]);
        assert!(main_of(&[(grey, 8.0), (hsv([0.95, 0.65, 0.15]), 2.0)]).unwrap()[1] > 0.6);
        assert!(main_of(&[(grey, 8.0), (hsv([0.9, 0.1, 0.1]), 0.1)]).unwrap()[1] < 0.4);
    }
}
