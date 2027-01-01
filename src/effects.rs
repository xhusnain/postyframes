use crate::{
    css::split_top,
    style::{Color, Units, args, color},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use vello_cpu::{
    Pixmap,
    kurbo::{Affine, Rect},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Share,
    Size,
    Angle,
}

pub struct Slot {
    pub word: &'static str,
    pub unit: Unit,
    pub usual: f64,
    pub low: f64,
    pub high: f64,
    pub none: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sort {
    Tone,
    Near,
    Live,
}

pub struct Spec {
    pub name: &'static str,
    pub sort: Sort,
    pub slots: &'static [Slot],
    pub inks: &'static [[u8; 3]],
}

const fn slot(word: &'static str, unit: Unit, usual: f64, low: f64, high: f64, none: Option<f64>) -> Slot {
    Slot { word, unit, usual, low, high, none }
}

const fn amount(usual: f64) -> Slot {
    slot("amount", Unit::Share, usual, 0.0, 1.0, Some(0.0))
}

const fn factor() -> Slot {
    slot("factor", Unit::Share, 1.0, 0.0, 10.0, Some(1.0))
}

const fn either(word: &'static str) -> Slot {
    slot(word, Unit::Share, 0.3, -1.0, 1.0, Some(0.0))
}

const fn spec(name: &'static str, sort: Sort, slots: &'static [Slot], inks: &'static [[u8; 3]]) -> Spec {
    Spec { name, sort, slots, inks }
}

pub const ALL: &[Spec] = &[
    spec("brightness", Sort::Tone, &[factor()], &[]),
    spec("contrast", Sort::Tone, &[factor()], &[]),
    spec("saturate", Sort::Tone, &[factor()], &[]),
    spec("grayscale", Sort::Tone, &[amount(1.0)], &[]),
    spec("sepia", Sort::Tone, &[amount(1.0)], &[]),
    spec("invert", Sort::Tone, &[amount(1.0)], &[]),
    spec("hue-rotate", Sort::Tone, &[slot("angle", Unit::Angle, 0.0, -3600.0, 3600.0, Some(0.0))], &[]),
    spec("exposure", Sort::Tone, &[slot("stops", Unit::Share, 0.5, -5.0, 5.0, Some(0.0))], &[]),
    spec("warmth", Sort::Tone, &[either("amount")], &[]),
    spec("tint", Sort::Tone, &[either("amount")], &[]),
    spec("vibrance", Sort::Tone, &[either("amount")], &[]),
    spec("highlights", Sort::Tone, &[either("amount")], &[]),
    spec("shadows", Sort::Tone, &[either("amount")], &[]),
    spec("fade", Sort::Tone, &[amount(0.3)], &[]),
    spec("split-tone", Sort::Tone, &[amount(0.35)], &[[20, 90, 110], [255, 176, 96]]),
    spec("duotone", Sort::Tone, &[amount(1.0)], &[[28, 20, 74], [255, 214, 165]]),
    spec("posterize", Sort::Tone, &[slot("steps", Unit::Share, 5.0, 2.0, 32.0, None)], &[]),
    spec("threshold", Sort::Tone, &[slot("level", Unit::Share, 0.5, 0.0, 1.0, None)], &[[17, 17, 17], [255, 255, 255]]),
    spec("cube", Sort::Tone, &[amount(1.0)], &[]),
    spec("grade", Sort::Tone, &[amount(1.0)], &[]),
    spec("vignette", Sort::Near, &[amount(0.5), slot("size", Unit::Share, 0.35, 0.0, 1.0, None)], &[]),
    spec("split", Sort::Near, &[slot("size", Unit::Size, 0.006, 0.0, 400.0, Some(0.0)), slot("angle", Unit::Angle, 0.0, -360.0, 360.0, None)], &[]),
    spec("pixelate", Sort::Near, &[slot("size", Unit::Size, 0.02, 0.0, 1000.0, Some(0.0))], &[]),
    spec("dots", Sort::Near, &[slot("size", Unit::Size, 0.018, 2.0, 400.0, None)], &[[12, 13, 18]]),
    spec("halftone", Sort::Near, &[slot("size", Unit::Size, 0.012, 3.0, 400.0, None), slot("angle", Unit::Angle, 45.0, -360.0, 360.0, None)], &[[24, 24, 32], [250, 246, 236]]),
    spec("print", Sort::Near, &[slot("size", Unit::Size, 0.01, 3.0, 400.0, None)], &[]),
    spec("dither", Sort::Near, &[slot("size", Unit::Size, 0.004, 1.0, 100.0, None)], &[[24, 24, 32], [250, 246, 236]]),
    spec("hatch", Sort::Near, &[slot("size", Unit::Size, 0.011, 4.0, 200.0, None)], &[[30, 30, 44], [250, 246, 236]]),
    spec("sketch", Sort::Near, &[amount(1.0)], &[[36, 36, 46], [250, 247, 240]]),
    spec("sharpen", Sort::Near, &[slot("amount", Unit::Share, 0.5, 0.0, 3.0, Some(0.0))], &[]),
    spec("lens-blur", Sort::Near, &[slot("size", Unit::Size, 0.02, 0.0, 300.0, Some(0.0))], &[]),
    spec("tilt-shift", Sort::Near, &[slot("size", Unit::Size, 0.014, 0.0, 200.0, Some(0.0)), slot("place", Unit::Share, 0.5, 0.0, 1.0, None), slot("band", Unit::Share, 0.3, 0.0, 1.0, None)], &[]),
    spec("streak", Sort::Near, &[slot("size", Unit::Size, 0.05, 0.0, 1000.0, Some(0.0)), slot("angle", Unit::Angle, 0.0, -360.0, 360.0, None)], &[]),
    spec("glow", Sort::Near, &[amount(0.5), slot("size", Unit::Size, 0.03, 1.0, 400.0, None), slot("from", Unit::Share, 0.6, 0.0, 1.0, None)], &[]),
    spec("halation", Sort::Near, &[amount(0.5), slot("size", Unit::Size, 0.012, 1.0, 400.0, None)], &[]),
    spec("outline", Sort::Near, &[slot("size", Unit::Size, 0.008, 0.0, 200.0, Some(0.0))], &[[255, 255, 255]]),
    spec("contour", Sort::Near, &[slot("size", Unit::Size, 0.012, 0.0, 200.0, Some(0.0)), slot("gap", Unit::Size, 0.0, 0.0, 200.0, None), slot("wobble", Unit::Share, 0.0, 0.0, 1.0, None)], &[[255, 255, 255]]),
    spec("firm", Sort::Near, &[amount(1.0)], &[]),
    spec("scanlines", Sort::Near, &[amount(0.3), slot("size", Unit::Size, 0.004, 3.0, 100.0, None)], &[]),
    spec("paper", Sort::Near, &[amount(0.5)], &[]),
    spec("denim", Sort::Near, &[amount(0.6), slot("size", Unit::Size, 0.0, 0.0, 200.0, None)], &[]),
    spec("linen", Sort::Near, &[amount(0.6), slot("size", Unit::Size, 0.0, 0.0, 200.0, None)], &[]),
    spec("knit", Sort::Near, &[amount(0.6), slot("size", Unit::Size, 0.0, 0.0, 200.0, None)], &[]),
    spec("felt", Sort::Near, &[amount(0.6), slot("size", Unit::Size, 0.0, 0.0, 200.0, None)], &[]),
    spec("leather", Sort::Near, &[amount(0.6), slot("size", Unit::Size, 0.0, 0.0, 200.0, None)], &[]),
    spec("wood", Sort::Near, &[amount(0.6), slot("size", Unit::Size, 0.0, 0.0, 200.0, None)], &[]),
    spec("board", Sort::Near, &[amount(0.6), slot("size", Unit::Size, 0.0, 0.0, 200.0, None)], &[]),
    spec("tv", Sort::Live, &[amount(0.7)], &[]),
    spec("vhs", Sort::Live, &[amount(0.6)], &[]),
    spec("grain", Sort::Live, &[amount(0.1), slot("size", Unit::Size, 0.0016, 1.0, 20.0, None)], &[]),
    spec("dust", Sort::Live, &[amount(0.4)], &[]),
    spec("light-leak", Sort::Live, &[amount(0.6)], &[[255, 70, 30], [255, 190, 90]]),
    spec("film-burn", Sort::Live, &[amount(0.5)], &[]),
    spec("ripple", Sort::Live, &[amount(0.4), slot("x", Unit::Share, 0.5, 0.0, 1.0, None), slot("y", Unit::Share, 0.5, 0.0, 1.0, None)], &[]),
    spec("liquid", Sort::Live, &[amount(0.4), slot("size", Unit::Size, 0.16, 8.0, 4000.0, None)], &[]),
    spec("haze", Sort::Live, &[amount(0.5)], &[]),
    spec("bend", Sort::Near, &[either("amount")], &[]),
    spec("fluted", Sort::Near, &[slot("size", Unit::Size, 0.06, 0.0, 1000.0, Some(0.0))], &[]),
    spec("rain", Sort::Live, &[amount(0.6), slot("angle", Unit::Angle, 10.0, -60.0, 60.0, None)], &[[222, 232, 245]]),
    spec("snow", Sort::Live, &[amount(0.5), slot("wind", Unit::Share, 0.3, -3.0, 3.0, None)], &[[255, 255, 255]]),
    spec("lights", Sort::Live, &[amount(0.5), slot("size", Unit::Size, 0.12, 8.0, 1000.0, None)], &[[255, 214, 140]]),
    spec("shine", Sort::Near, &[amount(0.5)], &[[255, 246, 226]]),
    spec("zoom-blur", Sort::Near, &[amount(0.3), slot("x", Unit::Share, 0.5, 0.0, 1.0, None), slot("y", Unit::Share, 0.5, 0.0, 1.0, None)], &[]),
    spec("spin-blur", Sort::Near, &[slot("angle", Unit::Angle, 12.0, -180.0, 180.0, Some(0.0)), slot("x", Unit::Share, 0.5, 0.0, 1.0, None), slot("y", Unit::Share, 0.5, 0.0, 1.0, None)], &[]),
    spec("rays", Sort::Near, &[amount(0.6), slot("x", Unit::Share, 0.5, -1.0, 2.0, None), slot("y", Unit::Share, 0.0, -1.0, 2.0, None)], &[]),
    spec("sparkle", Sort::Live, &[amount(0.8)], &[[255, 250, 235]]),
    spec("drops", Sort::Near, &[amount(0.5)], &[]),
    spec("lightning", Sort::Near, &[amount(1.0), slot("x", Unit::Share, 0.5, 0.0, 1.0, None), slot("shape", Unit::Share, 1.0, 1.0, 99.0, None)], &[[170, 190, 255]]),
];

pub const GRADES: &[(&str, &str)] = &[
    ("film", "contrast(0.94) fade(0.35) split-tone(0.3 #1c4a5a #ffcf9a) saturate(0.9)"),
    ("golden", "exposure(0.12) warmth(0.55) shadows(0.2) split-tone(0.3 #5a2c1e #ffd08a) vibrance(0.2)"),
    ("teal-orange", "contrast(1.08) split-tone(0.75 #0b5a72 #ff9a52) vibrance(0.25)"),
    ("noir", "grayscale(1) contrast(1.35) shadows(-0.35)"),
    ("silver", "grayscale(1) contrast(1.08) split-tone(0.15 #26323f #fff2dc)"),
    ("faded", "contrast(0.86) fade(0.7) saturate(0.72) warmth(0.12)"),
    ("bleach", "saturate(0.45) contrast(1.32) highlights(0.15)"),
    ("cold", "warmth(-0.5) contrast(1.06) saturate(0.9) shadows(-0.1)"),
    ("night", "exposure(-0.8) saturate(0.6) warmth(-1) split-tone(0.7 #10264f #a9c4ff) contrast(1.06)"),
    ("vivid", "contrast(1.1) vibrance(0.5) shadows(0.12)"),
    ("clean", "exposure(0.15) shadows(0.25) highlights(-0.1) vibrance(0.15)"),
    ("cross", "contrast(1.16) split-tone(0.45 #0c4a6e #ffe08a) saturate(1.12)"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub which: usize,
    pub n: [f64; 4],
    pub inks: [Color; 2],
    pub mix: f64,
    pub file: Option<Arc<str>>,
    pub cube: Option<Arc<Cube>>,
}

pub struct Cube {
    tag: u64,
    side: usize,
    low: Rgb,
    high: Rgb,
    curves: bool,
    px: Vec<Rgb>,
}

impl PartialEq for Cube {
    fn eq(&self, other: &Cube) -> bool {
        self.tag == other.tag
    }
}

impl std::fmt::Debug for Cube {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:x}", self.tag)
    }
}

impl Cube {
    pub fn read(data: &[u8]) -> Result<Cube, String> {
        let text = std::str::from_utf8(data).map_err(|_| "is not a text file")?;
        let (mut side, mut curves) = (0, false);
        let (mut low, mut high, mut px) = ([0.0; 3], [1.0; 3], vec![]);
        for (i, line) in text.lines().enumerate() {
            let line = line.trim_start_matches('\u{feff}').trim();
            let mut words = line.split_whitespace();
            let Some(first) = words.next().filter(|w| !w.starts_with('#')) else { continue };
            let bad = || format!("has a line {} that can't be read: {}", i + 1, line.chars().take(60).collect::<String>());
            let three = |w: &mut dyn Iterator<Item = &str>| -> Option<Rgb> {
                let v: Vec<f32> = w.map_while(|x| x.parse().ok()).filter(|x: &f32| x.is_finite()).collect();
                v.try_into().ok()
            };
            match first {
                "TITLE" => {}
                "DOMAIN_MIN" => low = three(&mut words).ok_or_else(bad)?,
                "DOMAIN_MAX" => high = three(&mut words).ok_or_else(bad)?,
                "LUT_1D_SIZE" | "LUT_3D_SIZE" => {
                    if side > 0 {
                        return Err("has two tables. Export it with one table only".into());
                    }
                    curves = first == "LUT_1D_SIZE";
                    side = words.next().and_then(|n| n.parse().ok()).filter(|n| (2..=if curves { 65536 } else { 129 }).contains(n)).ok_or_else(bad)?;
                }
                "LUT_3D_INPUT_RANGE" | "LUT_1D_INPUT_RANGE" => {
                    let v: Vec<f32> = words.map_while(|x| x.parse().ok()).collect();
                    let [a, b] = v[..] else { return Err(bad()) };
                    (low, high) = ([a; 3], [b; 3]);
                }
                w if w.starts_with(|c: char| c.is_ascii_alphabetic()) => {}
                _ => px.push(three(&mut line.split_whitespace()).ok_or_else(bad)?),
            }
        }
        let need = if curves { side } else { side * side * side };
        if side == 0 {
            return Err("has no LUT_3D_SIZE line, so it is not a .cube file".into());
        }
        if px.len() != need {
            return Err(format!("says it has {need} colours, but {} are there", px.len()));
        }
        if (0..3).any(|i| high[i] <= low[i]) {
            return Err("has a DOMAIN_MAX that is not above DOMAIN_MIN".into());
        }
        Ok(Cube { tag: crate::film::hash(data), side, low, high, curves, px })
    }

    fn at(&self, c: Rgb) -> Rgb {
        let n = self.side - 1;
        let p: Rgb = std::array::from_fn(|i| ((c[i] - self.low[i]) / (self.high[i] - self.low[i])).clamp(0.0, 1.0) * n as f32);
        let i = p.map(|v| (v as usize).min(n - 1));
        let f: Rgb = std::array::from_fn(|k| p[k] - i[k] as f32);
        if self.curves {
            return std::array::from_fn(|k| self.px[i[k]][k] + (self.px[i[k] + 1][k] - self.px[i[k]][k]) * f[k]);
        }
        let mut order = [0, 1, 2];
        order.sort_by(|a, b| f[*b].total_cmp(&f[*a]));
        let step = [1, self.side, self.side * self.side];
        let mut at = i[0] + step[1] * i[1] + step[2] * i[2];
        let mut out = self.px[at];
        for k in order {
            let last = self.px[at];
            at += step[k];
            out = std::array::from_fn(|n| out[n] + (self.px[at][n] - last[n]) * f[k]);
        }
        out
    }
}

impl Effect {
    pub fn spec(&self) -> &'static Spec {
        &ALL[self.which]
    }

    pub fn idle(&self) -> bool {
        self.mix < 0.002 || self.spec().slots.first().is_some_and(|s| s.none.is_some_and(|v| (self.n[0] - v).abs() < 1e-4))
    }

    pub fn moves(&self) -> bool {
        self.spec().sort == Sort::Live || self.spec().name == "contour" && self.n[2] > 0.0
    }

    pub fn sized(&self, own: Rect) -> Effect {
        let short = own.width().min(own.height());
        let mut out = self.clone();
        for (n, x) in out.n.iter_mut().zip(self.spec().slots) {
            if x.unit == Unit::Size && *n < 0.0 {
                *n = (-*n * short).clamp(x.low, x.high);
            }
        }
        out
    }

    fn off(&self) -> Effect {
        match self.spec().slots.first().and_then(|s| s.none) {
            Some(v) => {
                let mut out = self.clone();
                out.n[0] = v;
                out
            }
            None => Effect { mix: 0.0, ..self.clone() },
        }
    }

    fn toward(&self, to: &Effect, k: f64) -> Effect {
        Effect {
            which: self.which,
            n: std::array::from_fn(|i| self.n[i] + (to.n[i] - self.n[i]) * k),
            inks: std::array::from_fn(|i| self.inks[i].lerp_rect(to.inks[i], k as f32)),
            mix: self.mix + (to.mix - self.mix) * k,
            file: self.file.clone(),
            cube: self.cube.clone(),
        }
    }
}

pub fn alike(a: &[Effect], b: &[Effect]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.which == y.which && x.file == y.file)
}

pub fn between(a: &[Effect], b: &[Effect], k: f64) -> Vec<Effect> {
    let same = |x: &Effect, y: &Effect| x.which == y.which && x.file == y.file;
    if alike(a, b) {
        return a.iter().zip(b).map(|(x, y)| x.toward(y, k)).collect();
    }
    if a.is_empty() || b.is_empty() || b.iter().zip(a).all(|(x, y)| same(x, y)) {
        let long = if a.len() > b.len() { a } else { b };
        return long.iter().enumerate().map(|(i, e)| {
            let (x, y) = (a.get(i).cloned().unwrap_or_else(|| e.off()), b.get(i).cloned().unwrap_or_else(|| e.off()));
            x.toward(&y, k)
        }).collect();
    }
    a.iter().map(|e| e.toward(&e.off(), k)).chain(b.iter().map(|e| e.off().toward(e, k))).collect()
}

pub fn form(s: &Spec) -> String {
    let parts = s.slots.iter().map(|x| match x.unit {
        Unit::Share => x.word.to_string(),
        Unit::Size => format!("{} in px", x.word),
        Unit::Angle => format!("{} in deg", x.word),
    });
    let inks = (0..s.inks.len()).map(|i| ["dark colour", "light colour"][i].to_string());
    format!("{}({})", s.name, parts.chain(inks).collect::<Vec<_>>().join(", "))
}

fn graded(inner: &str, u: &Units) -> Result<Vec<Effect>, String> {
    let known = || format!("grade() knows {}, and how much: grade(golden 0.8). For a look of your own use the single effects, or cube(look.cube)", GRADES.iter().map(|g| g.0).collect::<Vec<_>>().join(", "));
    let words: Vec<&str> = inner.split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    let much = |w: &str| w.strip_suffix('%').map_or_else(|| w.parse::<f64>().ok(), |x| x.parse::<f64>().ok().map(|x| x / 100.0)).filter(|v| (0.0..=1.0).contains(v));
    let (name, k) = match words[..] {
        [name] => (name, 1.0),
        [name, k] => (name, much(k).ok_or_else(known)?),
        _ => return Err(known()),
    };
    let chain = GRADES.iter().find(|g| g.0 == name).ok_or_else(known)?.1;
    let all = split_top(chain, ' ').iter().map(|f| read(f, u)).collect::<Result<Vec<_>, _>>()?;
    Ok(all.into_iter().flatten().map(|e| e.off().toward(&e, k)).collect())
}

pub fn read(f: &str, u: &Units) -> Result<Vec<Effect>, String> {
    let name = f.split('(').next().unwrap_or("").trim();
    let Some(which) = ALL.iter().position(|s| s.name == name) else { return Err(unknown(name, f)) };
    let s = &ALL[which];
    let inner = args(f, name).ok_or_else(|| format!("\"{f}\" needs brackets: {}", form(s)))?;
    if name == "grade" {
        return graded(inner, u);
    }
    let mut n = [0.0; 4];
    s.slots.iter().enumerate().for_each(|(i, x)| n[i] = if x.unit == Unit::Size { -x.usual } else { x.usual });
    let ink = |i: usize| s.inks.get(i).map_or(Color::TRANSPARENT, |c| Color::from_rgb8(c[0], c[1], c[2]));
    let mut inks = [ink(0), ink(1)];
    let mut used = [false; 4];
    let mut painted = 0;
    let mut file: Option<Arc<str>> = None;
    for p in split_top(&inner.replace(',', " , "), ' ').iter().filter(|p| !p.is_empty() && *p != ",") {
        let path = p.trim_start_matches("url(").trim_end_matches(')').trim_matches(['"', '\'']);
        if name == "cube" && path.to_ascii_lowercase().ends_with(".cube") {
            file = Some(path.into());
            continue;
        }
        let bare = p.strip_suffix('%').map(|x| (x, 0.01)).unwrap_or((p, 1.0));
        let (unit, v) = if let Ok(x) = bare.0.parse::<f64>() {
            (Unit::Share, x * bare.1)
        } else if let Some(x) = p.strip_suffix("deg").and_then(|x| x.parse::<f64>().ok()) {
            (Unit::Angle, x)
        } else if let Ok(x) = u.px(p) {
            (Unit::Size, x)
        } else if let (Ok(c), true) = (color(p), painted < s.inks.len()) {
            inks[painted] = c;
            painted += 1;
            continue;
        } else {
            return Err(format!("\"{p}\" does not fit into {}", form(s)));
        };
        let fits = |i: &usize| !used[*i] && (s.slots[*i].unit == unit || v == 0.0 && unit == Unit::Share);
        let Some(i) = (0..s.slots.len()).find(fits) else { return Err(format!("\"{p}\" does not fit into {}", form(s))) };
        let x = &s.slots[i];
        if !(x.low..=x.high).contains(&v) {
            return Err(format!("{name}: {} is {p}, it goes from {} to {}", x.word, x.low, x.high));
        }
        (n[i], used[i]) = (v, true);
    }
    if name == "cube" && file.is_none() {
        return Err("cube() needs a file next to the film: cube(look.cube), or cube(look.cube 0.6) for less of it".into());
    }
    Ok(vec![Effect { which, n, inks, mix: 1.0, file, cube: None }])
}

const MEANT: &[(&str, &str)] = &[
    ("bloom", "glow"),
    ("rgb-split", "split"),
    ("chromatic-aberration", "split"),
    ("aberration", "split"),
    ("noise", "grain"),
    ("film-grain", "grain"),
    ("crt", "tv"),
    ("bokeh", "lens-blur"),
    ("motion-blur", "streak"),
    ("lut", "cube"),
    ("temperature", "warmth"),
    ("saturation", "saturate"),
    ("greyscale", "grayscale"),
    ("mosaic", "pixelate"),
    ("pixels", "pixelate"),
    ("cmyk", "print"),
    ("crosshatch", "hatch"),
    ("engraving", "hatch"),
    ("scratches", "dust"),
    ("stroke", "outline"),
    ("sticker", "contour"),
    ("cutout-line", "contour"),
    ("matte", "firm"),
    ("leak", "light-leak"),
    ("burn", "film-burn"),
    ("led", "dots"),
    ("look", "grade"),
    ("hue", "hue-rotate"),
    ("water", "ripple"),
    ("rings", "ripple"),
    ("wave", "liquid"),
    ("heat", "haze"),
    ("reeded-glass", "fluted"),
    ("glass", "fluted"),
    ("snowfall", "snow"),
    ("sweep", "shine"),
    ("radial-blur", "zoom-blur"),
    ("god-rays", "rays"),
    ("glint", "sparkle"),
    ("glitter", "sparkle"),
    ("droplets", "drops"),
    ("storm", "lightning"),
    ("blackboard", "board"),
    ("chalkboard", "board"),
    ("wool", "knit"),
    ("canvas", "linen"),
    ("cloth", "linen"),
    ("fabric", "linen"),
    ("jeans", "denim"),
];

fn unknown(name: &str, f: &str) -> String {
    if name == "opacity" {
        return "opacity() is not used in filter. Write opacity: 0.5 on the element itself".into();
    }
    if GRADES.iter().any(|g| g.0 == name) {
        return format!("\"{f}\" is not a filter. Did you mean grade({name})?");
    }
    let near = MEANT.iter().find(|m| m.0 == name).map(|m| m.1).or_else(|| crate::silent::near(name, ALL.iter().map(|s| s.name).chain(["blur", "drop-shadow"])));
    match near {
        Some(n) => {
            let how = ALL.iter().find(|s| s.name == n).map_or(format!("{n}()"), |s| if n == "cube" { "cube(look.cube)".into() } else { form(s) });
            format!("\"{f}\" is not a filter. Did you mean {how}?")
        }
        None => format!("\"{f}\" is not a filter. There are blur, drop-shadow, {}", ALL.iter().map(|s| s.name).collect::<Vec<_>>().join(", ")),
    }
}

pub fn useless(v: &str) -> Option<String> {
    let u = Units { em: 16.0, w: 1080.0, h: 1920.0 };
    split_top(v, ' ').iter().filter(|f| !f.contains("var(")).find_map(|f| {
        let list = read(f, &u).ok().filter(|l| l.iter().all(Effect::idle))?;
        let name = list.first()?.spec().name;
        Some(if args(f, name).is_some_and(|a| a.trim().is_empty()) {
            format!("filter: {f} does nothing without a number. Write {name}({})", if name == "hue-rotate" { "90deg" } else { "1.2" })
        } else {
            format!("filter: {f} does nothing. Give it another number, or take it out")
        })
    })
}

mod rays;
mod weather;

type Rgb = [f32; 3];

fn light(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn open(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn shut(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let u = ((v - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn mixed(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn turned(c: Rgb, m: [f32; 9]) -> Rgb {
    std::array::from_fn(|i| c[0] * m[i * 3] + c[1] * m[i * 3 + 1] + c[2] * m[i * 3 + 2])
}

fn flat(c: Color) -> Rgb {
    [c.components[0], c.components[1], c.components[2]]
}

fn lifted(c: Rgb, to: f32) -> Rgb {
    let from = light(c);
    if from < 1e-4 { [to; 3] } else { c.map(|v| v * to / from) }
}

pub fn tone(e: &Effect, c: Rgb) -> Rgb {
    let k = e.n[0] as f32;
    let out = match e.spec().name {
        "brightness" => c.map(|v| v * k),
        "contrast" => c.map(|v| (v - 0.5) * k + 0.5),
        "saturate" => turned(c, [0.213 + 0.787 * k, 0.715 - 0.715 * k, 0.072 - 0.072 * k, 0.213 - 0.213 * k, 0.715 + 0.285 * k, 0.072 - 0.072 * k, 0.213 - 0.213 * k, 0.715 - 0.715 * k, 0.072 + 0.928 * k]),
        "grayscale" => mixed(c, [0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; 3], k),
        "sepia" => mixed(c, turned(c, [0.393, 0.769, 0.189, 0.349, 0.686, 0.168, 0.272, 0.534, 0.131]), k),
        "invert" => c.map(|v| v + (1.0 - 2.0 * v) * k),
        "hue-rotate" => {
            let (s, o) = k.to_radians().sin_cos();
            turned(c, [
                0.213 + o * 0.787 - s * 0.213, 0.715 - o * 0.715 - s * 0.715, 0.072 - o * 0.072 + s * 0.928,
                0.213 - o * 0.213 + s * 0.143, 0.715 + o * 0.285 + s * 0.140, 0.072 - o * 0.072 - s * 0.283,
                0.213 - o * 0.213 - s * 0.787, 0.715 - o * 0.715 + s * 0.715, 0.072 + o * 0.928 + s * 0.072,
            ])
        }
        "exposure" => c.map(|v| {
            let x = open(v) * k.exp2();
            shut(if x > 0.8 && k > 0.0 { 0.8 + 0.2 * (1.0 - (-(x - 0.8) / 0.2).exp()) } else { x })
        }),
        "warmth" => {
            let x = c.map(open);
            let y = [x[0] * (1.0 + 0.30 * k), x[1] * (1.0 + 0.02 * k), x[2] * (1.0 - 0.38 * k)];
            lifted(y, light(x)).map(|v| shut(v.max(0.0)))
        }
        "tint" => {
            let x = c.map(open);
            let y = [x[0] * (1.0 + 0.16 * k), x[1] * (1.0 - 0.14 * k), x[2] * (1.0 + 0.16 * k)];
            lifted(y, light(x)).map(|v| shut(v.max(0.0)))
        }
        "vibrance" => {
            let (n, x) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
            let dull = 1.0 - (x - n);
            let skin = if c[0] > c[1] && c[1] > c[2] { 0.6 } else { 1.0 };
            let l = light(c);
            c.map(|v| l + (v - l) * (1.0 + k * dull * if k > 0.0 { skin } else { 1.0 }))
        }
        "highlights" => {
            let l = light(c);
            let to = l + k * if k > 0.0 { 0.55 * smooth(0.35, 0.95, l) * (1.0 - l) } else { 0.26 * smooth(0.4, 1.0, l) };
            lifted(c, to)
        }
        "shadows" => {
            let l = light(c);
            let to = l + k * 0.9 * (1.0 - smooth(0.0, 0.6, l)) * l * if k > 0.0 { 1.0 - l } else { 0.8 };
            lifted(c, to.max(0.0))
        }
        "fade" => c.map(|v| 0.16 * k + v * (1.0 - 0.22 * k)),
        "split-tone" => {
            let l = light(c);
            let (a, b) = (flat(e.inks[0]), flat(e.inks[1]));
            let (la, lb) = (light(a), light(b));
            let (dark, high) = (1.0 - smooth(0.0, 0.6, l), smooth(0.4, 1.0, l));
            std::array::from_fn(|i| c[i] + k * ((a[i] - la) * dark * l.sqrt().max(0.12) + (b[i] - lb) * high * 0.6))
        }
        "cube" => e.cube.as_ref().map_or(c, |x| mixed(c, x.at(c), k)),
        "duotone" => {
            let l = smooth(0.02, 0.98, light(c)) * 0.5 + light(c) * 0.5;
            mixed(c, mixed(flat(e.inks[0]), flat(e.inks[1]), l), k)
        }
        _ => c,
    };
    mixed(c, out, e.mix as f32).map(|v| v.clamp(0.0, 1.0))
}

pub fn roughly(c: [f64; 3], list: &[Effect]) -> [f64; 3] {
    list.iter().filter(|e| !e.idle()).fold(c.map(|v| v as f32), |c, e| {
        let k = e.n.first().map_or(0.0, |v| *v as f32);
        match e.spec().name {
            "threshold" => flat(e.inks[(light(c) as f64 > e.n[0]) as usize]),
            "glow" | "film-burn" | "light-leak" => mixed(c, [1.0; 3], (k * 0.6).clamp(0.0, 1.0)),
            "vignette" => c.map(|v| v * (1.0 - 0.4 * k)),
            "lightning" => mixed(c, [1.0; 3], (k * 0.45).clamp(0.0, 1.0)),
            _ => tone(e, c),
        }
    }).map(f64::from)
}

const SIDE: usize = 33;

pub struct Table(Vec<[f32; 4]>);

impl Table {
    fn made(f: impl Fn(Rgb) -> Rgb) -> Table {
        let n = SIDE - 1;
        Table((0..SIDE * SIDE * SIDE).map(|i| {
            let c = f([i % SIDE, i / SIDE % SIDE, i / SIDE / SIDE].map(|v| v as f32 / n as f32));
            [c[0] * 255.0, c[1] * 255.0, c[2] * 255.0, 0.0]
        }).collect())
    }

    #[inline]
    fn at(&self, c: [f32; 3]) -> [f32; 4] {
        let k = (SIDE - 1) as f32 / 255.0;
        let p = c.map(|v| v * k);
        let i = p.map(|v| (v as usize).min(SIDE - 2));
        let [r, g, b] = [p[0] - i[0] as f32, p[1] - i[1] as f32, p[2] - i[2] as f32];
        let base = i[0] + SIDE * (i[1] + SIDE * i[2]);
        let (x, y, z) = (1, SIDE, SIDE * SIDE);
        let (one, two, a, b2, c2) = if r > g {
            if g > b { (x, x + y, r, g, b) } else if r > b { (x, x + z, r, b, g) } else { (z, x + z, b, r, g) }
        } else if b > g {
            (z, y + z, b, g, r)
        } else if b > r {
            (y, y + z, g, b, r)
        } else {
            (y, x + y, g, r, b)
        };
        let t = &self.0;
        let (p0, p1, p2, p3) = (t[base], t[base + one], t[base + two], t[base + x + y + z]);
        std::array::from_fn(|n| p0[n] * (1.0 - a) + p1[n] * (a - b2) + p2[n] * (b2 - c2) + p3[n] * c2)
    }
}

static TABLES: Mutex<Option<HashMap<u64, Arc<Table>>>> = Mutex::new(None);

fn key(list: &[Effect]) -> u64 {
    crate::film::hash(format!("{list:?}").as_bytes())
}

fn table(list: &[Effect]) -> Arc<Table> {
    let k = key(list);
    if let Some(t) = TABLES.lock().ok().and_then(|t| t.as_ref()?.get(&k).cloned()) {
        return t;
    }
    let made = Arc::new(Table::made(|c| list.iter().fold(c, |c, e| tone(e, c))));
    if let Ok(mut all) = TABLES.lock() {
        let all = all.get_or_insert_default();
        if all.len() > 64 {
            all.clear();
        }
        all.insert(k, made.clone());
    }
    made
}

fn reach(e: &Effect) -> f64 {
    match e.spec().name {
        "glow" => e.n[1] * 4.5,
        "halation" => e.n[1] * 2.0,
        "split" | "streak" => e.n[0],
        "lens-blur" | "tilt-shift" | "outline" => e.n[0] + 2.0,
        "contour" => (e.n[0] + e.n[1]) * 1.1 + 2.0,
        _ => 0.0,
    }
}

pub fn spread(list: &[Effect]) -> f64 {
    list.iter().map(reach).sum()
}

pub struct Place {
    pub own: Rect,
    pub at: Affine,
    pub t: f64,
}

type Px = [u8; 4];
type Four = [f32; 4];

struct Shape {
    w: usize,
    h: usize,
    x: std::ops::Range<usize>,
    y: std::ops::Range<usize>,
    back: Affine,
    scale: f64,
    own: Rect,
    t: f64,
    edge: [f32; 4],
    full: bool,
}

impl Shape {
    fn of(map: &Pixmap, p: &Place, more: f64, beyond: bool) -> Option<Shape> {
        let (w, h) = (map.width() as usize, map.height() as usize);
        let rows = map.data_as_u8_slice().as_chunks::<4>().0.chunks_exact(w);
        let lit = |r: &[Px]| r.iter().any(|p| p[3] > 0);
        let y0 = rows.clone().position(lit)?;
        let y1 = h - rows.clone().rev().position(lit)?;
        let (mut x0, mut x1) = (w, 0);
        for r in rows.skip(y0).take(y1 - y0) {
            x0 = r[..x0].iter().position(|p| p[3] > 0).unwrap_or(x0);
            x1 = x1.max(r[x1..].iter().rposition(|p| p[3] > 0).map_or(0, |i| x1 + i + 1));
        }
        let det = p.at.determinant();
        if det.abs() < 1e-9 {
            return None;
        }
        let scale = det.abs().sqrt();
        let px = map.data_as_u8_slice().as_chunks::<4>().0;
        let (wide, high) = (x1 - x0, y1 - y0);
        let most = (y0..y1).flat_map(|y| px[y * w + x0..y * w + x1].iter()).map(|p| p[3]).max().unwrap_or(255) as u32;
        let hard = |i: usize| (px[i][3] as u32 * 255 > most * 250) as usize;
        let rim = (x0..x1).map(|x| hard(y0 * w + x) + hard((y1 - 1) * w + x)).sum::<usize>() + (y0..y1).map(|y| hard(y * w + x0) + hard(y * w + x1 - 1)).sum::<usize>();
        let full = !beyond && rim * 10 > (wide + high) * 2 * 7;
        let more = if full { 0.0 } else { more };
        let more = (more * scale).ceil().max(0.0) as usize;
        Some(Shape { w, h, x: x0.saturating_sub(more)..(x1 + more).min(w), y: y0.saturating_sub(more)..(y1 + more).min(h), back: p.at.inverse(), scale, own: p.own, t: p.t, edge: [x0 as f32 + 0.5, x1 as f32 - 0.5, y0 as f32 + 0.5, y1 as f32 - 0.5], full })
    }

    fn inner(&self, x: usize, y: usize) -> (f32, f32) {
        let c = self.back.as_coeffs();
        let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
        ((c[0] * x + c[2] * y + c[4] - self.own.x0) as f32, (c[1] * x + c[3] * y + c[5] - self.own.y0) as f32)
    }

    fn tap(&self, src: &[Px], x: f32, y: f32) -> Four {
        if self.full { tap(src, (self.w, self.h), x.clamp(self.edge[0], self.edge[1]), y.clamp(self.edge[2], self.edge[3])) } else { tap(src, (self.w, self.h), x, y) }
    }

    fn held(&self, c: Four, a: f32) -> Four {
        if self.full && c[3] > 1e-4 { c.map(|v| v * a / c[3]) } else { c }
    }
}

fn rough(x: u32, y: u32, z: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77) ^ z.wrapping_mul(0xc2b2_ae3d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn cloud(x: f32, y: f32, z: u32) -> f32 {
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (x - a, y - b);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let at = |i: i32, j: i32| rough((a as i32 + i) as u32, (b as i32 + j) as u32, z);
    (at(0, 0) * (1.0 - u) + at(1, 0) * u) * (1.0 - v) + (at(0, 1) * (1.0 - u) + at(1, 1) * u) * v
}

const FIELD: usize = 256;

fn field() -> &'static [f32] {
    static MADE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| (0..FIELD * FIELD).map(|i| rough((i % FIELD) as u32, (i / FIELD) as u32, 11)).collect())
}

fn quick(f: &[f32], x: f32, y: f32) -> f32 {
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (x - a, y - b);
    let (i, j) = (a as i32 as usize & (FIELD - 1), b as i32 as usize & (FIELD - 1));
    let (k, l) = ((i + 1) & (FIELD - 1), (j + 1) & (FIELD - 1));
    (f[j * FIELD + i] * (1.0 - u) + f[j * FIELD + k] * u) * (1.0 - v) + (f[l * FIELD + i] * (1.0 - u) + f[l * FIELD + k] * u) * v
}

fn wavy(f: &[f32], x: f32, y: f32) -> f32 {
    let bent = |v: f32| {
        let (a, u) = (v.floor(), v - v.floor());
        a + u * u * (3.0 - 2.0 * u)
    };
    quick(f, bent(x), bent(y))
}

const FINE: usize = 512;

fn grains() -> &'static [i8] {
    static MADE: std::sync::OnceLock<Vec<i8>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| (0..FINE * FINE).map(|i| {
        let (x, y) = ((i % FINE) as f32 / 2.0, (i / FINE) as f32 / 2.0);
        let f = field();
        ((quick(f, x, y) + quick(f, x * 2.0 + 31.0, y * 2.0 + 7.0) - 1.0) * 127.0) as i8
    }).collect())
}

fn heap(x: f32, y: f32, z: u32) -> f32 {
    0.5 * cloud(x, y, z) + 0.3 * cloud(x * 2.1 + 7.0, y * 2.1, z + 1) + 0.2 * cloud(x * 4.3, y * 4.3 + 3.0, z + 2)
}

fn even(x: usize, y: usize) -> f32 {
    (52.982_918 * (0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract()).fract()
}

fn put(v: Rgb, a: u8, x: usize, y: usize) -> Px {
    let d = even(x, y);
    let c = v.map(|v| ((v + d) as i32).clamp(0, a as i32) as u8);
    [c[0], c[1], c[2], a]
}

fn whole(v: Rgb, a: u8) -> Px {
    let c = v.map(|v| ((v + 0.5) as i32).clamp(0, a as i32) as u8);
    [c[0], c[1], c[2], a]
}

fn rows(map: &mut Pixmap, s: &Shape, f: impl Fn(usize, usize, &mut [Px])) {
    let (w, x) = (s.w, s.x.clone());
    for (i, row) in map.data_as_u8_slice_mut().as_chunks_mut::<4>().0[s.y.start * w..s.y.end * w].chunks_exact_mut(w).enumerate() {
        f(x.start, s.y.start + i, &mut row[x.clone()]);
    }
}

fn over(map: &mut Pixmap, s: &Shape, f: impl Fn(usize, usize, Px) -> Px) {
    rows(map, s, |x0, y, row| row.iter_mut().enumerate().filter(|(_, p)| p[3] > 0).for_each(|(i, p)| *p = f(x0 + i, y, *p)));
}

struct Small {
    w: usize,
    h: usize,
    k: usize,
    px: Vec<Four>,
}

impl Small {
    fn mean(map: &Pixmap, k: usize, f: impl Fn(Four) -> Four) -> Small {
        let (w, h) = (map.width() as usize, map.height() as usize);
        let (sw, sh) = (w.div_ceil(k), h.div_ceil(k));
        let src = map.data_as_u8_slice().as_chunks::<4>().0;
        let mut sums = vec![[0u32; 4]; sw];
        let mut px = Vec::with_capacity(sw * sh);
        for y in 0..sh {
            sums.fill([0; 4]);
            let (y0, y1) = (y * k, (y * k + k).min(h));
            for row in src[y0 * w..y1 * w].chunks_exact(w) {
                for (o, part) in sums.iter_mut().zip(row.chunks(k)) {
                    part.iter().for_each(|p| (0..4).for_each(|n| o[n] += p[n] as u32));
                }
            }
            px.extend(sums.iter().enumerate().map(|(x, v)| {
                let n = 1.0 / ((y1 - y0) * ((x * k + k).min(w) - x * k)) as f32;
                f(v.map(|v| v as f32 * n))
            }));
        }
        Small { w: sw, h: sh, k, px }
    }

    fn across(&mut self, r: usize) {
            let w = self.w;
        let n = 1.0 / (2 * r + 1) as f32;
        {
            let mut line = vec![[0.0f32; 4]; w];
            for row in self.px.chunks_exact_mut(w) {
                line.copy_from_slice(row);
                let at = |i: isize| line[i.clamp(0, w as isize - 1) as usize];
                let mut sum = [0.0; 4];
                (-(r as isize)..=r as isize).for_each(|i| (0..4).for_each(|c| sum[c] += at(i)[c]));
                for (x, o) in row.iter_mut().enumerate() {
                    *o = sum.map(|v| v * n);
                    let (a, b) = (at(x as isize + r as isize + 1), at(x as isize - r as isize));
                    (0..4).for_each(|c| sum[c] += a[c] - b[c]);
                }
            }
        }
    }

    fn swapped(&self) -> Small {
            let mut px = vec![[0.0; 4]; self.px.len()];
        px.chunks_exact_mut(self.h).enumerate().for_each(|(x, col)| col.iter_mut().enumerate().for_each(|(y, o)| *o = self.px[y * self.w + x]));
        Small { w: self.h, h: self.w, k: self.k, px }
    }

    fn soft(mut self, sigma: f32) -> Small {
        let s = sigma / self.k as f32;
        let r = (((4.0 * s * s + 1.0).sqrt() - 1.0) / 2.0).round() as usize;
        if r == 0 {
            return self;
        }
        (0..3).for_each(|_| self.across(r));
        let mut t = self.swapped();
        (0..3).for_each(|_| t.across(r));
        t.swapped()
    }

    fn disc(&self, r: f32) -> Small {
            let r = r / self.k as f32;
        let n = r.ceil() as isize;
        let spans: Vec<(isize, f32)> = (-n..=n).map(|y| (y, ((r + 0.25).powi(2) - (y * y) as f32).max(0.0).sqrt())).filter(|s| s.1 > 0.0).collect();
        let wide = self.w + 1;
        let mut sums = vec![[0.0f32; 4]; wide * self.h];
        sums.chunks_exact_mut(wide).zip(self.px.chunks_exact(self.w)).for_each(|(o, row)| {
            let mut sum = [0.0; 4];
            for (o, p) in o[1..].iter_mut().zip(row) {
                (0..4).for_each(|c| sum[c] += p[c]);
                *o = sum;
            }
        });
        let get = |row: &[Four], x: f32| -> Four {
            let x = x.clamp(0.0, self.w as f32 - 0.001);
            let i = x as usize;
            let u = x - i as f32;
            std::array::from_fn(|c| row[i][c] + (row[i + 1][c] - row[i][c]) * u)
        };
        let mut px = vec![[0.0; 4]; self.px.len()];
        px.chunks_exact_mut(self.w).enumerate().for_each(|(y, line)| {
            let near: Vec<(&[Four], f32)> = spans.iter().filter_map(|(dy, half)| {
                let v = y as isize + dy;
                (v >= 0 && v < self.h as isize).then(|| (&sums[v as usize * wide..(v as usize + 1) * wide], *half))
            }).collect();
            for (x, o) in line.iter_mut().enumerate() {
                let mid = x as f32 + 0.5;
                let (mut sum, mut all) = ([0.0; 4], 0.0);
                for (row, half) in &near {
                    let (a, b) = ((mid - half - 0.25).max(0.0), (mid + half + 0.25).min(self.w as f32));
                    let (p, q) = (get(row, a), get(row, b));
                    (0..4).for_each(|c| sum[c] += q[c] - p[c]);
                    all += b - a;
                }
                *o = sum.map(|v| v / all.max(1e-6));
            }
        });
        Small { w: self.w, h: self.h, k: self.k, px }
    }

    #[inline]
    fn at(&self, x: f32, y: f32) -> Four {
        let k = 1.0 / self.k as f32;
        let (x, y) = ((x * k - 0.5).clamp(0.0, self.w as f32 - 1.001), (y * k - 0.5).clamp(0.0, self.h as f32 - 1.001));
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f32, y - j as f32);
        let (right, down) = ((i + 1).min(self.w - 1), (j + 1).min(self.h - 1));
        let (a, b, c, d) = (self.px[j * self.w + i], self.px[j * self.w + right], self.px[down * self.w + i], self.px[down * self.w + right]);
        std::array::from_fn(|n| (a[n] * (1.0 - u) + b[n] * u) * (1.0 - v) + (c[n] * (1.0 - u) + d[n] * u) * v)
    }
}

fn same(c: Four) -> Four {
    c
}

fn opening(c: Four) -> Four {
    let t = opened();
    if c[3] < 0.5 {
        return [0.0; 4];
    }
    let k = 255.0 / c[3];
    std::array::from_fn(|i| if i == 3 { c[3] / 255.0 } else {
        let v = (c[i] * k).min(254.99);
        let j = v as usize;
        (t[j] + (t[j + 1] - t[j]) * (v - j as f32)) / k
    })
}

fn plain(p: Px) -> Four {
    p.map(|v| v as f32)
}

fn tap(src: &[Px], (w, h): (usize, usize), x: f32, y: f32) -> Four {
    let (x, y) = (x - 0.5, y - 0.5);
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (x - a, y - b);
    let at = |i: i32, j: i32| {
        let (c, d) = ((a as i32 + i).clamp(0, w as i32 - 1), (b as i32 + j).clamp(0, h as i32 - 1));
        plain(src[d as usize * w + c as usize])
    };
    let (p, q, r, s) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
    std::array::from_fn(|n| (p[n] * (1.0 - u) + q[n] * u) * (1.0 - v) + (r[n] * (1.0 - u) + s[n] * u) * v)
}

fn luma(p: Px) -> f32 {
    if p[3] == 0 { 1.0 } else { (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / p[3] as f32 }
}

fn blended(p: Px, to: Rgb, k: f32) -> Px {
    let a = p[3] as f32;
    whole(std::array::from_fn(|i| p[i] as f32 + (to[i] * a - p[i] as f32) * k), p[3])
}

const TILE: usize = 128;

fn spots() -> &'static [f32] {
    static MADE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let raw = |i: usize| {
            let (x, y) = ((i % TILE) as f32 + 0.5, (i / TILE) as f32 + 0.5);
            let turn = |v: f32| (v / TILE as f32 * std::f32::consts::TAU).cos();
            turn(x) + turn(y)
        };
        let mut order: Vec<usize> = (0..TILE * TILE).collect();
        order.sort_by(|a, b| raw(*a).total_cmp(&raw(*b)));
        let mut out = vec![0.0; TILE * TILE];
        order.iter().enumerate().for_each(|(k, i)| out[*i] = (k as f32 + 0.5) / (TILE * TILE) as f32);
        out
    })
}

fn spot(tile: &[f32], u: f32, v: f32) -> f32 {
    let at = |v: f32| (v * TILE as f32 + 65536.0 * TILE as f32) as u32 as usize & (TILE - 1);
    tile[at(v) * TILE + at(u)]
}

struct Screen {
    turn: (f32, f32),
    size: f32,
    sharp: f32,
}

impl Screen {
    fn new(deg: f64, size: f64, scale: f64) -> Screen {
        let (s, c) = deg.to_radians().sin_cos();
        Screen { turn: (s as f32, c as f32), size: size as f32, sharp: (size * scale) as f32 * 0.42 }
    }

    #[inline]
    fn ink(&self, tile: &[f32], (x, y): (f32, f32), dark: f32) -> f32 {
        let (s, c) = self.turn;
        let v = spot(tile, (x * c + y * s) / self.size, (y * c - x * s) / self.size);
        ((v - (1.0 - dark)) * self.sharp + dark).clamp(0.0, 1.0)
    }
}

fn step_of(size: f32) -> usize {
    ((size / 3.0) as usize).clamp(1, 16)
}

fn far(alpha: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let far = (r + 2) as f32;
    let mut side = vec![0.0f32; w * h];
    side.chunks_exact_mut(w).zip(alpha.chunks_exact(w)).for_each(|(o, a)| {
        let mut d = far;
        for x in 0..w {
            d = if a[x] > 0.0 { 1.0 - a[x] } else { (d + 1.0).min(far) };
            o[x] = d;
        }
        d = far;
        for x in (0..w).rev() {
            d = if a[x] > 0.0 { 1.0 - a[x] } else { (d + 1.0).min(far) };
            o[x] = o[x].min(d);
        }
    });
    let mut out = vec![0.0f32; w * h];
    out.chunks_exact_mut(w).enumerate().for_each(|(y, o)| {
        let mut best = vec![f32::MAX; w];
        for v in y.saturating_sub(r + 1)..(y + r + 2).min(h) {
            let dy = (v as f32 - y as f32).powi(2);
            best.iter_mut().zip(&side[v * w..]).for_each(|(b, s)| *b = b.min(s * s + dy));
        }
        o.iter_mut().zip(best).for_each(|(o, b)| *o = b.sqrt());
    });
    out
}

struct Contour {
    w: usize,
    h: usize,
    step: f32,
    far: Vec<f32>,
}

impl Contour {
    fn of(map: &Pixmap, short: f32, reach: f32) -> Contour {
        let step = ((short / 360.0).round() as usize).clamp(1, 8);
        let (fw, fh) = (map.width() as usize, map.height() as usize);
        let (w, h) = (fw.div_ceil(step), fh.div_ceil(step));
        let px = map.data();
        let mut near: Vec<f32> = (0..w * h).map(|i| {
            let (x, y) = (i % w * step, i / w * step);
            let (x1, y1) = ((x + step).min(fw), (y + step).min(fh));
            let sum: f32 = (y..y1).flat_map(|v| px[v * fw + x..v * fw + x1].iter()).map(|p| p.a as f32).sum();
            smooth(0.3, 0.6, sum / ((x1 - x) * (y1 - y)) as f32 / 255.0)
        }).collect();
        near = islands(near, w, h);
        let r = (short / step as f32 * 0.009).round().max(1.0) as usize;
        for _ in 0..2 {
            near = across(&near, w, h, r);
            near = across(&near, h, w, r);
        }
        near.iter_mut().for_each(|v| *v = ((*v - 0.5) * r as f32 * 1.6 + 0.5).clamp(0.0, 1.0));
        let most = (reach * 1.3 / step as f32).ceil() as usize + 2;
        Contour { w, h, step: step as f32, far: far(&near, w, h, most) }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = ((x / self.step - 0.5).clamp(0.0, (self.w - 1) as f32), (y / self.step - 0.5).clamp(0.0, (self.h - 1) as f32));
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f32, y - j as f32);
        let (k, l) = ((i + 1).min(self.w - 1), (j + 1).min(self.h - 1));
        let f = |x: usize, y: usize| self.far[y * self.w + x];
        ((f(i, j) * (1.0 - u) + f(k, j) * u) * (1.0 - v) + (f(i, l) * (1.0 - u) + f(k, l) * u) * v) * self.step
    }
}

fn across(from: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h];
    let n = (2 * r + 1) as f32;
    for y in 0..h {
        let row = &from[y * w..(y + 1) * w];
        let at = |i: isize| row[i.clamp(0, w as isize - 1) as usize];
        let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for x in 0..w {
            out[x * h + y] = sum / n;
            sum += at(x as isize + r as isize + 1) - at(x as isize - r as isize);
        }
    }
    out
}

fn islands(mut near: Vec<f32>, w: usize, h: usize) -> Vec<f32> {
    let mut seen = vec![0u32; w * h];
    let mut sizes = vec![0usize];
    for i in 0..w * h {
        if near[i] < 0.5 || seen[i] > 0 {
            continue;
        }
        let id = sizes.len() as u32;
        let (mut open, mut n) = (vec![i], 0);
        seen[i] = id;
        while let Some(k) = open.pop() {
            n += 1;
            let (x, y) = (k % w, k / w);
            for (x, y) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if x < w && y < h && near[y * w + x] >= 0.5 && seen[y * w + x] == 0 {
                    seen[y * w + x] = id;
                    open.push(y * w + x);
                }
            }
        }
        sizes.push(n);
    }
    let most = sizes.iter().copied().max().unwrap_or(0);
    near.iter_mut().zip(&seen).for_each(|(v, s)| if *s > 0 && sizes[*s as usize] * 50 < most { *v = 0.0 });
    near
}

pub const SOURCES: [&str; 6] = ["glow", "halation", "shine", "lights", "light-leak", "lightning"];

pub fn emit(lit: &mut Pixmap, seen: &mut Pixmap, list: &[Effect], p: &Place) {
    for e in list.iter().filter(|e| !e.idle()) {
        let name = e.spec().name;
        if SOURCES.contains(&name) {
            let mut own = seen.clone();
            if !["glow", "halation"].contains(&name) {
                own.data_as_u8_slice_mut().as_chunks_mut::<4>().0.iter_mut().for_each(|c| c[..3].fill(0));
            }
            one(&mut own, e, p, true);
            for (o, v) in lit.data_as_u8_slice_mut().as_chunks_mut::<4>().0.iter_mut().zip(own.data_as_u8_slice().as_chunks::<4>().0) {
                let add = [0, 1, 2].map(|c| (v[c] as f32 * e.mix.min(1.0) as f32 + 0.5) as u8);
                (0..3).for_each(|c| o[c] = o[c].saturating_add(add[c]));
                o[3] = o[3].max(o[0]).max(o[1]).max(o[2]);
            }
        }
        run(seen, std::slice::from_ref(e), p);
    }
    lit.recompute_may_have_transparency();
}

pub fn run(map: &mut Pixmap, list: &[Effect], p: &Place) {
    let mut i = 0;
    while i < list.len() {
        let n = list[i..].iter().take_while(|e| e.spec().sort == Sort::Tone).count();
        if n > 0 {
            toned(map, &list[i..i + n], p);
            i += n;
            continue;
        }
        let e = &list[i];
        if !e.idle() {
            let before = (e.mix < 0.998).then(|| map.clone());
            one(map, e, p, false);
            if let Some(b) = before {
                let k = (e.mix * 256.0) as u32;
                map.data_as_u8_slice_mut().iter_mut().zip(b.data_as_u8_slice()).for_each(|(o, b)| *o = ((*o as u32 * k + *b as u32 * (256 - k)) >> 8) as u8);
            }
        }
        i += 1;
    }
    map.recompute_may_have_transparency();
}

const PATCH: u16 = 48;
const APART: [&str; 10] = ["split", "sharpen", "lens-blur", "tilt-shift", "streak", "glow", "halation", "outline", "contour", "firm"];

pub fn worn(c: Color, list: &[Effect], p: &Place, spot: vello_cpu::kurbo::Point) -> Color {
    let list: Vec<Effect> = list.iter().filter(|e| !e.idle() && !APART.contains(&e.spec().name)).cloned().collect();
    if list.is_empty() {
        return c;
    }
    let mut map = Pixmap::new(PATCH, PATCH);
    let [r, g, b, _] = c.components.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    map.data_as_u8_slice_mut().as_chunks_mut::<4>().0.fill([r, g, b, 255]);
    let mid = PATCH as f64 / 2.0;
    run(&mut map, &list, &Place { own: p.own, at: Affine::translate((mid - spot.x, mid - spot.y)) * p.at, t: p.t });
    let px = map.data_as_u8_slice().as_chunks::<4>().0;
    let n = px.len() as f32 * 255.0;
    let mean = |i: usize| px.iter().map(|p| p[i] as f32).sum::<f32>() / n;
    Color::new([mean(0), mean(1), mean(2), c.components[3]])
}

fn toned(map: &mut Pixmap, list: &[Effect], p: &Place) {
    let list: Vec<Effect> = list.iter().filter(|e| !e.idle()).cloned().collect();
    let Some(s) = Shape::of(map, p, 0.0, false).filter(|_| !list.is_empty()) else { return };
    let hard = |e: &Effect| ["posterize", "threshold"].contains(&e.spec().name);
    if let Some(k) = list.iter().position(hard) {
        toned(map, &list[..k], p);
        let e = &list[k];
        over(map, &s, |_, _, px| {
            let a = px[3] as f32;
            let c = [0, 1, 2].map(|i| px[i] as f32 / a);
            let c = if e.spec().name == "posterize" {
                let n = e.n[0].round().max(2.0) as f32;
                c.map(|v| (v * (n - 1.0)).round() / (n - 1.0))
            } else {
                let k = ((light(c) - e.n[0] as f32) * 14.0 + 0.5).clamp(0.0, 1.0);
                mixed(flat(e.inks[0]), flat(e.inks[1]), k)
            };
            whole(c.map(|v| v * a), px[3])
        });
        return toned(map, &list[k + 1..], p);
    }
    if list.iter().all(|e| ["brightness", "contrast", "invert"].contains(&e.spec().name)) {
        let line: Vec<f32> = (0..=255).map(|v| list.iter().fold([v as f32 / 255.0; 3], |c, e| tone(e, c))[0] * 255.0).collect();
        return over(map, &s, |x, y, px| {
            if px[3] == 255 {
                return put([line[px[0] as usize], line[px[1] as usize], line[px[2] as usize]], 255, x, y);
            }
            let k = 255.0 / px[3] as f32;
            whole([0, 1, 2].map(|i| line[(px[i] as f32 * k).round().min(255.0) as usize] / k), px[3])
        });
    }
    let t = table(&list);
    over(map, &s, |x, y, px| {
        if px[3] == 255 {
            let c = t.at([px[0] as f32, px[1] as f32, px[2] as f32]);
            return put([c[0], c[1], c[2]], 255, x, y);
        }
        let k = 255.0 / px[3] as f32;
        let c = t.at([0, 1, 2].map(|i| (px[i] as f32 * k).min(255.0)));
        whole([c[0] / k, c[1] / k, c[2] / k], px[3])
    });
}

fn corner(s: &Shape, x: usize, y: usize) -> f32 {
    let (u, v) = s.inner(x, y);
    let (a, b) = (u / s.own.width() as f32 * 2.0 - 1.0, v / s.own.height() as f32 * 2.0 - 1.0);
    ((a * a + b * b) / 2.0).sqrt()
}

fn one(map: &mut Pixmap, e: &Effect, p: &Place, bare: bool) {
    let name = e.spec().name;
    let farthest = || (e.n[1].max(1.0 - e.n[1]) * p.own.width()).hypot(e.n[2].max(1.0 - e.n[2]) * p.own.height());
    let more = match name {
        "zoom-blur" => farthest() * e.n[0].abs() * 0.25 + 2.0,
        "spin-blur" => farthest() * e.n[0].to_radians().abs() * 0.5 + 2.0,
        _ => reach(e),
    };
    let Some(s) = Shape::of(map, p, more, ["outline", "contour"].contains(&name)) else { return };
    let k = e.n[0] as f32;
    let scale = s.scale as f32;
    let (w, h) = (s.w, s.h);
    let short = s.own.width().min(s.own.height()) as f32;
    let (dark, pale) = (flat(e.inks[0]), flat(e.inks[1]));
    let grid = |size: f64| (size * s.scale) as f32;
    let way = |deg: f64| {
        let (v, u) = deg.to_radians().sin_cos();
        let c = p.at.as_coeffs();
        let (x, y) = (c[0] * u + c[2] * v, c[1] * u + c[3] * v);
        (x as f32, y as f32)
    };
    match name {
        "vignette" => {
            let from = 0.25 + 0.6 * e.n[1] as f32;
            over(map, &s, |x, y, px| {
                let d = corner(&s, x, y);
                if d <= from {
                    return px;
                }
                let g = 1.0 - k * smooth(from, 1.08, d);
                put([0, 1, 2].map(|i| px[i] as f32 * g), px[3], x, y)
            });
        }
        "split" => {
            let (dx, dy) = way(e.n[1]);
            let (dx, dy) = (dx * k, dy * k);
            let src = map.data_as_u8_slice().as_chunks::<4>().0.to_vec();
            rows(map, &s, |x0, y, row| for (i, o) in row.iter_mut().enumerate() {
                let (x, y) = ((x0 + i) as f32 + 0.5, y as f32 + 0.5);
                let (a, c) = (s.tap(&src, x + dx, y + dy), s.tap(&src, x - dx, y - dy));
                let b = src[y as usize * w + x0 + i];
                let full = if s.full { b[3] } else { a[3].max(c[3]).max(b[3] as f32).round() as u8 };
                *o = whole([a[0], b[1] as f32, c[2]], full);
            });
        }
        "pixelate" | "dots" => {
            let size = k.max(1.0);
            if grid(size as f64) < 1.5 {
                return;
            }
            let c = p.at.as_coeffs();
            let level = c[1].abs() < 1e-6 && c[2].abs() < 1e-6;
            let step = step_of(grid(size as f64));
            let soft = Small::mean(map, step, same);
            let src = level.then(|| map.data_as_u8_slice().as_chunks::<4>().0.to_vec());
            let mean = |u: f32, v: f32| -> Four {
                let (cu, cv) = ((u / size).floor(), (v / size).floor());
                let to = |u: f32, v: f32| {
                    let q = p.at * vello_cpu::kurbo::Point::new(u as f64 + s.own.x0, v as f64 + s.own.y0);
                    (q.x as f32, q.y as f32)
                };
                let Some(src) = &src else {
                    let mut sum = [0.0; 4];
                    for (i, j) in [(0.3, 0.3), (0.7, 0.3), (0.3, 0.7), (0.7, 0.7)] {
                        let (x, y) = to((cu + i) * size, (cv + j) * size);
                        let v = soft.at(x, y);
                        (0..4).for_each(|n| sum[n] += v[n] / 4.0);
                    }
                    return sum;
                };
                let ((x0, y0), (x1, y1)) = (to(cu * size, cv * size), to((cu + 1.0) * size, (cv + 1.0) * size));
                let side = |a: f32, b: f32, n: usize| (a.min(b).round().max(0.0) as usize, (a.max(b).round().max(0.0) as usize).min(n));
                let ((x0, x1), (y0, y1)) = (side(x0, x1, w), side(y0, y1, h));
                let mut sum = [0.0; 4];
                for y in y0..y1 {
                    src[y * w + x0..(y * w + x1).max(y * w + x0)].iter().for_each(|p| (0..4).for_each(|n| sum[n] += p[n] as f32));
                }
                sum.map(|v| v / ((x1.saturating_sub(x0)) * (y1.saturating_sub(y0))).max(1) as f32)
            };
            let kept = std::cell::RefCell::new(HashMap::<(i32, i32), Four>::new());
            let sharp = scale * size;
            rows(map, &s, |x0, y, row| {
                let mut last: Option<((i32, i32), Four)> = None;
                for (i, o) in row.iter_mut().enumerate() {
                    let (u, v) = s.inner(x0 + i, y);
                    let cell = ((u / size).floor() as i32, (v / size).floor() as i32);
                    let c = match last {
                        Some((k, c)) if k == cell => c,
                        _ => {
                            let c = *kept.borrow_mut().entry(cell).or_insert_with(|| mean(u, v));
                            last = Some((cell, c));
                            c
                        }
                    };
                    let c = s.held(c, if s.full { o[3] as f32 } else { c[3] });
                    let a = c[3].round() as u8;
                    if name == "pixelate" {
                        *o = whole([c[0], c[1], c[2]], a);
                        continue;
                    }
                    let (fx, fy) = (u / size - cell.0 as f32 - 0.5, v / size - cell.1 as f32 - 0.5);
                    let m = ((0.42 - (fx * fx + fy * fy).sqrt()) * sharp + 0.5).clamp(0.0, 1.0);
                    *o = whole(std::array::from_fn(|n| dark[n] * c[3] + ((c[n] * 1.18).min(c[3]) - dark[n] * c[3]) * m), a);
                }
            });
        }
        "halftone" => {
            let screen = Screen::new(e.n[1], e.n[0], s.scale);
            let soft = Small::mean(map, step_of(grid(e.n[0])), same);
            let tile = spots();
            over(map, &s, |x, y, px| {
                let c = soft.at(x as f32 + 0.5, y as f32 + 0.5);
                let l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / c[3].max(1.0);
                let l = l * 0.75 + luma(px) * 0.25;
                let ink = screen.ink(tile, s.inner(x, y), 1.0 - smooth(0.02, 0.98, l.max(0.0).powf(0.8)));
                let a = px[3] as f32;
                whole(mixed(pale, dark, ink).map(|v| v * a), px[3])
            });
        }
        "print" => {
            let set = [(15.0, [0.0, 0.62, 0.89]), (75.0, [0.9, 0.0, 0.48]), (0.0, [1.0, 0.9, 0.0]), (45.0, [0.1, 0.1, 0.12])].map(|(d, c): (f64, Rgb)| (Screen::new(d, e.n[0], s.scale), c));
            let soft = Small::mean(map, step_of(grid(e.n[0])), same);
            let tile = spots();
            over(map, &s, |x, y, px| {
                let c = soft.at(x as f32 + 0.5, y as f32 + 0.5);
                let a = px[3] as f32;
                let v: Rgb = std::array::from_fn(|i| 1.0 - (c[i] / c[3].max(1.0) * 0.75 + px[i] as f32 / a * 0.25).max(0.0).powf(0.8));
                let black = v[0].min(v[1]).min(v[2]);
                let key = (black * black * 0.9).min(1.0);
                let place = s.inner(x, y);
                let mut out = [0.985, 0.975, 0.95f32];
                for (i, (screen, ink)) in set.iter().enumerate() {
                    let much = if i == 3 { key } else { ((v[i] - key) / (1.0 - key).max(0.05)).clamp(0.0, 1.0) };
                    let m = screen.ink(tile, place, much);
                    out = std::array::from_fn(|n| out[n] * (1.0 - m * (1.0 - ink[n])));
                }
                whole(out.map(|v| v * a), px[3])
            });
        }
        "dither" => {
            const GRID: [u8; 64] = [0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60, 28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15, 47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21];
            let soft = Small::mean(map, step_of(grid(e.n[0]) * 2.0), same);
            over(map, &s, |x, y, px| {
                let (u, v) = s.inner(x, y);
                let (i, j) = ((u / k).floor(), (v / k).floor());
                let q = p.at * vello_cpu::kurbo::Point::new((i as f64 + 0.5) * k as f64 + s.own.x0, (j as f64 + 0.5) * k as f64 + s.own.y0);
                let c = soft.at(q.x as f32, q.y as f32);
                let l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / c[3].max(1.0);
                let m = GRID[(j as i32).rem_euclid(8) as usize * 8 + (i as i32).rem_euclid(8) as usize] as f32 / 64.0 + 0.008;
                let a = px[3] as f32;
                whole(if l.max(0.0).powf(0.85) > m { pale } else { dark }.map(|v| v * a), px[3])
            });
        }
        "hatch" => {
            let soft = Small::mean(map, step_of(grid(e.n[0])), same);
            let sharp = grid(e.n[0]);
            let sets = [(45.0f32, 0.78, 0.0), (-45.0, 0.56, 0.0), (45.0, 0.36, 0.5), (-45.0, 0.18, 0.5)].map(|(d, l, o)| (d.to_radians().sin_cos(), l, o));
            over(map, &s, |x, y, px| {
                let c = soft.at(x as f32 + 0.5, y as f32 + 0.5);
                let l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / c[3].max(1.0);
                let l = (l * 0.7 + luma(px) * 0.3).max(0.0).powf(0.8);
                let (u, v) = s.inner(x, y);
                let bend = (wavy(field(), u / k / 6.0, v / k / 6.0) - 0.5) * 0.35;
                let mut ink = 0.0f32;
                for ((sn, cs), below, off) in sets {
                    let deep = ((below - l) / 0.22).clamp(0.0, 1.0);
                    if deep > 0.0 {
                        let f = ((u * cs + v * sn) / k + off + bend).rem_euclid(1.0);
                        let d = (f - 0.5).abs();
                        ink = ink.max(((0.06 + 0.16 * deep - d) * sharp + 0.5).clamp(0.0, 1.0));
                    }
                }
                let a = px[3] as f32;
                whole(mixed(pale, dark, ink).map(|v| v * a), px[3])
            });
        }
        "sketch" => {
            let step = ((short * scale / 700.0).round() as usize).max(1);
            let soft = Small::mean(map, step, |c| {
                let l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0;
                if s.full { [l, 0.0, 0.0, c[3] / 255.0] } else { [l + 1.0 - c[3] / 255.0, 0.0, 0.0, 1.0] }
            }).soft(step as f32 * 1.05);
            let (gw, gh) = (soft.w, soft.h);
            let mut lines = Small { w: gw, h: gh, k: step, px: vec![[0.0; 4]; gw * gh] };
            let near = |v: f32| (v as usize) / step;
            let (left, right, top, foot) = if s.full { (near(s.edge[0]), near(s.edge[1]), near(s.edge[2]), near(s.edge[3])) } else { (0, gw - 1, 0, gh - 1) };
            for y in 0..gh {
                let row = |d: i32| (y as i32 + d).clamp(top as i32, foot as i32) as usize * gw;
                let (up, mid, low) = (row(-1), y * gw, row(1));
                for x in 0..gw {
                    let col = |d: i32| (x as i32 + d).clamp(left as i32, right as i32) as usize;
                    let (l, r) = (col(-1), col(1));
                    let g = |i: usize| soft.px[i][0] / soft.px[i][3].max(0.02);
                    let (gx, gy) = (g(up + r) + 2.0 * g(mid + r) + g(low + r) - g(up + l) - 2.0 * g(mid + l) - g(low + l), g(low + l) + 2.0 * g(low + x) + g(low + r) - g(up + l) - 2.0 * g(up + x) - g(up + r));
                    lines.px[y * gw + x][0] = smooth(0.05, 0.5, (gx * gx + gy * gy).sqrt());
                }
            }
            let f = field();
            over(map, &s, |x, y, px| {
                let edge = lines.at(x as f32 + 0.5, y as f32 + 0.5)[0];
                let shade = (0.42 - luma(px)).max(0.0) * 0.45;
                let (u, v) = s.inner(x, y);
                let tooth = 0.78 + 0.44 * quick(f, u / short * 420.0, v / short * 420.0);
                let ink = ((edge + shade) * tooth).clamp(0.0, 1.0);
                blended(px, mixed(pale, dark, ink), k)
            });
        }
        "sharpen" => {
            let r = (short * scale / 900.0).max(1.0);
            let soft = Small::mean(map, 1, same).soft(r);
            over(map, &s, |x, y, px| {
                let c = s.held(soft.px[y * w + x], px[3] as f32);
                whole([0, 1, 2].map(|i| px[i] as f32 + (px[i] as f32 - c[i]) * k), px[3])
            });
        }
        "lens-blur" => {
            let r = k * scale;
            let soft = bokeh(map, r, s.full);
            rows(map, &s, |x0, y, row| for (i, o) in row.iter_mut().enumerate() {
                *o = shown(s.held(soft.at((x0 + i) as f32 + 0.5, y as f32 + 0.5), o[3] as f32 / 255.0), x0 + i, y);
            });
        }
        "tilt-shift" => {
            let r = k * scale;
            let (full, half) = (bokeh(map, r, s.full), bokeh(map, r * 0.45, s.full));
            let (mid, band) = (e.n[1] as f32, e.n[2] as f32 / 2.0);
            rows(map, &s, |x0, y, row| for (i, o) in row.iter_mut().enumerate() {
                let v = s.inner(x0 + i, y).1 / s.own.height() as f32;
                let far = smooth(band, band + 0.32, (v - mid).abs()) * 2.0;
                if far <= 0.0 {
                    continue;
                }
                let at = ((x0 + i) as f32 + 0.5, y as f32 + 0.5);
                let a = o[3] as f32 / 255.0;
                let near = s.held(half.at(at.0, at.1), a);
                let c = if far < 1.0 {
                    let own = lit(*o);
                    std::array::from_fn(|n| own[n] + (near[n] - own[n]) * far)
                } else {
                    let wide = s.held(full.at(at.0, at.1), a);
                    std::array::from_fn(|n| near[n] + (wide[n] - near[n]) * (far - 1.0))
                };
                *o = shown(c, x0 + i, y);
            });
        }
        "streak" => {
            let (dx, dy) = way(e.n[1]);
            let long = k * dx.hypot(dy);
            let turns = (long / 1.2).max(2.0).log2().ceil() as i32;
            let mut now: Vec<[u16; 4]> = map.data_as_u8_slice().as_chunks::<4>().0.iter().map(|p| p.map(|v| (v as u16) << 7)).collect();
            let mut next = now.clone();
            let (left, right) = if s.full { (s.edge[0] as i32, s.edge[1] as i32) } else { (0, w as i32 - 1) };
            let (top, foot) = if s.full { (s.edge[2] as i32, s.edge[3] as i32) } else { (0, h as i32 - 1) };
            for i in 1..=turns {
                let f = k * 0.5f32.powi(i + 1);
                let (ox, oy) = ((dx * f * 2.0).round() as i32, (dy * f * 2.0).round() as i32);
                let (px, py) = (ox / 2, oy / 2);
                let (qx, qy) = (ox - px, oy - py);
                for y in s.y.clone() {
                    let pick = |d: i32| ((y as i32 + d).clamp(top, foot)) as usize * w;
                    let (a, b) = (&now[pick(-py)..][..w], &now[pick(qy)..][..w]);
                    for x in s.x.clone() {
                        let (m, n) = (a[(x as i32 - px).clamp(left, right) as usize], b[(x as i32 + qx).clamp(left, right) as usize]);
                        next[y * w + x] = std::array::from_fn(|c| (m[c] + n[c]).div_ceil(2));
                    }
                }
                std::mem::swap(&mut now, &mut next);
            }
            rows(map, &s, |x0, y, row| for (o, c) in row.iter_mut().zip(&now[y * w + x0..]) {
                *o = c.map(|v| ((v + 64) >> 7).min(255) as u8);
                o[3] = o[3].max(o[0]).max(o[1]).max(o[2]);
            });
        }
        "glow" | "halation" => {
            let red = name == "halation";
            let sigma = e.n[1] as f32 * scale / 2.0;
            let step = ((sigma / 2.0).round() as usize).clamp(1, 24);
            let from = if red { 0.72 } else { e.n[2] as f32 };
            let floor = open(from) * 0.7;
            let bright = move |c: Four| {
                let c = opening(c);
                let l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).max(c[0].max(c[1]).max(c[2]) * 0.6);
                let g = smooth(floor, floor + 0.35, l);
                c.map(|v| v * g)
            };
            let near = Small::mean(map, step, bright).soft(sigma);
            let wide = if red { None } else { Some(Small { w: near.w, h: near.h, k: near.k, px: near.px.clone() }.soft(sigma * 2.4)) };
            let gain = k * if red { 1.5 } else { 1.3 };
            rows(map, &s, |x0, y, row| for (i, o) in row.iter_mut().enumerate() {
                let at = ((x0 + i) as f32 + 0.5, y as f32 + 0.5);
                let a = near.at(at.0, at.1);
                let own = lit(*o);
                let add: Four = if s.full && own[3] < 0.002 {
                    [0.0; 4]
                } else if red {
                    let l = (a[0] + a[1] + a[2]) / 3.0 * (1.0 - own[0].min(1.0) * 0.85);
                    [l * 1.25, l * 0.30, l * 0.08, l]
                } else {
                    let b = wide.as_ref().map_or([0.0; 4], |w| w.at(at.0, at.1));
                    std::array::from_fn(|n| a[n] * 0.6 + b[n] * 0.8)
                };
                if bare {
                    let x = [0, 1, 2].map(|n| (add[n] * gain).min(1.0));
                    *o = shown([x[0], x[1], x[2], x[0].max(x[1]).max(x[2])], x0 + i, y);
                    continue;
                }
                if add[0].max(add[1]).max(add[2]) * gain < 0.0004 {
                    continue;
                }
                let c = std::array::from_fn(|n| {
                    let x = (add[n] * gain).min(1.0);
                    if n == 3 && s.full { own[3] } else if n < 3 { own[n] + x * (own[3].max(if s.full { 0.0 } else { 1.0 }) - own[n]).max(0.0) } else { (own[3] + x * (1.0 - own[3])).max(own[3]) }
                });
                *o = shown(if s.full { c } else { cover(c) }, x0 + i, y);
            });
        }
        "outline" => {
            let r = k * scale;
            let alpha: Vec<f32> = map.data().iter().map(|p| p.a as f32 / 255.0).collect();
            let near = far(&alpha, w, h, r.ceil() as usize);
            let own = e.inks[0].components[3];
            rows(map, &s, |x0, y, row| for (i, o) in row.iter_mut().enumerate() {
                let m = (r + 0.5 - near[y * w + x0 + i]).clamp(0.0, 1.0) * own * (1.0 - o[3] as f32 / 255.0) * 255.0;
                let a = (o[3] as f32 + m).round().min(255.0) as u8;
                *o = whole(std::array::from_fn(|n| o[n] as f32 + dark[n] * m), a);
            });
        }
        "contour" => {
            let (r, gap, wobble) = (k * scale, e.n[1] as f32 * scale, e.n[2] as f32);
            let c = Contour::of(map, short * scale, r + gap);
            let own = e.inks[0].components[3];
            let f = field();
            let turn = (s.t * 8.0).floor().rem_euclid(4096.0) as f32;
            let (wide, sway) = (short * scale * 0.05, wobble * short * scale * 0.012);
            rows(map, &s, |x0, y, row| for (i, o) in row.iter_mut().enumerate() {
                let (mut x, mut y) = ((x0 + i) as f32 + 0.5, y as f32 + 0.5);
                if wobble > 0.0 {
                    let (u, v) = (x / wide, y / wide);
                    (x, y) = (x + (wavy(f, u + turn * 17.3, v) - 0.5) * 2.0 * sway, y + (wavy(f, u, v + turn * 23.7 + 91.0) - 0.5) * 2.0 * sway);
                }
                let d = c.at(x, y);
                let inner = if gap > 0.0 { (d - gap + 0.5).clamp(0.0, 1.0) } else { 1.0 };
                let m = (r + gap + 0.5 - d).clamp(0.0, 1.0) * inner * own * (1.0 - o[3] as f32 / 255.0) * 255.0;
                let a = (o[3] as f32 + m).round().min(255.0) as u8;
                *o = whole(std::array::from_fn(|n| o[n] as f32 + dark[n] * m), a);
            });
        }
        "firm" => over(map, &s, |_, _, px| {
            let a = px[3] as f32 / 255.0;
            let to = a + (smooth(0.12, 0.6, a) - a) * k;
            whole([0, 1, 2].map(|i| px[i] as f32 * to / a), (to * 255.0).round() as u8)
        }),
        "scanlines" => {
            let size = e.n[1] as f32;
            over(map, &s, |x, y, px| {
                let v = s.inner(x, y).1 / size;
                let l = luma(px);
                let g = 1.0 - k * (0.5 - 0.5 * (v * std::f32::consts::TAU).cos()) * (1.0 - 0.35 * l) + k * 0.22;
                whole([0, 1, 2].map(|i| px[i] as f32 * g), px[3])
            });
        }
        "paper" => {
            let u = 1.0 / short * 1000.0;
            let f = field();
            over(map, &s, |x, y, px| {
                let (a, b) = s.inner(x, y);
                let (a, b) = (a * u, b * u);
                let grain = quick(f, a / 2.2, b / 2.2) - 0.5;
                let bend = 3.0 * quick(f, a / 60.0 + 17.0, b / 60.0);
                let fibre = 0.6 * quick(f, a / 34.0 + bend, b / 5.0 + 91.0) + 0.4 * quick(f, a / 15.0 + bend, b / 2.4 + 53.0) - 0.5;
                let fold = 0.65 * wavy(f, a / 240.0 + 5.0, b / 240.0) + 0.35 * wavy(f, a / 110.0, b / 110.0 + 77.0) - 0.5;
                let g = 1.0 + k * (grain * 0.13 + fibre * 0.10 + fold * 0.16 - 0.03);
                let l = [0, 1, 2].map(|i| px[i] as f32 * g + (px[3] as f32 * 0.93 - px[i] as f32) * k * 0.05);
                whole([l[0], l[1] * (1.0 - 0.008 * k), l[2] * (1.0 - 0.035 * k)], px[3])
            });
        }
        name if crate::cloth::NAMES.contains(&name) => {
            let Some(tile) = crate::cloth::tile(name) else { return };
            let size = e.n[1] as f32;
            let thread = if size > 0.0 { size } else { (short * 0.0075).clamp(4.0, 9.0) };
            let look = tile.look(thread, scale);
            let f = field();
            let c = s.back.as_coeffs();
            let level = c[1].abs() * (s.w as f64) < 1e-3;
            let old = |x: usize, y: usize| {
                let (a, b) = s.inner(x, y);
                wavy(f, a / thread / 42.0 + 5.0, b / thread / 42.0) - 0.5
            };
            const STEP: usize = 16;
            let line = std::cell::RefCell::new(vec![]);
            rows(map, &s, |x0, y, row| {
                let mut line = line.borrow_mut();
                if level {
                    look.line(s.inner(0, y).1, &mut line);
                }
                let mut i = 0;
                while i < row.len() {
                    let from = (x0 + i) / STEP * STEP;
                    let end = (from + STEP - x0).min(row.len());
                    let part = &mut row[i..end];
                    if part.iter().any(|p| p[3] > 0) {
                        let (w0, w1) = (old(from, y), old(from + STEP, y));
                        let (a0, b0) = s.inner(from, y);
                        for (n, px) in part.iter_mut().enumerate().filter(|(_, p)| p[3] > 0) {
                            let d = (x0 + i + n - from) as f32;
                            let [deep, pale] = if level { look.along(&line, a0 + c[0] as f32 * d) } else { look.at(a0 + c[0] as f32 * d, b0 + c[1] as f32 * d) };
                            let worn = w0 + (w1 - w0) * d / STEP as f32;
                            let g = 1.0 + k * (deep * 1.3 + worn * 0.14);
                            let to = (pale * k * (1.0 + worn)).clamp(0.0, 1.0);
                            *px = whole([0, 1, 2].map(|i| { let v = px[i] as f32 * g; v + (px[3] as f32 * 0.97 - v) * to }), px[3]);
                        }
                    }
                    i = end;
                }
            });
        }
        "tv" => {
            let src = map.data_as_u8_slice().as_chunks::<4>().0.to_vec();
            let (ow, oh) = (s.own.width() as f32, s.own.height() as f32);
            let lines = (short / 240.0).max(3.0 / scale);
            let part = short * 0.0022 * k * scale;
            let soft = Small::mean(map, 4, same).soft(short * scale * 0.008);
            let roll = (s.t as f32 * 0.17).fract();
            over(map, &s, |x, y, px| {
                let (u, v) = s.inner(x, y);
                let (a, b) = (u / ow * 2.0 - 1.0, v / oh * 2.0 - 1.0);
                let bend = 0.075 * k;
                let (a, b) = (a * (1.0 + b * b * bend), b * (1.0 + a * a * bend));
                let edge = ((1.0 - a.abs()) * ow / 2.0).min((1.0 - b.abs()) * oh / 2.0);
                let hole = short * 0.05 * k;
                let (cx, cy) = ((hole - (1.0 - a.abs()) * ow / 2.0).max(0.0), (hole - (1.0 - b.abs()) * oh / 2.0).max(0.0));
                let inside = edge.min(hole - (cx * cx + cy * cy).sqrt());
                let m = (inside * scale / 2.0 + 0.5).clamp(0.0, 1.0);
                let q = p.at * vello_cpu::kurbo::Point::new((a as f64 + 1.0) / 2.0 * s.own.width() + s.own.x0, (b as f64 + 1.0) / 2.0 * s.own.height() + s.own.y0);
                let (qx, qy) = (q.x as f32, q.y as f32);
                let c = [s.tap(&src, qx + part, qy)[0], s.tap(&src, qx, qy)[1], s.tap(&src, qx - part, qy)[2]];
                let glow = soft.at(qx, qy);
                let line = 0.5 - 0.5 * (((b + 1.0) / 2.0 * oh / lines).fract() * std::f32::consts::TAU).cos();
                let l = (c[0] + c[1] + c[2]) / 765.0;
                let near = 1.0 - ((b + 1.0) / 2.0 - roll).rem_euclid(1.0);
                let g = (1.0 - 0.36 * k * line * (1.0 - 0.4 * l) + 0.13 * k) * (1.0 + 0.05 * k * smooth(0.75, 1.0, near)) * (1.0 - 0.35 * k * smooth(0.45, 1.1, ((a * a + b * b) / 2.0).sqrt()));
                put(std::array::from_fn(|i| (c[i] * g + glow[i] * 0.10 * k) * m), px[3], x, y)
            });
        }
        "vhs" => {
            let src = map.data_as_u8_slice().as_chunks::<4>().0.to_vec();
            let tick = (s.t * 12.0).floor() as u32;
            let line = (short / 360.0).max(1.0);
            let bleed = Small::mean(map, ((short * scale / 180.0) as usize).clamp(1, 12), same).soft(short * scale * 0.007);
            let torn = rough(tick / 5, 9, 4);
            over(map, &s, |x, y, px| {
                let (u, v) = s.inner(x, y);
                let row = (v / line).floor();
                let wave = (cloud(row / 14.0, tick as f32 * 0.7, 41) - 0.5) * 0.006 + (rough(row as i32 as u32, tick, 43) - 0.5) * 0.0014;
                let place = v / s.own.height() as f32;
                let tear = smooth(0.035, 0.0, (place - torn).abs()) * 0.05 * (cloud(row / 3.0, tick as f32, 47) - 0.3);
                let foot = smooth(0.972, 1.0, place) * 0.09 * (0.6 + rough(row as i32 as u32, tick, 53));
                let dx = (wave + tear + foot) * short * k * scale;
                let (qx, qy) = (x as f32 + 0.5 + dx, y as f32 + 0.5);
                let c = s.tap(&src, qx, qy);
                let far = bleed.at(qx - short * scale * 0.006 * k, qy);
                let (l, lb) = (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2], 0.299 * far[0] + 0.587 * far[1] + 0.114 * far[2]);
                let a = px[3] as f32;
                let snow = (rough((u / line / 2.0) as i32 as u32, row as i32 as u32, tick + 61) - 0.5) * (0.07 + foot * 5.0 + tear.abs() * 6.0) * a;
                let out: Rgb = std::array::from_fn(|i| {
                    let bled = l + (far[i] - lb) * 1.12;
                    c[i] + (bled - c[i]) * k + snow * k
                });
                whole(out.map(|v| v * (1.0 - 0.06 * k) + a * 0.035 * k), px[3])
            });
        }
        "grain" => {
            let size = e.n[1] as f32;
            let tick = (s.t * 12.0).floor() as u32;
            let off = (rough(tick, 1, 71) * FINE as f32, rough(tick, 2, 73) * FINE as f32);
            let tile = grains();
            let curve: Vec<f32> = (0..=256).map(|i| (4.0 * i as f32 / 256.0 * (1.0 - i as f32 / 256.0)).max(0.0).sqrt().max(0.18) * k * 0.34 / 127.0).collect();
            let at = |v: f32| (v + 65536.0 * FINE as f32 / 64.0) as u32 as usize & (FINE - 1);
            over(map, &s, |x, y, px| {
                let (u, v) = s.inner(x, y);
                let n = tile[at(v / size * 2.0 + off.1) * FINE + at(u / size * 2.0 + off.0)] as f32;
                let g = n * curve[((luma(px) * 256.0) as usize).min(256)] * px[3] as f32;
                whole([0, 1, 2].map(|i| px[i] as f32 + g), px[3])
            });
        }
        "dust" => {
            let tick = (s.t * 12.0).floor() as u32;
            let (ow, oh) = (s.own.width() as f32, s.own.height() as f32);
            let many = 4 + (k * 16.0) as u32;
            let specks: Vec<[f32; 5]> = (0..many).filter(|i| rough(*i, tick, 89) < 0.55).map(|i| {
                let r = |n: u32| rough(i, tick, 97 + n);
                [r(1) * ow, r(2) * oh, short * (0.0012 + 0.004 * r(3).powi(3)), r(4) * 6.3, if r(5) < 0.7 { 1.0 } else { 0.0 }]
            }).collect();
            let hairs: Vec<[f32; 4]> = (0..3u32).filter(|i| rough(*i, tick / 3, 101) < 0.22 + 0.2 * k).map(|i| {
                let r = |n: u32| rough(i, tick / 3, 103 + n);
                [r(1) * ow, r(2) * oh, r(3) * 6.3, short * (0.03 + 0.05 * r(4))]
            }).collect();
            let line = (rough(tick / 18, 3, 107) < 0.6).then(|| (0.08 + 0.84 * rough(tick / 18, 4, 109)) * ow + (rough(tick, 5, 113) - 0.5) * short * 0.003);
            let beat = 1.0 + (rough(tick, 6, 127) - 0.5) * 0.05 * k;
            over(map, &s, |x, y, px| {
                let (u, v) = s.inner(x, y);
                let a = px[3] as f32;
                let mut c = [0, 1, 2].map(|i| px[i] as f32 * beat);
                let mut lay = |to: f32, m: f32| if m > 0.0 { c = c.map(|v| v + (to * a - v) * m.min(1.0)) };
                for [sx, sy, r, turn, pale] in &specks {
                    let (dx, dy) = (u - sx, v - sy);
                    let d2 = dx * dx + dy * dy;
                    if d2 < r * r * 6.0 {
                        let d = d2.sqrt() * (1.0 + 0.35 * (dy.atan2(dx) * 3.0 + turn).sin());
                        lay(*pale * 0.95, ((r - d) * scale + 0.5).clamp(0.0, 1.0) * k * 1.4);
                    }
                }
                for [hx, hy, turn, long] in &hairs {
                    let (sn, cs) = turn.sin_cos();
                    let (a1, b1) = ((u - hx) * cs + (v - hy) * sn, (v - hy) * cs - (u - hx) * sn);
                    if a1.abs() < *long && b1.abs() < *long {
                        let bow = long * 0.28 * (a1 / long * 2.2 + turn).sin();
                        lay(0.05, ((short * 0.0009 - (b1 - bow).abs()) * scale + 0.5).clamp(0.0, 1.0) * k * 1.1);
                    }
                }
                if let Some(at) = line {
                    let bit = cloud(v / short * 9.0, tick as f32, 131);
                    lay(0.95, ((short * 0.0007 - (u - at).abs()) * scale + 0.5).clamp(0.0, 1.0) * k * 0.5 * smooth(0.35, 0.7, bit));
                }
                whole(c, px[3])
            });
        }
        "light-leak" | "film-burn" => {
            let burn = name == "film-burn";
            let t = s.t as f32;
            let (ow, oh) = (s.own.width() as f32, s.own.height() as f32);
            const N: usize = 16;
            let (gw, gh) = (w.div_ceil(N) + 2, h.div_ceil(N) + 2);
            let mut cells = vec![[0.0f32; 4]; gw * gh];
            for (i, o) in cells.iter_mut().enumerate() {
                let (u, v) = s.inner((i % gw) * N, (i / gw) * N);
                let (a, b) = (u / ow, v / oh);
                let blob = |cx: f32, cy: f32, rx: f32, ry: f32| (-(((a - cx) / rx).powi(2) + ((b - cy) / ry).powi(2))).exp();
                *o = if burn {
                    let n = heap(a * 2.6 + t * 0.5, b * 2.6 * oh / ow - t * 0.34, 137);
                    let edge = (1.0 - a.min(1.0 - a).min(b.min(1.0 - b)) * 2.0).clamp(0.0, 1.0);
                    let heat = edge * 0.42 + n * 0.95 - 1.2 + k * 1.25;
                    [smooth(-0.22, 0.12, heat), smooth(-0.02, 0.42, heat) * 0.9, smooth(0.26, 0.62, heat) * 0.8, 0.0]
                } else {
                    let sway = |f: f32, o: f32| (t * f + o).sin();
                    let one = blob(-0.02 + 0.10 * sway(0.9, 0.0), 0.28 + 0.14 * sway(0.6, 1.0), 0.34, 0.52) * (0.8 + 0.2 * sway(1.7, 2.0));
                    let two = blob(1.04 + 0.08 * sway(0.7, 2.4), 0.74 + 0.16 * sway(0.5, 4.0), 0.30, 0.44) * (0.75 + 0.25 * sway(1.3, 0.7));
                    let core = blob(-0.06 + 0.09 * sway(0.9, 0.0), 0.26 + 0.14 * sway(0.6, 1.0), 0.15, 0.30);
                    let n = 0.72 + 0.56 * heap(a * 1.8 + t * 0.12, b * 1.8, 139);
                    let (r, y) = ((one + two * 0.8) * n * k, (core + two * two * 0.35) * n * k);
                    [dark[0] * r + pale[0] * y, dark[1] * r + pale[1] * y, dark[2] * r + pale[2] * y, 0.0]
                };
            }
            let field = Small { w: gw, h: gh, k: N, px: cells };
            over(map, &s, |x, y, px| {
                let c = field.at(x as f32 + 0.5 + N as f32 / 2.0, y as f32 + 0.5 + N as f32 / 2.0);
                let a = px[3] as f32;
                put(std::array::from_fn(|i| px[i] as f32 + c[i].min(1.0) * (a - px[i] as f32)), px[3], x, y)
            });
        }
        "zoom-blur" | "spin-blur" | "rays" | "sparkle" | "drops" | "lightning" => rays::draw(map, e, &s, p),
        _ => weather::draw(map, e, &s, p),
    }
}

fn opened() -> &'static [f32; 256] {
    static MADE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    MADE.get_or_init(|| std::array::from_fn(|i| open(i as f32 / 255.0)))
}

fn closed() -> &'static [f32] {
    static MADE: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| (0..=4096).map(|i| shut((i as f32 / 4096.0).powi(2)) * 255.0).collect())
}

fn lit(p: Px) -> Four {
    let t = opened();
    if p[3] == 255 {
        return [t[p[0] as usize], t[p[1] as usize], t[p[2] as usize], 1.0];
    }
    if p[3] == 0 {
        return [0.0; 4];
    }
    let a = p[3] as f32 / 255.0;
    [0, 1, 2, 3].map(|i| if i == 3 { a } else { t[(p[i] as f32 / a).min(255.0) as usize] * a })
}

fn cover(c: Four) -> Four {
    [c[0], c[1], c[2], c[3].max(c[0]).max(c[1]).max(c[2]).min(1.0)]
}

fn shown(c: Four, x: usize, y: usize) -> Px {
    let a = c[3].clamp(0.0, 1.0);
    if a < 0.002 {
        return [0; 4];
    }
    let t = closed();
    let v: Rgb = std::array::from_fn(|i| {
        let q = (c[i] / a).clamp(0.0, 1.0).sqrt() * 4096.0;
        let k = (q as usize).min(4095);
        (t[k] + (t[k + 1] - t[k]) * (q - k as f32)) * a
    });
    put(v, (a * 255.0).round() as u8, x, y)
}

fn bokeh(map: &Pixmap, r: f32, full: bool) -> Small {
    let step = ((r / 4.0).round() as usize).clamp(1, 24);
    let gain = |c: Four| 1.0 + 3.0 * smooth(0.55, 1.0, 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]);
    let own = Small::mean(map, step, |c| {
        let c = opening(c);
        c.map(|v| v * gain(c))
    });
    let mut out = own.disc(r);
    if !full {
        let weight = Small::mean(map, step, |c| [gain(opening(c)), 0.0, 0.0, 0.0]).disc(r);
        out.px.iter_mut().zip(&weight.px).for_each(|(o, w)| *o = o.map(|v| v / w[0].max(1.0)));
    }
    out
}
