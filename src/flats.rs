use std::fmt::Write;

pub const ALL: [(&str, &str, &str, f64); 10] = [
    ("street", "city town road bus taxi house neighbourhood pavement", "houses with windows, lamps, a pavement and a road. lights=\"0 to 1\" turns the windows on one after the other", 0.86),
    ("room", "attic home living bedroom wall floor sofa flat apartment interior evening", "a wall with light from a window, a picture, a plant, a lamp and a floor. lights=\"0 to 1\" is the lamp", 0.84),
    ("shelf", "shelves book books library shop store bookshop pantry", "a wall of shelves full of books and jars", 0.88),
    ("desk", "table office work app calendar study school laptop kitchen counter", "a table before a wall with window light, a mug, a lamp and books. lights=\"0 to 1\" is the lamp", 0.76),
    ("hills", "nature cliff cliffs valley mountain mountains field forest park trail garden travel morning farm grass meadow fence rabbit hedgehog", "ridges behind each other, a low sun, trees and a meadow", 0.86),
    ("sea", "water ocean lake boat summer holiday wave waves fish", "a horizon with a low sun, its path on the water and moving waves", 0.8),
    ("beach", "sand shore coast seaside holiday summer", "sand to stand on, a line of foam, the sea and a low sun behind it", 0.84),
    ("map", "route delivery stops navigation district address gps", "a city from above: blocks, a park, a river and streets", 0.5),
    ("sky", "cloud clouds stars space air weather flight dream", "a deep sky with moving clouds, stars on a dark ground and a light", 0.8),
    ("wall", "studio plain simple product", "a plain wall and a floor for any subject. lights=\"0 to 1\" moves the light from a window across the wall", 0.82),
];

type Rgb = [f64; 3];

fn rgb(v: &str) -> Option<Rgb> {
    let h = v.trim().strip_prefix('#')?;
    let long: String = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 => h.to_string(),
        _ => return None,
    };
    let part = |i: usize| long.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).map(f64::from);
    Some([part(0)?, part(2)?, part(4)?])
}

fn mix(a: Rgb, b: Rgb, k: f64) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0].round() as u8, c[1].round() as u8, c[2].round() as u8)
}

fn luma(c: Rgb) -> f64 {
    (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0
}

struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0 % 100_000) / 100_000.0
    }

    fn from(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.roll()
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.roll() * all.len() as f64) as usize % all.len()]
    }
}

pub struct Place<'a> {
    pub area: [f64; 4],
    pub colors: Vec<&'a str>,
    pub seed: u32,
    pub clear: f64,
    pub floor: Option<f64>,
    pub pan: &'a str,
    pub lights: &'a str,
    pub key: String,
}

struct Pen<'a> {
    p: &'a Place<'a>,
    out: String,
    dice: Dice,
    w: f64,
    h: f64,
    u: f64,
    floor: f64,
    top: f64,
    base: Rgb,
    hues: [Rgb; 3],
    dark: bool,
}

pub fn draw(name: &str, p: &Place) -> Result<String, String> {
    let kind = ALL.iter().find(|a| a.0 == name).ok_or("no such place")?;
    let mut all = vec![];
    for c in &p.colors {
        all.push(rgb(c).ok_or(format!("colors=\"{c}\" is not a colour like #1b1f3b"))?);
    }
    let base = all.first().copied().unwrap_or([31.0, 41.0, 74.0]);
    let usual = [[255.0, 179.0, 71.0], [214.0, 83.0, 75.0], [94.0, 158.0, 160.0]];
    let hues = std::array::from_fn(|i| all.get(i + 1).copied().unwrap_or(if all.len() > 1 { mix(all[1 + i % (all.len() - 1)], base, 0.25) } else { usual[i] }));
    let [_, _, w, h] = p.area;
    let mut pen = Pen { p, out: String::new(), dice: Dice(p.seed.wrapping_mul(2_654_435_761) | 1), w, h, u: w.min(h) / 100.0, floor: h * p.floor.unwrap_or(kind.3), top: h * p.clear, base, hues, dark: luma(base) < 0.45 };
    for _ in 0..4 {
        pen.dice.roll();
    }
    match name {
        "street" => pen.street(),
        "room" => pen.room(),
        "shelf" => pen.shelf(),
        "desk" => pen.desk(),
        "hills" => pen.hills(),
        "sea" => pen.sea(),
        "beach" => pen.beach(),
        "map" => pen.map(),
        "wall" => pen.plain(),
        _ => pen.sky(),
    }
    Ok(pen.out)
}

impl Pen<'_> {
    fn tone(&self, k: f64) -> Rgb {
        let far = if self.dark { mix([255.0; 3], self.hues[0], 0.25) } else { mix([40.0, 34.0, 60.0], self.hues[0], 0.35) };
        mix(self.base, far, k)
    }

    fn deep(&self, k: f64) -> Rgb {
        mix(self.base, if self.dark { [4.0, 5.0, 14.0] } else { [70.0, 52.0, 60.0] }, k)
    }

    fn cool(&self) -> Rgb {
        self.hues.into_iter().max_by(|a, b| (a[1] + a[2] - 2.0 * a[0]).total_cmp(&(b[1] + b[2] - 2.0 * b[0]))).unwrap_or(self.hues[2])
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64, c: Rgb) {
        let _ = write!(self.out, "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{r:.1}\" fill=\"{}\"/>", hex(c));
    }

    fn path(&mut self, d: &str, c: Rgb, more: &str) {
        let _ = write!(self.out, "<path d=\"{d}\" fill=\"{}\"{more}/>", hex(c));
    }

    fn ball(&mut self, x: f64, y: f64, rx: f64, ry: f64, c: Rgb, more: &str) {
        let _ = write!(self.out, "<ellipse cx=\"{x:.1}\" cy=\"{y:.1}\" rx=\"{rx:.1}\" ry=\"{ry:.1}\" fill=\"{}\"{more}/>", hex(c));
    }

    fn open(&mut self, depth: f64) {
        let still = self.p.pan.trim() == "0";
        self.out += &if still { "<g>".to_string() } else { format!("<g transform=\"translate({{-({})*{depth}}} 0)\">", self.p.pan) };
    }

    fn close(&mut self) {
        self.out += "</g>";
    }

    fn fall(&mut self, id: &str, a: Rgb, b: Rgb, y: f64, h: f64) {
        let key = format!("{}-{id}", self.p.key);
        let _ = write!(self.out, "<defs><linearGradient id=\"{key}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs><rect x=\"{:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{h:.1}\" fill=\"url(#{key})\"/>", hex(a), hex(b), -self.w, self.w * 3.0);
    }

    fn shine(&mut self, id: &str, x: f64, y: f64, r: f64, c: Rgb, much: f64, more: &str) {
        let key = format!("{}-{id}", self.p.key);
        let _ = write!(self.out, "<defs><radialGradient id=\"{key}\"><stop offset=\"0\" stop-color=\"{0}\" stop-opacity=\"{much}\"/><stop offset=\"0.4\" stop-color=\"{0}\" stop-opacity=\"{1:.3}\"/><stop offset=\"1\" stop-color=\"{0}\" stop-opacity=\"0\"/></radialGradient></defs><circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.1}\" fill=\"url(#{key})\"{more}/>", hex(c), much * 0.36);
    }

    fn lit(&self, k: f64) -> String {
        match self.p.lights.trim().parse::<f64>() {
            Ok(v) => format!(" opacity=\"{:.2}\"", ((v * 1.15 - k) / 0.15).clamp(0.0, 1.0)),
            _ => format!(" opacity=\"{{clamp((({})*1.15 - {k:.2})/0.15, 0, 1)}}\"", self.p.lights),
        }
    }

    fn spans(&mut self, least: f64, most: f64) -> Vec<(f64, f64)> {
        let (mut x, mut out) = (-self.w * 0.35, vec![]);
        while x < self.w * 1.35 {
            let wide = self.dice.from(least, most);
            out.push((x, wide));
            x += wide;
        }
        out
    }

    fn street(&mut self) {
        let (w, u, floor) = (self.w, self.u, self.floor);
        let high = floor - self.top;
        self.fall("air", self.base, self.tone(0.2), 0.0, floor);
        self.shine("moon", w * 0.8, floor - high * 0.5, u * 60.0, self.hues[0], if self.dark { 0.38 } else { 0.5 }, "");
        self.open(0.2);
        for (x, wide) in self.spans(u * 9.0, u * 17.0) {
            let tall = high * self.dice.from(0.55, 0.98);
            let c = self.tone(0.1);
            self.rect(x, floor - tall, wide + 1.0, tall, 0.0, c);
            if self.dice.roll() > 0.6 {
                self.rect(x + wide * 0.45, floor - tall - u * 5.0, u * 0.7, u * 5.0, 0.0, c);
            }
            for _ in 0..3 {
                let (a, b) = (self.dice.from(0.15, 0.75), self.dice.from(0.1, 0.6));
                self.rect(x + wide * a, floor - tall * (1.0 - b), u * 1.3, u * 1.9, 0.2 * u, mix(self.tone(0.1), self.hues[0], 0.45));
            }
        }
        self.close();
        self.open(0.55);
        let walls = [self.tone(0.2), mix(self.tone(0.2), self.hues[1], 0.42), mix(self.tone(0.16), self.hues[2], 0.3), self.tone(0.27)];
        let mut last = 9;
        for (n, (x, wide)) in self.spans(u * 20.0, u * 31.0).into_iter().enumerate() {
            let tall = high * self.dice.from(0.4, 0.68);
            let y = floor - tall;
            let mut hue = (self.dice.roll() * 4.0) as usize % 4;
            if hue == last {
                hue = (hue + 1) % 4;
            }
            last = hue;
            let wall = walls[hue];
            let roof = mix(wall, self.deep(1.0), 0.45);
            let rise = u * self.dice.from(5.0, 9.0);
            match n % 3 {
                0 => self.path(&format!("M{:.1} {y:.1} L{:.1} {:.1} L{:.1} {y:.1} Z", x - u, x + wide / 2.0, y - rise * 1.4, x + wide + u), roof, ""),
                1 => self.rect(x - u * 0.5, y - u * 1.6, wide + u, u * 2.4, 0.4 * u, roof),
                _ => self.path(&format!("M{:.1} {y:.1} L{:.1} {:.1} H{:.1} L{:.1} {y:.1} Z", x - u * 0.6, x + wide * 0.12, y - rise, x + wide * 0.88, x + wide + u * 0.6), roof, ""),
            }
            self.rect(x, y, wide + 0.6, tall, 0.0, wall);
            self.rect(x + wide - u * 1.6, y, u * 1.6 + 0.6, tall, 0.0, mix(wall, self.deep(1.0), 0.22));
            let cols = (wide / (u * 8.5)).floor().max(2.0);
            let rows = ((tall - u * 15.0) / (u * 10.5)).floor().max(1.0);
            let (ww, wh) = (u * 4.2, u * 6.0);
            let gap = (wide - cols * ww) / (cols + 1.0);
            for r in 0..rows as usize {
                for c in 0..cols as usize {
                    let (a, b) = (x + gap + c as f64 * (ww + gap), y + u * 4.0 + r as f64 * u * 10.5);
                    self.rect(a - u * 0.5, b - u * 0.5, ww + u, wh + u, u * 0.5, mix(wall, self.deep(1.0), 0.3));
                    self.rect(a, b, ww, wh, u * 0.3, mix(wall, self.deep(1.0), 0.62));
                    let k = self.dice.roll();
                    if k < 0.72 {
                        let on = self.lit(k);
                        let warm = mix(self.hues[0], [255.0, 244.0, 214.0], self.dice.from(0.1, 0.5));
                        let _ = write!(self.out, "<rect x=\"{a:.1}\" y=\"{b:.1}\" width=\"{ww:.1}\" height=\"{wh:.1}\" rx=\"{:.1}\" fill=\"{}\"{on}/>", u * 0.3, hex(warm));
                    }
                    self.rect(a + ww / 2.0 - u * 0.2, b, u * 0.4, wh, 0.0, mix(wall, self.deep(1.0), 0.3));
                    self.rect(a - u * 0.7, b + wh, ww + u * 1.4, u * 0.8, u * 0.3, mix(wall, [255.0; 3], 0.16));
                }
            }
            let door = x + wide * self.dice.from(0.2, 0.6);
            self.rect(door - u * 0.6, floor - u * 9.6, u * 6.2, u * 9.6, u * 0.6, mix(wall, [255.0; 3], 0.14));
            let hue = self.dice.pick(&self.hues.clone());
            self.rect(door, floor - u * 9.0, u * 5.0, u * 9.0, u * 0.4, mix(hue, self.deep(1.0), 0.35));
            self.ball(door + u * 4.1, floor - u * 4.4, u * 0.35, u * 0.35, self.hues[0], "");
        }
        self.close();
        let road = self.h - floor;
        self.rect(-w, floor, w * 3.0, road * 0.24, 0.0, self.tone(0.32));
        self.rect(-w, floor + road * 0.24, w * 3.0, road * 0.06, 0.0, self.tone(0.14));
        self.fall("road", mix(self.deep(0.35), [120.0; 3], 0.08), self.deep(0.6), floor + road * 0.3, road * 0.75);
        self.open(1.0);
        for i in -6..16 {
            self.rect(i as f64 * u * 16.0, floor + road * 0.66, u * 8.0, (road * 0.05).max(u * 0.5), u * 0.3, self.tone(0.42));
        }
        for i in -1..5 {
            let x = w * 0.09 + i as f64 * u * 62.0;
            let y = floor - high * 0.5;
            let foot = floor + road * 0.12;
            let c = self.deep(0.85);
            self.shine(&format!("lamp{i}"), x + u * 5.6, y + u * 1.5, u * 17.0, self.hues[0], if self.dark { 0.75 } else { 0.35 }, "");
            self.ball(x + u * 5.6, foot + u * 0.4, u * 15.0, road * 0.12, self.hues[0], if self.dark { " opacity=\"0.22\"" } else { " opacity=\"0.1\"" });
            self.rect(x - u * 0.6, y, u * 1.2, foot - y, u * 0.6, c);
            self.rect(x - u * 0.6, y - u * 0.4, u * 7.4, u * 1.1, u * 0.5, c);
            self.rect(x + u * 3.8, y + u * 0.4, u * 3.6, u * 1.5, u * 0.7, mix(self.hues[0], [255.0; 3], 0.55));
            self.rect(x - u * 1.4, foot - u * 1.6, u * 2.8, u * 1.8, u * 0.4, c);
        }
        self.close();
    }

    fn wall(&mut self, window: f64) {
        let (w, h, u, floor) = (self.w, self.h, self.u, self.floor);
        self.fall("wall", self.base, self.tone(if self.dark { 0.13 } else { 0.1 }), 0.0, floor);
        let light = mix(self.hues[0], [255.0; 3], 0.6);
        let a = w * window;
        let tall = floor - self.top * 0.7;
        for i in 0..2 {
            let x = a + i as f64 * u * 21.0;
            self.path(&format!("M{x:.1} {:.1} l{:.1} {:.1} v{:.1} l{:.1} {:.1} Z", floor - tall * 0.95, u * 18.0, u * 9.0, tall * 0.56, -u * 18.0, -u * 9.0), light, if self.dark { " opacity=\"0.1\"" } else { " opacity=\"0.45\"" });
        }
        self.shine("day", a + u * 20.0, floor - tall * 0.55, h.min(w) * 0.6, light, if self.dark { 0.2 } else { 0.5 }, "");
    }

    fn plain(&mut self) {
        let (w, h, u, floor) = (self.w, self.h, self.u, self.floor);
        let light = mix(self.hues[0], [255.0; 3], 0.45);
        self.fall("wall", self.tone(0.02), mix(self.tone(0.18), self.hues[0], 0.12), 0.0, floor);
        self.shine("back", w * 0.5, floor - (floor - self.top) * 0.4, w.max(h) * 0.62, light, if self.dark { 0.34 } else { 0.55 }, "");
        let _ = write!(self.out, "<g transform=\"translate({{{:.1}*({})}} 0)\">", w * 0.34, self.p.lights);
        let tall = floor - self.top;
        let (cw, ch) = (u * 15.0, tall * 0.4);
        for c in 0..3 {
            for r in 0..2 {
                let (x, y) = (w * 0.1 + c as f64 * u * 17.0, self.top + tall * 0.02 + r as f64 * (ch + u * 2.0) + c as f64 * u * 5.0);
                self.path(&format!("M{x:.1} {y:.1} l{cw:.1} {:.1} v{ch:.1} l{:.1} {:.1} Z", u * 4.4, -cw, -u * 4.4), light, if self.dark { " opacity=\"0.13\"" } else { " opacity=\"0.5\"" });
            }
        }
        self.close();
        self.rect(-w, floor - u * 1.2, w * 3.0, u * 1.2, 0.0, self.tone(0.3));
        self.fall("floor", mix(self.tone(0.24), self.hues[1], 0.2), mix(self.deep(0.25), self.hues[1], 0.18), floor, h - floor + 2.0);
        self.ball(w * 0.5, floor + (h - floor) * 0.3, w * 0.46, (h - floor) * 0.24, light, if self.dark { " opacity=\"0.14\"" } else { " opacity=\"0.4\"" });
    }

    fn lamp(&mut self, x: f64, y: f64, s: f64) {
        let on = self.lit(0.0);
        self.shine("glow", x, y - s * 17.0, s * 42.0, self.hues[0], 0.7, &on);
        self.rect(x - s * 0.5, y - s * 16.0, s, s * 16.0, 0.0, self.deep(0.75));
        self.rect(x - s * 4.0, y - s * 1.2, s * 8.0, s * 1.2, s * 0.6, self.deep(0.75));
        let shade = format!("M{:.1} {:.1} h{:.1} l{:.1} {:.1} h{:.1} Z", x - s * 3.6, y - s * 24.0, s * 7.2, s * 3.4, s * 10.0, -s * 14.0);
        self.path(&shade, mix(self.hues[1], self.base, 0.25), "");
        self.path(&shade, mix(self.hues[0], [255.0; 3], 0.45), &on);
    }

    fn plant(&mut self, x: f64, y: f64, s: f64) {
        let green = mix([74.0, 124.0, 89.0], self.base, 0.22);
        for (i, (turn, long)) in [(-58.0, 15.0), (52.0, 16.0), (-32.0, 20.0), (30.0, 21.0), (-10.0, 25.0), (12.0, 23.0)].into_iter().enumerate() {
            let _ = write!(self.out, "<g transform=\"translate({x:.1} {:.1}) rotate({{{turn} + 1.6*sin(t*0.9 + {i})}})\"><path d=\"M0 0 C{:.1} {:.1} {:.1} {:.1} 0 {:.1} C{:.1} {:.1} {:.1} {:.1} 0 0 Z\" fill=\"{}\"/></g>", y - s * 8.0, -s * 5.0, -s * long * 0.4, -s * 3.4, -s * long * 0.8, -s * long, s * 3.4, -s * long * 0.8, s * 5.0, -s * long * 0.4, hex(mix(green, if i % 2 == 0 { [255.0; 3] } else { [0.0; 3] }, 0.12)));
        }
        let pot = mix(self.hues[1], self.base, 0.15);
        self.path(&format!("M{:.1} {:.1} h{:.1} l{:.1} {:.1} h{:.1} Z", x - s * 5.0, y - s * 9.0, s * 10.0, -s * 1.4, s * 9.0, -s * 7.2), pot, "");
        self.rect(x - s * 5.6, y - s * 10.4, s * 11.2, s * 2.6, s * 0.5, mix(pot, [255.0; 3], 0.12));
    }

    fn books(&mut self, from: f64, to: f64, y: f64, high: f64, much: f64) {
        let mut x = from;
        while x < to - self.u * 2.0 {
            let wide = self.dice.from(2.0, 4.6) * self.u;
            if x + wide > to {
                break;
            }
            let tall = high * self.dice.from(0.66, 0.94);
            let light = if self.dark { [246.0, 236.0, 214.0] } else { [255.0, 252.0, 244.0] };
            let hue = self.dice.pick(&[self.hues[0], self.hues[1], self.hues[2], light, self.deep(0.7)]);
            let c = mix(self.base, hue, much);
            self.rect(x, y - tall, wide - self.u * 0.25, tall, self.u * 0.3, c);
            let band = mix(c, if luma(c) > 0.5 { self.deep(1.0) } else { [255.0; 3] }, 0.3);
            self.rect(x + wide * 0.18, y - tall * 0.84, wide * 0.52, self.u * 0.7, 0.0, band);
            self.rect(x + wide * 0.18, y - tall * 0.2, wide * 0.52, self.u * 0.7, 0.0, band);
            x += wide;
        }
    }

    fn room(&mut self) {
        let (w, h, u, floor) = (self.w, self.h, self.u, self.floor);
        self.open(0.35);
        self.wall(0.12);
        let high = floor - self.top;
        let (x, y) = (w * 0.68, self.top + high * 0.06);
        self.rect(x, y, u * 20.0, high * 0.32, u * 0.5, mix(self.tone(0.3), self.hues[1], 0.3));
        self.rect(x + u * 1.6, y + u * 1.6, u * 16.8, high * 0.32 - u * 3.2, 0.0, self.tone(0.12));
        self.ball(x + u * 12.0, y + high * 0.12, u * 3.0, u * 3.0, mix(self.hues[0], self.base, 0.15), "");
        self.path(&format!("M{:.1} {:.1} l{:.1} {:.1} l{:.1} {:.1} l{:.1} {:.1} V{:.1} H{:.1} Z", x + u * 1.6, y + high * 0.24, u * 6.0, -u * 5.0, u * 5.0, u * 4.0, u * 5.8, -u * 3.0, y + high * 0.32 - u * 1.6, x + u * 1.6), mix(self.hues[2], self.base, 0.3), "");
        self.close();
        self.rect(-w, floor - u * 2.6, w * 3.0, u * 2.6, 0.0, self.tone(0.3));
        self.fall("floor", mix(self.tone(0.2), self.hues[1], 0.22), mix(self.deep(0.3), self.hues[1], 0.16), floor, h - floor + 2.0);
        self.open(0.8);
        if floor > h * 0.62 {
            self.ball(w * 0.5, floor + (h - floor) * 0.55, w.min(u * 120.0) * 0.4, (h - floor) * 0.32, mix(self.tone(0.3), self.hues[2], 0.4), "");
            self.ball(w * 0.5, floor + (h - floor) * 0.55, w.min(u * 120.0) * 0.34, (h - floor) * 0.25, mix(self.tone(0.2), self.hues[2], 0.3), "");
        }
        self.plant(w - u * 11.0, floor + (h - floor) * 0.22, u * 1.35);
        let s = high / 100.0;
        let lx = u * 12.0;
        let on = self.lit(0.0);
        let foot = floor + (h - floor) * 0.2;
        let head = floor - s * 62.0;
        self.shine("glow", lx, head + u * 6.0, u * 46.0, self.hues[0], 0.7, &on);
        self.rect(lx - u * 0.5, head, u, foot - head, 0.0, self.deep(0.75));
        self.ball(lx, foot, u * 6.0, u * 1.2, self.deep(0.75), "");
        let shade = format!("M{:.1} {head:.1} h{:.1} l{:.1} {:.1} h{:.1} Z", lx - u * 4.5, u * 9.0, u * 3.5, u * 12.0, -u * 16.0);
        self.path(&shade, mix(self.hues[1], self.base, 0.25), "");
        self.path(&shade, mix(self.hues[0], [255.0; 3], 0.45), &on);
        self.close();
    }

    fn shelf(&mut self) {
        let (w, h, u, floor) = (self.w, self.h, self.u, self.floor);
        self.fall("wall", self.base, self.tone(0.1), 0.0, h);
        let wood = mix(self.tone(0.26), self.hues[0], 0.3);
        let rows = ((floor - self.top) / (u * 25.0)).round().max(1.0);
        let high = (floor - self.top) / rows;
        self.open(0.6);
        self.rect(-w * 0.4, self.top, w * 1.8, floor - self.top + u * 2.0, 0.0, self.deep(0.34));
        for r in 0..rows as usize {
            let y = self.top + (r + 1) as f64 * high;
            let mut x = -w * 0.3 - self.dice.roll() * u * 20.0;
            while x < w * 1.3 {
                let to = x + self.dice.from(18.0, 34.0) * u;
                self.books(x, to, y, high - u * 3.0, 0.62);
                x = to;
                if self.dice.roll() > 0.45 {
                    let s = u * 0.6;
                    if self.dice.roll() > 0.5 {
                        self.plant(x + u * 6.0, y, s);
                    } else {
                        let c = mix(self.hues[1], self.base, 0.4);
                        self.path(&format!("M{:.1} {y:.1} c{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} h{:.1} c{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} Z", x + u * 3.4, -u * 4.0, -u * 6.0, 0.0, -u * 9.0, u * 1.2, -u * 12.0, u * 3.4, u * 1.2, u * 3.0, u * 5.2, u * 6.0, u * 1.2, u * 12.0), c, "");
                    }
                    x += u * 12.0;
                }
            }
            self.rect(-w * 0.4, y, w * 1.8, u * 2.2, 0.0, wood);
            self.rect(-w * 0.4, y + u * 2.2, w * 1.8, u * 1.4, 0.0, self.deep(0.6));
        }
        self.rect(-w * 0.4, self.top - u * 2.2, w * 1.8, u * 2.6, 0.0, mix(wood, [255.0; 3], 0.1));
        self.close();
        self.fall("low", self.deep(0.3), self.deep(0.5), floor + u * 2.2, h - floor);
        let light = mix(self.hues[0], [255.0; 3], 0.4);
        self.shine("lamp", w * 0.5, self.top * 0.9, w.max(h) * 0.6, light, if self.dark { 0.24 } else { 0.4 }, "");
    }

    fn desk(&mut self) {
        let (w, h, u, floor) = (self.w, self.h, self.u, self.floor);
        self.open(0.35);
        self.wall(0.3);
        let y = floor - (floor - self.top) * 0.62;
        self.rect(w - u * 40.0, y, u * 60.0, u * 1.8, u * 0.3, self.tone(0.34));
        self.books(w - u * 37.0, w - u * 18.0, y, u * 17.0, 0.5);
        self.plant(w - u * 9.0, y, u * 0.8);
        self.close();
        let wood = mix(self.tone(0.3), self.hues[1], 0.28);
        self.rect(-w, floor, w * 3.0, u * 1.6, 0.0, mix(wood, [255.0; 3], 0.25));
        self.fall("top", wood, mix(wood, self.deep(1.0), 0.35), floor + u * 1.6, h - floor);
        self.open(0.9);
        for i in 0..5 {
            let y = floor + (h - floor) * (0.24 + 0.17 * i as f64);
            let x = self.dice.from(-0.1, 0.6) * w;
            let long = self.dice.from(0.3, 0.6) * w;
            self.rect(x, y, long, u * 0.35, u * 0.17, mix(wood, self.deep(1.0), 0.16));
        }
        let foot = floor + (h - floor) * 0.16;
        self.lamp(u * 13.0, foot, u * 1.5);
        let (x, s) = (w - u * 15.0, u * 1.1);
        self.ball(x, foot + s * 0.4, s * 8.0, s * 1.2, mix(wood, self.deep(1.0), 0.4), "");
        let _ = write!(self.out, "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\"/>", x + s * 5.0, foot - s * 5.6, s * 2.8, hex(mix(self.hues[2], self.base, 0.1)), s * 1.2);
        self.path(&format!("M{:.1} {:.1} h{:.1} v{:.1} q0 {:.1} {:.1} {:.1} h{:.1} q{:.1} 0 {:.1} {:.1} Z", x - s * 5.0, foot - s * 11.0, s * 10.0, s * 8.0, s * 3.0, -s * 3.0, s * 3.0, -s * 4.0, -s * 3.0, -s * 3.0, -s * 3.0), mix(self.hues[2], self.base, 0.1), "");
        for i in 0..2 {
            let _ = write!(self.out, "<path d=\"M{:.1} {:.1} q{:.1} {:.1} 0 {:.1} q{:.1} {:.1} 0 {:.1}\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"{:.1}\" stroke-linecap=\"round\" opacity=\"{{0.16 + 0.12*sin(t*2 + {i}*2)}}\"/>", x - s * 1.6 + i as f64 * s * 3.4, foot - s * 13.0, s * 2.0, -s * 2.0, -s * 4.0, -s * 2.0, -s * 2.0, -s * 4.0, s * 0.7);
        }
        self.close();
    }

    fn ridge(&mut self, y: f64, tall: f64, step: f64, c: Rgb) {
        let mut d = format!("M{:.1} {:.1}", -self.w * 0.4, self.h);
        let mut x = -self.w * 0.4;
        let mut at = y - tall * self.dice.roll();
        let _ = write!(d, " L{x:.1} {at:.1}");
        while x < self.w * 1.4 {
            let next = y - tall * self.dice.roll();
            let wide = step * self.dice.from(0.7, 1.3);
            let _ = write!(d, " C{:.1} {at:.1} {:.1} {next:.1} {:.1} {next:.1}", x + wide * 0.45, x + wide * 0.55, x + wide);
            (x, at) = (x + wide, next);
        }
        let _ = write!(d, " V{:.1} Z", self.h + 2.0);
        self.path(&d, c, "");
    }

    fn hills(&mut self) {
        let (w, h, u, floor) = (self.w, self.h, self.u, self.floor);
        let high = floor - self.top;
        let sun = mix(self.hues[0], [255.0; 3], 0.35);
        self.fall("air", self.base, mix(self.tone(0.12), sun, 0.55), 0.0, floor);
        let (sx, sy) = (w * 0.7, self.top + high * 0.3);
        self.shine("sun", sx, sy, u * 75.0, sun, 0.75, "");
        self.ball(sx, sy, u * 8.0, u * 8.0, mix(sun, [255.0; 3], 0.4), "");
        self.cloud(w * 0.2, self.top + high * 0.05, u * 1.3, 0.35);
        let far = mix(self.base, sun, 0.4);
        let near = if self.dark { mix(self.deep(0.5), self.cool(), 0.24) } else { mix(self.cool(), [30.0, 50.0, 50.0], 0.4) };
        for i in 0..5 {
            let k = i as f64 / 4.0;
            self.open(0.1 + k * 0.9);
            let y = self.top + high * (0.52 + 0.5 * k);
            let c = mix(far, near, 0.16 + 0.84 * k);
            self.ridge(y, high * (0.3 - 0.2 * k), u * (34.0 + 22.0 * k), c);
            if i > 1 {
                let s = u * (0.7 + 0.8 * (k - 0.5));
                for (x, _) in self.spans(u * 9.0, u * 26.0) {
                    let foot = y + u * self.dice.from(2.0, 6.0);
                    let c = mix(c, near, 0.6);
                    let c = mix(c, self.deep(1.0), 0.3);
                    let tall = s * self.dice.from(13.0, 20.0);
                    self.rect(x - s * 0.5, foot - s * 3.0, s, s * 4.0, 0.0, c);
                    for (part, half) in [(0.0, 5.0), (0.28, 4.0), (0.56, 2.9)] {
                        self.path(&format!("M{:.1} {:.1} L{x:.1} {:.1} L{:.1} {:.1} Z", x - s * half, foot - s * 2.0 - tall * part, foot - s * 2.0 - tall * (part + 0.48), x + s * half, foot - s * 2.0 - tall * part), c, "");
                    }
                }
            }
            self.close();
        }
        self.fall("grass", near, mix(near, self.deep(1.0), 0.3), floor + u * 2.0, h - floor);
    }

    fn cloud(&mut self, x: f64, y: f64, s: f64, much: f64) {
        let c = mix([255.0; 3], self.hues[0], 0.12);
        let _ = write!(self.out, "<g transform=\"translate({{{x:.1} + t*{:.2}}} {y:.1})\" opacity=\"{much}\"><path d=\"M{:.1} 0 a{r:.1} {r:.1} 0 0 1 {:.1} {:.1} a{q:.1} {q:.1} 0 0 1 {:.1} {:.1} a{r:.1} {r:.1} 0 0 1 {:.1} {:.1} a{p:.1} {p:.1} 0 0 1 {:.1} {:.1} Z\" fill=\"{}\"/></g>", s * 1.6, -s * 14.0, s * 3.0, -s * 6.0, s * 12.0, -s * 3.0, s * 8.0, s * 4.0, s * 3.0, s * 5.0, hex(c), r = s * 5.0, q = s * 7.0, p = s * 3.6);
    }

    fn sea(&mut self) {
        let (w, h, u) = (self.w, self.h, self.u);
        let line = self.top + (self.floor - self.top) * 0.45;
        let sun = mix(self.hues[0], [255.0; 3], 0.35);
        self.fall("air", self.base, mix(self.tone(0.1), sun, 0.6), 0.0, line);
        self.shine("sun", w * 0.5, line - u * 4.0, u * 80.0, sun, 0.85, "");
        self.ball(w * 0.5, line - u * 4.0, u * 11.0, u * 11.0, mix(sun, [255.0; 3], 0.4), "");
        self.cloud(w * 0.16, line - u * 20.0, u * 1.2, 0.3);
        self.cloud(w * 0.8, line - u * 27.0, u, 0.22);
        let water = mix(self.base, self.cool(), 0.45);
        self.fall("water", mix(water, sun, 0.42), mix(water, self.deep(1.0), 0.45), line, h - line + 2.0);
        for i in 0..9 {
            let k = i as f64 / 8.0;
            let y = line + u * 1.5 + (h - line) * 0.62 * k * (0.5 + 0.5 * k);
            let wide = u * (7.0 + 20.0 * k) * self.dice.from(0.75, 1.2);
            let _ = write!(self.out, "<rect x=\"{{{:.1} + {:.1}*sin(t*1.3 + {i})}}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{:.1}\" fill=\"{}\" opacity=\"{:.2}\"/>", w * 0.5 - wide, u * (0.8 + 2.0 * k), wide * 2.0, u * (0.6 + 0.9 * k), u * 0.6, hex(mix(sun, [255.0; 3], 0.4)), 0.85 - 0.45 * k);
        }
        for i in 0..4 {
            let k = (i + 1) as f64 / 4.0;
            let y = line + (h - line) * (0.12 + 0.62 * k * (0.4 + 0.6 * k));
            let (step, tall) = (u * (9.0 + 13.0 * k), u * (0.9 + 2.0 * k));
            let mut d = format!("M{:.1} {:.1} V{y:.1}", -w * 0.3, h + 2.0);
            let mut x = -w * 0.3;
            while x < w * 1.3 {
                let _ = write!(d, " q{:.1} {:.1} {:.1} 0 q{:.1} {tall:.1} {:.1} 0", step / 4.0, -tall, step / 2.0, step / 4.0, step / 2.0);
                x += step;
            }
            let _ = write!(d, " V{:.1} Z", h + 2.0);
            self.open(0.3 + 0.7 * k);
            let _ = write!(self.out, "<g transform=\"translate({{{:.1}*sin(t*0.7 + {i})}} {{{:.1}*sin(t*1.1 + {i}*1.7)}})\"><path d=\"{d}\" fill=\"{}\" opacity=\"0.5\"/></g>", u * (2.0 + 4.0 * k), u * (0.4 + 0.9 * k), hex(mix(water, self.deep(1.0), 0.1 + 0.5 * k)));
            self.close();
        }
    }

    fn beach(&mut self) {
        let (w, h, u) = (self.w, self.h, self.u);
        self.sea();
        let edge = self.floor - u * 7.0;
        let sand = mix([240.0, 210.0, 158.0], if self.dark { [84.0, 58.0, 74.0] } else { self.base }, if self.dark { 0.45 } else { 0.12 });
        let shore = |y: f64| format!("M{:.1} {y:.1} C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1} S{:.1} {:.1} {:.1} {:.1} V{:.1} H{:.1} Z", -w * 0.3, w * 0.05, y - u * 3.0, w * 0.25, y + u * 2.5, w * 0.5, y + u * 0.4, w * 0.95, y - u * 2.4, w * 1.3, y + u * 0.6, h + 2.0, -w * 0.3);
        let _ = write!(self.out, "<g transform=\"translate(0 {{{:.1}*sin(t*0.9)}})\"><path d=\"{}\" fill=\"{}\" opacity=\"0.75\"/></g>", u * 0.7, shore(edge - u * 1.3), hex(mix(sand, [255.0; 3], 0.8)));
        self.path(&shore(edge), sand, "");
        self.path(&shore(edge + u * 7.5), mix(sand, self.deep(1.0), 0.1), "");
        for _ in 0..26 {
            let (x, y, r) = (self.dice.from(-w * 0.1, w * 1.1), self.dice.from(edge + u * 3.0, h), self.dice.from(0.25, 0.6));
            self.ball(x, y, u * r * 1.6, u * r, mix(sand, self.deep(1.0), 0.22), "");
        }
    }

    fn map(&mut self) {
        let (w, h, u) = (self.w, self.h, self.u);
        let ground = self.tone(0.1);
        self.rect(-w * 0.4, -h * 0.2, w * 1.8, h * 1.4, 0.0, self.tone(0.27));
        self.open(1.0);
        let (step, road) = (u * 19.0, u * 2.6);
        let cols = (w * 1.6 / step) as i32;
        let rows = (h * 1.2 / (step * 0.8)) as i32;
        let park = (cols / 2 + (self.dice.roll() * 3.0) as i32 - 1, rows / 2);
        for r in 0..rows {
            let mut c = 0;
            while c < cols {
                let twice = self.dice.roll() > 0.68;
                let (x, y) = (-w * 0.3 + c as f64 * step, -h * 0.08 + r as f64 * step * 0.8);
                let wide = if twice { step * 2.0 } else { step } - road;
                let tall = step * 0.8 - road;
                if (c == park.0 || twice && c + 1 == park.0) && r == park.1 {
                    let green = mix(ground, [88.0, 150.0, 104.0], 0.62);
                    self.rect(x, y, wide, tall, u, green);
                    for _ in 0..7 {
                        let (a, b) = (self.dice.from(0.1, 0.9), self.dice.from(0.18, 0.82));
                        self.ball(x + wide * a, y + tall * b, u * 1.2, u * 1.2, mix(green, [255.0; 3], 0.16), "");
                    }
                } else {
                    self.rect(x, y, wide, tall, u * 0.8, ground);
                    let mut a = u * 1.1;
                    while a < wide - u * 3.0 {
                        let long = (self.dice.from(3.4, 6.8) * u).min(wide - a - u * 1.1);
                        for b in [0.0, 1.0] {
                            if self.dice.roll() > 0.14 {
                                let hue = self.dice.pick(&[self.tone(0.18), self.tone(0.22), mix(self.tone(0.18), self.hues[1], 0.2), mix(self.tone(0.18), self.hues[0], 0.16)]);
                                self.rect(x + a, y + u * 1.1 + b * tall * 0.48, long - u * 0.7, tall * 0.41, u * 0.35, hue);
                            }
                        }
                        a += long;
                    }
                }
                c += if twice { 2 } else { 1 };
            }
        }
        let river = mix(mix(self.base, self.hues[2], 0.4), [70.0, 130.0, 190.0], 0.4);
        for (wide, c) in [(u * 13.0, self.tone(0.32)), (u * 10.6, river)] {
            let _ = write!(self.out, "<path d=\"M{:.1} {:.1} C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{wide:.1}\"/>", -w * 0.35, h * 0.93, w * 0.35, h * 1.04, w * 0.55, h * 0.55, w * 1.35, h * 0.72, hex(c));
        }
        self.close();
        let key = format!("{}-calm", self.p.key);
        let c = hex(self.base);
        let _ = write!(self.out, "<defs><linearGradient id=\"{key}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{c}\"/><stop offset=\"0.62\" stop-color=\"{c}\" stop-opacity=\"0.9\"/><stop offset=\"1\" stop-color=\"{c}\" stop-opacity=\"0\"/></linearGradient></defs><rect x=\"0\" y=\"0\" width=\"{w:.1}\" height=\"{:.1}\" fill=\"url(#{key})\"/>", self.top * 1.25);
    }

    fn sky(&mut self) {
        let (w, h, u) = (self.w, self.h, self.u);
        let light = mix(self.hues[0], [255.0; 3], 0.4);
        self.fall("air", self.base, mix(self.tone(0.16), self.cool(), 0.45), 0.0, h);
        self.shine("light", w * 0.72, self.top + (h - self.top) * 0.4, w.min(h) * 0.95, light, if self.dark { 0.5 } else { 0.7 }, "");
        if self.dark {
            for i in 0..70 {
                let (x, y) = (self.dice.roll() * w, self.dice.roll() * h * 0.85);
                let r = u * self.dice.from(0.15, 0.42);
                let _ = write!(self.out, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.2}\" fill=\"#ffffff\" opacity=\"{{{:.2} + 0.2*sin(t*{:.2} + {i})}}\"/>", self.dice.from(0.3, 0.7), self.dice.from(0.8, 2.2));
            }
        }
        let much = if self.dark { 0.26 } else { 0.7 };
        for (x, k, s) in [(0.16, 0.2, 1.3), (0.86, 0.42, 1.0), (0.4, 0.66, 1.7), (0.95, 0.86, 2.4), (0.08, 0.98, 2.9), (0.55, 1.08, 3.4)] {
            self.open(s / 3.4);
            self.cloud(w * x, self.top + (h - self.top) * k, u * s, much * (0.6 + 0.12 * s));
            self.close();
        }
    }
}
