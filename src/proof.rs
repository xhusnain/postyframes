use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

pub const CODE: u8 = 3;
pub const FAR: u8 = 12;
const MOST: usize = 32;
const LEAST: usize = 16;
const DRAWN_AGAIN: usize = 8;
const STILL: usize = 4;

static FAULT: AtomicBool = AtomicBool::new(false);

pub fn faulted() -> bool {
    FAULT.load(Ordering::Relaxed)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Note(Vec<u8>);

fn cut(all: usize, parts: usize, n: usize) -> usize {
    all * n / parts
}

fn fields<const STEP: usize>(out: &mut Vec<u8>, px: &[u8], (w, h): (usize, usize), (cols, rows): (usize, usize), sum: impl Fn(&[u8]) -> u32) {
    let mut line = vec![0u32; cols];
    for r in 0..rows {
        line.fill(0);
        let (from, to) = (cut(h, rows, r), cut(h, rows, r + 1));
        for row in px[from * w * STEP..to * w * STEP].chunks_exact(w * STEP) {
            for (c, all) in line.iter_mut().enumerate() {
                *all += sum(&row[cut(w, cols, c) * STEP..cut(w, cols, c + 1) * STEP]);
            }
        }
        out.extend(line.iter().enumerate().map(|(c, all)| {
            let n = ((to - from) * (cut(w, cols, c + 1) - cut(w, cols, c))) as u32;
            ((all + n / 2) / n) as u8
        }));
    }
}

fn grid(w: usize, h: usize) -> (usize, usize) {
    ((w / LEAST).clamp(1, MOST), (h / LEAST).clamp(1, MOST))
}

fn plain(px: &[u8]) -> u32 {
    px.iter().map(|v| *v as u32).sum()
}

pub fn of_yuv(px: &[u8], (w, h): (usize, usize)) -> Note {
    let (grid, all, half) = (grid(w, h), w * h, (w / 2, h / 2));
    let mut out = Vec::with_capacity(grid.0 * grid.1 * 3);
    fields::<1>(&mut out, &px[..all], (w, h), grid, plain);
    fields::<1>(&mut out, &px[all..all + half.0 * half.1], half, grid, plain);
    fields::<1>(&mut out, &px[all + half.0 * half.1..all + 2 * half.0 * half.1], half, grid, plain);
    Note(out)
}

pub fn of_rgba(px: &[u8], (w, h): (usize, usize)) -> Note {
    let grid = grid(w, h);
    let one = |k: usize| {
        let mut out = Vec::with_capacity(grid.0 * grid.1);
        fields::<4>(&mut out, px, (w, h), grid, |row| row.as_chunks::<4>().0.iter().map(|p| p[k] as u32).sum());
        out
    };
    let (r, g, b) = (one(0), one(1), one(2));
    let mix = |more: f32, [i, j, k]: [f32; 3]| r.iter().zip(&g).zip(&b).map(move |((r, g), b)| (more + (i * *r as f32 + j * *g as f32 + k * *b as f32) / 65536.0).round() as u8);
    Note(mix(16.0, [11966.0, 40254.0, 4064.0]).chain(mix(128.0, [-6596.0, -22189.0, 28785.0])).chain(mix(128.0, [28785.0, -26145.0, -2640.0])).collect())
}

pub fn apart(a: &Note, b: &Note) -> u8 {
    a.0.iter().zip(&b.0).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

fn flat(n: &Note) -> bool {
    let light = &n.0[..n.0.len() / 3];
    light.iter().max().zip(light.iter().min()).is_some_and(|(a, b)| a - b <= 2)
}

pub fn beside(piece: &Path) -> PathBuf {
    let mut name = piece.as_os_str().to_os_string();
    name.push(".seen");
    name.into()
}

pub fn keep(piece: &Path, note: &Note) {
    let half = piece.with_extension(format!("{}.part.seen", std::process::id()));
    if fs::write(&half, &note.0).and_then(|_| fs::rename(&half, beside(piece))).is_err() {
        let _ = fs::remove_file(&half);
    }
}

pub fn known(piece: &Path) -> Option<Note> {
    fs::read(beside(piece)).ok().map(Note)
}

#[derive(Default)]
pub struct Spoiled(pub Option<PathBuf>);

impl Drop for Spoiled {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = fs::remove_file(beside(p));
            let _ = fs::remove_file(p);
        }
    }
}

fn ffmpeg() -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-loglevel", "error"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    c
}

struct Packet {
    stream: usize,
    shown: f64,
    lasts: f64,
    size: usize,
    key: bool,
    sum: String,
}

#[derive(Default)]
struct List {
    size: Option<(usize, usize)>,
    streams: usize,
    packets: Vec<Packet>,
}

impl List {
    fn of(&self, stream: usize) -> impl Iterator<Item = &Packet> {
        self.packets.iter().filter(move |p| p.stream == stream)
    }

    fn end(&self, stream: usize) -> f64 {
        self.of(stream).map(|p| p.shown + p.lasts).fold(0.0, f64::max)
    }

    fn pictures(&self) -> Vec<&Packet> {
        let mut all: Vec<&Packet> = self.of(0).collect();
        all.sort_by(|a, b| a.shown.total_cmp(&b.shown));
        all
    }
}

fn list(text: &str) -> List {
    let mut out = List::default();
    let mut ticks: Vec<f64> = vec![];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("#tb ") {
            let unit = rest.split_once(": ").and_then(|(_, r)| r.split_once('/')).and_then(|(a, b)| Some(a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok()?));
            ticks.push(unit.unwrap_or(0.0));
        } else if let Some(rest) = line.strip_prefix("#dimensions 0: ") {
            out.size = rest.split_once('x').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
        } else if !line.starts_with('#') {
            let parts: Vec<&str> = line.split(',').map(str::trim).collect();
            if let [stream, _, shown, lasts, size, sum, ref more @ ..] = parts[..]
                && let (Ok(stream), Ok(shown), Ok(lasts), Ok(bytes)) = (stream.parse::<usize>(), shown.parse::<f64>(), lasts.parse::<f64>(), size.parse::<usize>())
            {
                let unit = ticks.get(stream).copied().unwrap_or(0.0);
                let key = more.iter().find_map(|m| m.strip_prefix("F=0x")).is_none_or(|f| u32::from_str_radix(f, 16).is_ok_and(|f| f & 1 == 1));
                out.packets.push(Packet { stream, shown: shown * unit, lasts: lasts * unit, size: bytes, key, sum: format!("{size} {sum}") });
            }
        }
    }
    out.streams = ticks.len();
    out
}

fn packets(file: &Path, mixed: Option<&Path>) -> Option<List> {
    let mut run = ffmpeg();
    run.arg("-i").arg(file);
    if let Some(s) = mixed {
        run.arg("-i").arg(s);
    }
    run.args(["-map", "0:v"]);
    if mixed.is_some() {
        run.args(["-map", "0:a?", "-map", "1:a"]);
    }
    let made = run.args(["-c", "copy", "-f", "framecrc", "pipe:1"]).output().ok()?;
    Some(if made.status.success() { list(&String::from_utf8_lossy(&made.stdout)) } else { List::default() })
}

fn raw<'a>(run: &'a mut Command, pick: &str, fps: usize) -> &'a mut Command {
    run.args(["-map", "0:v", "-vf", &format!("{pick}setpts=N/{fps}/TB"), "-r", &fps.to_string(), "-pix_fmt", "yuv420p", "-f", "rawvideo", "pipe:1"])
}

fn notes(run: &mut Command, size: (usize, usize)) -> Vec<Note> {
    let Ok(mut child) = run.spawn() else { return vec![] };
    let mut all = vec![];
    if let Some(mut pipe) = child.stdout.take() {
        let mut px = vec![0; size.0 * size.1 + 2 * (size.0 / 2) * (size.1 / 2)];
        while pipe.read_exact(&mut px).is_ok() {
            all.push(of_yuv(&px, size));
        }
    }
    let _ = child.wait();
    all
}

fn by_key(file: &Path, film: &Film) -> Vec<Note> {
    notes(raw(ffmpeg().args(["-skip_frame", "nokey", "-thread_type", "slice", "-i"]).arg(file), "", film.fps), film.size)
}

fn firsts(file: &Path, film: &Film, list: &List, early: Option<Vec<Note>>) -> Vec<(usize, Note)> {
    let fps = film.fps;
    let starts: Vec<usize> = (0..film.frames).step_by(fps).collect();
    let keys: Vec<usize> = list.pictures().iter().enumerate().filter(|(_, p)| p.key).map(|(n, _)| n).collect();
    let whole = starts.iter().all(|s| keys.binary_search(s).is_ok());
    let mp4 = file.extension().is_some_and(|e| e == "mp4");
    if whole && (!mp4 || keys.len() > starts.len() * 4) {
        let Ok(mut drop) = ffmpeg().arg("-i").arg(file).args(["-map", "0:v", "-c", "copy", "-bsf:v", &format!("noise=drop=mod(n\\,{fps})"), "-f", "matroska", "pipe:1"]).spawn() else { return vec![] };
        let Some(from) = drop.stdout.take() else { return vec![] };
        let all = notes(raw(ffmpeg().args(["-i", "pipe:0"]).stdin(Stdio::from(from)), "", fps), film.size);
        let _ = drop.wait();
        if all.len() == starts.len() {
            return starts.into_iter().zip(all).collect();
        }
    } else if whole {
        let all = early.unwrap_or_else(|| by_key(file, film));
        if all.len() == keys.len() {
            return keys.into_iter().zip(all).filter(|(n, _)| n % fps == 0).collect();
        }
    }
    let pick = format!("select=not(mod(n\\,{fps})),");
    starts.into_iter().zip(notes(raw(ffmpeg().arg("-i").arg(file), &pick, fps), film.size)).collect()
}

fn one(file: &Path, film: &Film, n: usize) -> Option<Note> {
    let from = format!("{:.4}", (n as f64 - 0.4).max(0.0) / film.fps as f64);
    notes(raw(ffmpeg().args(["-ss", &from, "-i"]).arg(file).args(["-frames:v", "1"]), "", film.fps), film.size).pop()
}

pub struct Film<'a> {
    pub size: (usize, usize),
    pub fps: usize,
    pub frames: usize,
    pub sound: Option<&'a Path>,
    pub same_sound: bool,
    pub pictures: bool,
}

#[derive(Debug, PartialEq)]
pub struct Fault {
    pub at: Option<f64>,
    pub what: String,
}

fn fault<T>(at: Option<f64>, what: impl Into<String>) -> Result<T, Fault> {
    Err(Fault { at, what: what.into() })
}

fn judge(list: &List, film: &Film) -> Result<Vec<String>, Fault> {
    let long = film.frames as f64 / film.fps as f64;
    let step = 1.0 / film.fps as f64;
    if let Some((w, h)) = list.size
        && (w, h) != film.size
    {
        return fault(None, format!("its pictures are {w}x{h}, and the film is {}x{}", film.size.0, film.size.1));
    }
    let pictures = list.pictures();
    let Some(first) = pictures.first().map(|p| p.shown) else { return fault(None, "it has no pictures that can be read") };
    let count = pictures.len();
    if count < film.frames {
        return fault(Some(count as f64 * step), format!("it has {count} pictures, and the film has {}", film.frames));
    }
    if count > film.frames {
        return fault(Some(long), format!("it has {count} pictures, and the film has {}", film.frames));
    }
    if let Some(n) = pictures.iter().enumerate().position(|(n, p)| (p.shown - first - n as f64 * step).abs() > step * 0.5) {
        return fault(Some(n as f64 * step), "from there on the pictures come at the wrong time");
    }
    let mut warnings = vec![];
    if film.sound.is_some() {
        if list.streams < 3 {
            return fault(None, "it has no sound, and the film has some");
        }
        let (here, mixed) = (list.end(1), list.end(2));
        if (here - mixed).abs() > 0.1 {
            return fault(Some(here.min(mixed)), format!("its sound ends at {here:.1} s, and the film's sound at {mixed:.1} s"));
        }
        if film.same_sound && list.of(1).map(|p| &p.sum).ne(list.of(2).map(|p| &p.sum)) {
            warnings.push("its sound is not the one that was mixed for the film, so hear it before you hand it over".into());
        }
    }
    Ok(warnings)
}

fn still(list: &List, film: &Film, key: &dyn Fn(usize) -> u64) -> Vec<(usize, usize)> {
    let most = (film.size.0 * film.size.1 / 2000).max(100);
    let pictures = list.pictures();
    let (mut found, mut n) = (vec![], 0);
    while n < pictures.len() {
        let many = pictures[n..].iter().take_while(|p| !p.key && p.size < most).count();
        if many * 2 >= film.fps {
            let before = key(n.saturating_sub(1));
            if let Some(moved) = (n..n + many).rev().find(|k| key(*k) != before) {
                found.push((many, n, moved));
            }
        }
        n += many.max(1);
    }
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().take(STILL).map(|(_, from, moved)| (from, moved)).collect()
}

pub struct Told {
    pub line: String,
    pub fault: Option<Option<f64>>,
    pub farthest: u8,
}

fn told(line: String) -> Told {
    Told { line, fault: None, farthest: 0 }
}

const NONE: &str = "Not tested: ffmpeg was not found";

fn wrong(fault: Fault, out: &str, farthest: u8) -> Told {
    FAULT.store(true, Ordering::Relaxed);
    let place = fault.at.map_or(String::new(), |t| format!(" at {t:.1} s"));
    Told { line: format!("FAULT{place} in {out}: {}. The file is there; do not hand it over. Run the same command again", fault.what), fault: Some(fault.at), farthest }
}

pub fn gif(file: &Path, out: &str, size: (usize, usize), seconds: f64) -> Told {
    let Some(list) = packets(file, None) else { return told(NONE.into()) };
    let long = list.end(0);
    let found = match list.size {
        None => Some("it can't be read".into()),
        Some((w, h)) if (w, h) != size => Some(format!("its pictures are {w}x{h}, and the film is {}x{}", size.0, size.1)),
        _ if (long - seconds).abs() > 0.2 => Some(format!("it is {long:.1} s long, and the film {seconds:.1} s")),
        _ => None,
    };
    match found {
        Some(what) => wrong(Fault { at: None, what }, out, 0),
        None => told("Tested: size and length of the .gif. Not tested: its pictures".into()),
    }
}

pub fn finished(file: &Path, out: &str, film: &Film, notes_of: &[Option<Note>], key: &dyn Fn(usize) -> u64, draw: &mut dyn FnMut(usize) -> Note) -> Told {
    let (list, early) = std::thread::scope(|s| {
        let early = (film.pictures && file.extension().is_some_and(|e| e == "mp4")).then(|| s.spawn(|| by_key(file, film)));
        (packets(file, film.sound), early.and_then(|e| e.join().ok()))
    });
    let Some(list) = list else { return told(NONE.into()) };
    let decoded = if film.pictures && list.size == Some(film.size) && list.of(0).count() == film.frames { firsts(file, film, &list, early) } else { vec![] };
    let mut warnings = match judge(&list, film) {
        Ok(w) => w,
        Err(f) => return wrong(f, out, 0),
    };
    let at = |n: usize| (n / film.fps) as f64;
    let (mut farthest, mut again, mut unsettled) = (0, 0, 0);
    let mut settle = |n: usize, seen: &Note, draw: &mut dyn FnMut(usize) -> Note| -> Option<bool> {
        if again == DRAWN_AGAIN {
            return None;
        }
        again += 1;
        Some(apart(seen, &draw(n)) > FAR)
    };
    for (n, seen) in &decoded {
        let note = notes_of.get(n / film.fps).and_then(|n| n.as_ref());
        let suspect = match note {
            Some(note) => {
                let far = apart(seen, note);
                farthest = farthest.max(far);
                far > FAR
            }
            None => flat(seen),
        };
        if suspect {
            match settle(*n, seen, draw) {
                Some(true) => return wrong(Fault { at: Some(at(*n)), what: "the picture there is not the one of the film".into() }, out, farthest),
                Some(false) => {}
                None => unsettled += 1,
            }
        }
    }
    if film.pictures {
        let stands = still(&list, film, key);
        let seen: Vec<Option<Note>> = std::thread::scope(|s| {
            let all: Vec<_> = stands.iter().map(|x| s.spawn(|| one(file, film, x.1))).collect();
            all.into_iter().map(|x| x.join().ok().flatten()).collect()
        });
        for ((from, moved), seen) in stands.into_iter().zip(seen) {
            if let Some(seen) = seen
                && settle(moved, &seen, draw) == Some(true)
            {
                return wrong(Fault { at: Some(from as f64 / film.fps as f64), what: "from there the picture stands still or is wrong, and the film goes on".into() }, out, farthest);
            }
        }
    }
    let seconds = film.frames.div_ceil(film.fps);
    let bare = if film.pictures { decoded.iter().filter(|d| notes_of.get(d.0 / film.fps).is_none_or(|n| n.is_none())).count() } else { 0 };
    if unsettled > 0 {
        warnings.push(format!("{unsettled} more seconds look unlike the film, so look at it"));
    }
    if film.pictures && decoded.len() < seconds {
        warnings.push("its pictures could not all be decoded and compared, so look at it".into());
    }
    let mut line = format!("Tested: {} pictures, {:.1} s{}", film.frames, film.frames as f64 / film.fps as f64, if film.sound.is_some() { ", with sound" } else { "" });
    line += if !film.pictures {
        ". Not tested: how the pictures look after --small packed them again"
    } else if bare == 0 && warnings.is_empty() {
        ", and the first picture of each second looks as drawn"
    } else {
        ""
    };
    if bare > 0 {
        line += &format!(". Not compared: {bare} second{} drawn on another machine", if bare == 1 { "" } else { "s" });
    }
    if !warnings.is_empty() {
        line = format!("warning test: {}. {line}", warnings.join("; "));
    }
    Told { line, fault: None, farthest }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_the_same_for_every_form_of_one_picture() {
        let size = (64, 48);
        let px: Vec<u8> = (0..size.0 * size.1).flat_map(|i| if i % size.0 < 32 { [200, 40, 90, 255] } else { [10, 180, 60, 255] }).collect();
        let far = apart(&of_rgba(&px, size), &of_yuv(&crate::render::yuv(&px, size.0, size.1), size));
        assert!(far <= 1, "{far}");
    }

    #[test]
    fn one_wrong_field_is_enough_and_colour_counts() {
        let (w, h) = (320, 320);
        let grey = vec![128u8; w * h * 3 / 2];
        let whole = of_yuv(&grey, (w, h));
        let mut light = grey.clone();
        (0..16).for_each(|y| light[(100 + y) * w + 60..(100 + y) * w + 76].fill(200));
        let mut tone = grey.clone();
        tone[w * h..w * h + 160 * 8].fill(150);
        assert_eq!(apart(&whole, &of_yuv(&grey, (w, h))), 0);
        assert!(flat(&whole) && !flat(&of_yuv(&light, (w, h))));
        assert!(apart(&whole, &of_yuv(&light, (w, h))) > FAR);
        assert!(apart(&whole, &of_yuv(&tone, (w, h))) > FAR);
    }

    fn packed(count: usize, step: f64) -> List {
        List { size: Some((320, 568)), streams: 1, packets: (0..count).map(|n| Packet { stream: 0, shown: n as f64 * step, lasts: step, size: 10, key: n % 4 == 0, sum: String::new() }).collect() }
    }

    fn film() -> Film<'static> {
        Film { size: (320, 568), fps: 4, frames: 12, sound: None, same_sound: true, pictures: true }
    }

    #[test]
    fn a_finished_file_is_judged_by_its_film() {
        let at = |count: usize, step: f64| judge(&packed(count, step), &film()).err().map(|f| f.at);
        assert_eq!(at(12, 0.25), None);
        assert_eq!(at(10, 0.25), Some(Some(2.5)));
        assert_eq!(at(13, 0.25), Some(Some(3.0)));
        assert_eq!(at(12, 0.2), Some(Some(0.75)));
        let mut small = packed(12, 0.25);
        small.size = Some((160, 284));
        assert!(judge(&small, &film()).is_err());
    }

    #[test]
    fn tiny_packets_are_only_asked_about_where_the_film_moves() {
        let list = packed(12, 0.25);
        assert_eq!(still(&list, &film(), &|_| 7), []);
        assert_eq!(still(&list, &film(), &|n| if n < 6 { n as u64 } else { 5 }), [(5, 7), (1, 3)]);
    }

    #[test]
    fn the_lines_of_ffmpeg_are_read() {
        let l = list("#tb 0: 1/90000\n#dimensions 0: 320x568\n0, -6000, 0, 3000, 900, 0x1a2b3c4d\n0, -3000, 3000, 3000, 12, 0x00000001, F=0x0\n");
        assert_eq!((l.size, l.streams, l.packets.len()), (Some((320, 568)), 1, 2));
        assert!(l.packets[0].key && !l.packets[1].key && l.packets[1].size == 12);
    }
}
