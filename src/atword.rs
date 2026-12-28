use crate::{face::Face, sound, trim::Word};
use std::path::Path;
use vello_cpu::kurbo::Rect;

const STAYS: f64 = 2.4;
const APART: f64 = 1.2;
const ENDINGS: [&str; 4] = ["", "s", "es", "n"];

pub struct Stage<'a> {
    pub size: (f64, f64),
    pub clip: (f64, f64),
    pub across: f64,
    pub near: f64,
    pub face: Option<Face>,
    pub faces: &'a [Face],
}

pub struct Shown {
    pub tags: String,
    pub said: String,
}

struct Picture {
    file: String,
    size: (f64, f64),
    names: Vec<String>,
}

struct Cue {
    who: usize,
    words: String,
    from: f64,
}

fn name(text: &str) -> Option<String> {
    let mut all = sound::plain(&text.replace(|c: char| !c.is_alphanumeric(), " "));
    while all.len() > 1 && all.last().is_some_and(|w| w.chars().all(|c| c.is_ascii_digit())) {
        all.pop();
    }
    let whole = all.join(" ");
    (whole.chars().count() > 2 || !whole.is_ascii() && !whole.is_empty()).then_some(whole)
}

fn pictures(dir: &Path) -> Vec<Picture> {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_string_lossy().to_lowercase().as_str()))).collect();
    all.sort();
    all.into_iter().filter_map(|p| {
        let size = image::image_dimensions(&p).ok()?;
        let more = std::fs::read_to_string(p.with_extension("txt")).unwrap_or_default();
        let names = std::iter::once(p.file_stem()?.to_string_lossy().to_string()).chain(more.split([',', '\n']).take(12).map(str::to_string)).filter_map(|n| name(&n)).collect();
        Some(Picture { file: p.file_name()?.to_str().filter(|n| !n.starts_with('.'))?.to_string(), size: (size.0 as f64, size.1 as f64), names })
    }).collect()
}

fn said(words: &[Word], name: &str) -> Option<(String, f64)> {
    let want: Vec<&str> = name.split(' ').collect();
    let last = want.len() - 1;
    let alike = |w: &Word, k: usize| {
        let heard = sound::plain(&w.0).concat();
        heard == want[k] || k == last && ENDINGS.iter().any(|e| heard.strip_suffix(e) == Some(want[k]))
    };
    words.windows(want.len()).find(|g| g.iter().enumerate().all(|(k, w)| alike(w, k))).map(|g| (sound::plain(&g.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ")).join(" "), g[0].1))
}

fn later(words: &[Word], from: f64) -> Option<(String, f64)> {
    let first = words.iter().position(|w| w.1 >= from)?;
    (first..words.len()).find_map(|i| (1..=6).filter(|n| i + n <= words.len()).find_map(|n| {
        let text = sound::plain(&words[i..i + n].iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ")).join(" ");
        (!text.is_empty() && !text.ends_with(|c: char| c.is_ascii_digit()) && sound::find(words, &text) == Some(words[i].1)).then_some((text, words[i].1))
    }))
}

impl Stage<'_> {
    fn heads(&self, from: f64, to: f64) -> Vec<Rect> {
        let (w, h) = self.size;
        let k = (w / self.clip.0).max(h / self.clip.1);
        let drawn = (self.clip.0 * k, self.clip.1 * k);
        let seat = |x: f64, y: f64| ((w - drawn.0) * self.across + x * drawn.0, (h - drawn.1) / 2.0 + y * drawn.1);
        let close = self.face.filter(|_| self.near > 1.0).map(|f| {
            let grown = self.near.min(0.45 / f.h.max(0.01)).max(1.0);
            let at = seat(f.x + f.w / 2.0, f.y + f.h * 0.4);
            let hold = |at: f64, goal: f64, most: f64| if grown > 1.0 { ((grown * at - goal) / (grown - 1.0)).clamp(0.0, most) } else { 0.0 };
            (grown, hold(at.0, w / 2.0, w), hold(at.1, h * if h > w * 1.2 { 0.34 } else { 0.42 }, h))
        });
        let seen = self.faces.iter().filter(|f| f.at >= from - 0.4 && f.at <= to + 0.4).chain(&self.face);
        let mut all: Vec<Rect> = seen.flat_map(|f| {
            let (a, b) = (seat(f.x - 0.2 * f.w, f.y - 0.45 * f.h), seat(f.x + 1.2 * f.w, f.y + 1.2 * f.h));
            let plain = Rect::new(a.0, a.1, b.0, b.1);
            let grown = close.map(|(g, x, y)| Rect::new(x + (plain.x0 - x) * g, y + (plain.y0 - y) * g, x + (plain.x1 - x) * g, y + (plain.y1 - y) * g));
            std::iter::once(plain).chain(grown)
        }).collect();
        if all.is_empty() {
            all.push(Rect::new(w * 0.2, h * 0.25, w * 0.8, h));
        }
        all
    }

    fn place(&self, size: (f64, f64), from: f64, to: f64) -> Option<Rect> {
        let (w, h) = self.size;
        let unit = w.min(h) / 100.0;
        let room = crate::zones::talk(w, h, &[]).unwrap_or(Rect::new(w * 0.04, h * 0.05, w * 0.96, h * 0.88));
        let room = Rect::new(room.x0, room.y0, room.x1, room.y1 - 24.0 * unit);
        let heads = self.heads(from, to);
        let free = |r: &Rect| heads.iter().all(|o| o.x0 >= r.x1 || o.x1 <= r.x0 || o.y0 >= r.y1 || o.y1 <= r.y0);
        let most = (room.width() / size.0).min(room.height() / size.1).min(0.42 * w.max(h) / size.0.max(size.1)).min(2.0);
        let mid = heads.iter().fold(heads[0], |a, b| a.union(*b)).center();
        (0..24).map(|k| most * (1.0 - k as f64 / 30.0)).find_map(|k| {
            let (a, b) = (size.0 * k, size.1 * k);
            let spots = (0..=24).flat_map(|i| (0..=24).map(move |j| (i, j))).map(|(i, j)| {
                let (x, y) = (room.x0 + (room.width() - a) * j as f64 / 24.0, room.y0 + (room.height() - b) * i as f64 / 24.0);
                Rect::new(x, y, x + a, y + b)
            });
            (a * b >= 0.02 * w * h && a.min(b) >= 10.0 * unit).then(|| spots.filter(free).min_by(|p, q| (p.center().y - mid.y).abs().total_cmp(&(q.center().y - mid.y).abs()))).flatten()
        })
    }
}

pub fn find(dir: &Path, words: &[Word], cut: impl Fn(f64) -> f64, long: f64, stage: &Stage) -> Shown {
    let all = pictures(dir);
    let mut out = Shown { tags: String::new(), said: String::new() };
    if all.is_empty() {
        return out;
    }
    let (mut cues, mut never): (Vec<Cue>, Vec<&str>) = (vec![], vec![]);
    for (who, p) in all.iter().enumerate() {
        match p.names.iter().filter_map(|n| said(words, n)).min_by(|a, b| a.1.total_cmp(&b.1)) {
            Some((words, from)) => cues.push(Cue { who, words, from }),
            None => never.push(&p.file),
        }
    }
    cues.sort_by(|a, b| a.from.total_cmp(&b.from));
    let attr = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    let mut kept: Vec<Cue> = vec![];
    for c in cues {
        match kept.last().filter(|k| cut(c.from) - cut(k.from) < APART) {
            Some(k) => out.said += &format!("Not shown: {}, because \"{}\" is said right after {} comes\n", all[c.who].file, c.words, all[k.who].file),
            None => kept.push(c),
        }
    }
    for (n, c) in kept.iter().enumerate() {
        let p = &all[c.who];
        let over = words.iter().map(|w| w.1).find(|t| cut(*t) >= cut(c.from) + STAYS).and_then(|t| later(words, t));
        let next = kept.get(n + 1).map(|k| (k.words.clone(), k.from));
        let until = match (over, next) {
            (Some(a), Some(b)) => Some(if b.1 < a.1 { b } else { a }),
            (a, b) => a.or(b),
        };
        let to = until.as_ref().map_or(long, |u| u.1);
        let Some(r) = stage.place(p.size, c.from, to) else {
            out.said += &format!("Not shown: {}, because beside the face and the captions there is no room for it when \"{}\" is said\n", p.file, c.words);
            continue;
        };
        let end = until.as_ref().map_or(String::new(), |u| format!(" until=\"{}\"", attr(&u.0)));
        out.tags += &format!("\n  <img src=\"{}\" alt=\"{}\" at=\"{}\"{end}\n    style=\"position: absolute; left: {:.0}px; top: {:.0}px; width: {:.0}px; height: {:.0}px; border-radius: 2.5fu; box-shadow: 0px 1fu 4fu rgba(0,0,0,0.35)\"/>", attr(&p.file), attr(&p.names[0]), attr(&c.words), r.x0, r.y0, r.width(), r.height());
        out.said += &format!("Picture: {} comes when \"{}\" is said, at {:.1} s of the film{}\n", p.file, c.words, cut(c.from), until.map_or(", and stays".into(), |u| format!(", and goes at \"{}\"", u.0)));
    }
    if !never.is_empty() {
        let more = if never.len() > 6 { format!(" and {} more", never.len() - 6) } else { String::new() };
        out.said += &format!("Not shown: {}{more}, because what the file is called is never said. Call it like the thing, box.png, or write the words to listen for into box.txt beside it: box, parcel\n", never[..never.len().min(6)].join(", "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Vec<Word> {
        "We open the boxes and then the coffee grinder turns. The box is green. Pour slowly and enjoy it every day".split(' ').enumerate().map(|(i, w)| (w.to_string(), i as f64 * 0.5, i as f64 * 0.5 + 0.4)).collect()
    }

    #[test]
    fn a_name_is_found_where_it_is_first_said_and_only_as_whole_words() {
        let w = words();
        assert_eq!(said(&w, &name("Box").unwrap()), Some(("boxes".into(), 1.5)));
        assert_eq!(said(&w, &name("coffee_grinder-02").unwrap()), Some(("coffee grinder".into(), 3.5)));
        assert_eq!((said(&w, "grind"), said(&w, "day light"), name("IT"), name("7")), (None, None, None, None));
        let (text, at) = later(&w, 3.0).unwrap();
        assert!(at >= 3.0 && sound::find(&w, &text) == Some(at), "{text} {at}");
    }

    #[test]
    fn a_picture_never_touches_a_face_or_the_captions_also_in_a_close_up() {
        let face = Face { at: 1.0, x: 0.42, y: 0.2, w: 0.16, h: 0.3, sure: 1.0 };
        for (size, near) in [((1920.0, 1080.0), 1.0), ((1920.0, 1080.0), 1.3), ((1080.0, 1920.0), 1.0)] {
            let small = Face { x: 0.38, y: 0.42, w: 0.24, h: 0.14, ..face };
            let own = if size.0 > size.1 { face } else { small };
            let s = Stage { size, clip: size, across: 0.5, near, face: Some(own), faces: &[own] };
            for picture in [(800.0, 800.0), (1600.0, 500.0), (500.0, 900.0)] {
                let r = s.place(picture, 0.5, 2.0).unwrap_or_else(|| panic!("{size:?} {near} {picture:?}"));
                assert!(s.heads(0.5, 2.0).iter().all(|h| h.intersect(r).area() <= 0.0), "{r:?}");
                assert!(r.y1 < if size.0 > size.1 { 0.68 * size.1 } else { 1000.0 } && r.x0 > 0.0 && r.x1 < size.0, "{r:?}");
                assert!((r.width() / r.height() - picture.0 / picture.1).abs() < 0.01);
            }
        }
        let all = Face { x: 0.05, y: 0.05, w: 0.9, h: 0.9, ..face };
        assert!(Stage { size: (1080.0, 1920.0), clip: (1080.0, 1920.0), across: 0.5, near: 1.0, face: Some(all), faces: &[all] }.place((800.0, 800.0), 0.0, 1.0).is_none());
    }
}
