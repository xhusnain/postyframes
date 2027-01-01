use std::{process::Command, sync::OnceLock};

pub const WHITE: f32 = 203.0;
pub const PEAK: f32 = 1000.0;
const STEPS: usize = 1 << 14;

const FILTER: &str = "setsar=1,setparams=range=tv:colorspace=bt2020nc:color_primaries=bt2020:color_trc=smpte2084";
const CORNER: &str = ":chroma_location=topleft";
pub const X265: &str = "log-level=error:hdr10=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:range=limited:chromaloc=2:master-display=G(8500,39850)B(6550,2300)R(35400,14600)WP(15635,16450)L(10000000,1):max-cll=1000,0:frame-threads=1:rc-lookahead=10";

pub fn filter() -> &'static str {
    static KNOWN: OnceLock<String> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let known = Command::new("ffmpeg").args(["-hide_banner", "-h", "filter=setparams"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("chroma_location"));
        format!("{FILTER}{}", if known { CORNER } else { "" })
    })
}

pub fn able() -> bool {
    Command::new("ffmpeg").args(["-hide_banner", "-encoders"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("libx265"))
}

fn pq(nits: f64) -> f64 {
    let (m1, m2) = (2610.0 / 16384.0, 2523.0 / 4096.0 * 128.0);
    let (c1, c2, c3) = (3424.0 / 4096.0, 2413.0 / 4096.0 * 32.0, 2392.0 / 4096.0 * 32.0);
    let y = (nits / 10000.0).clamp(0.0, 1.0).powf(m1);
    ((c1 + c2 * y) / (1.0 + c3 * y)).powf(m2)
}

struct Tables {
    base: Vec<f32>,
    light: [f32; 256],
    signal: Vec<f32>,
}

fn tables() -> &'static Tables {
    static MADE: OnceLock<Tables> = OnceLock::new();
    MADE.get_or_init(|| Tables {
        base: (0..65536).map(|v| (v as f32 / 65535.0).powf(2.4) * WHITE).collect(),
        light: std::array::from_fn(|v| (v as f32 / 255.0).powf(2.4) * (PEAK - WHITE)),
        signal: (0..=STEPS).map(|i| pq((i as f64 / STEPS as f64).powi(4) * PEAK as f64) as f32).collect(),
    })
}

fn wide([r, g, b]: [f32; 3]) -> [f32; 3] {
    [0.6274 * r + 0.3293 * g + 0.0433 * b, 0.0691 * r + 0.9195 * g + 0.0114 * b, 0.0164 * r + 0.0880 * g + 0.8956 * b]
}

pub fn frame(base: &[u8], light: Option<&[u8]>, (w, h): (usize, usize), out: &mut Vec<u8>) {
    let t = tables();
    let code = |nits: f32| t.signal[((nits / PEAK).clamp(0.0, 1.0).sqrt().sqrt() * STEPS as f32 + 0.5) as usize];
    let (half, low) = (w / 2, h / 2);
    out.clear();
    out.resize((w * h + 2 * half * low) * 2, 0);
    let (luma, chroma) = out.split_at_mut(w * h * 2);
    let (blue, red) = chroma.split_at_mut(half * low * 2);
    let mut tones = vec![[0.0f32; 2]; w * h];
    for (i, (px, (y, tone))) in base.as_chunks::<8>().0.iter().zip(luma.as_chunks_mut::<2>().0.iter_mut().zip(&mut tones)).enumerate() {
        let mut nits: [f32; 3] = std::array::from_fn(|c| t.base[u16::from_le_bytes([px[c * 2], px[c * 2 + 1]]) as usize]);
        if let Some(more) = light {
            (0..3).for_each(|c| nits[c] += t.light[more[i * 4 + c] as usize]);
        }
        let [r, g, b] = wide(nits).map(code);
        let grey = 0.2627 * r + 0.6780 * g + 0.0593 * b;
        *y = (((219.0 * grey + 16.0) * 4.0 + 0.5) as u16).to_le_bytes();
        *tone = [(b - grey) / 1.8814, (r - grey) / 1.4746];
    }
    for j in 0..low {
        let rows = [(j * 2).saturating_sub(1), j * 2, (j * 2 + 1).min(h - 1)];
        for i in 0..half {
            let cols = [(i * 2).saturating_sub(1), i * 2, (i * 2 + 1).min(w - 1)];
            let mut sum = [0.0f32; 2];
            for (y, more) in rows.iter().zip([1.0, 2.0, 1.0]) {
                for (x, much) in cols.iter().zip([1.0, 2.0, 1.0]) {
                    let tone = tones[y * w + x];
                    (0..2).for_each(|c| sum[c] += tone[c] * more * much / 16.0);
                }
            }
            let [u, v] = sum.map(|s| (((224.0 * s + 128.0) * 4.0 + 0.5) as u16).to_le_bytes());
            blue[(j * half + i) * 2..][..2].copy_from_slice(&u);
            red[(j * half + i) * 2..][..2].copy_from_slice(&v);
        }
    }
}

pub fn eight(image: &[u8]) -> Vec<u8> {
    image.as_chunks::<2>().0.iter().map(|v| (u16::from_le_bytes(*v).saturating_add(2) >> 2).min(255) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(grey: u16, light: Option<u8>) -> [u16; 3] {
        let base: Vec<u8> = (0..4).flat_map(|_| [grey, grey, grey, 65535]).flat_map(u16::to_le_bytes).collect();
        let more = light.map(|v| [v, v, v, v].repeat(4));
        let mut out = vec![];
        frame(&base, more.as_deref(), (2, 2), &mut out);
        [0, 4, 5].map(|i| u16::from_le_bytes([out[i * 2], out[i * 2 + 1]]))
    }

    #[test]
    fn white_is_203_nits_and_only_light_goes_above_it() {
        assert!((pq(203.0) - 0.5807).abs() < 0.0002);
        assert_eq!(seen(65535, None), [573, 512, 512]);
        assert_eq!(seen(0, None), [64, 512, 512]);
        assert_eq!(seen(65535, Some(0)), [573, 512, 512]);
        assert_eq!(seen(65535, Some(255)), [723, 512, 512]);
        assert_eq!(seen(0, Some(255))[1..], [512, 512]);
    }
}
