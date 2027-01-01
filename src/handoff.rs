use crate::{
    draw::{Canvas, GONE, MUTE, SHOW, closing, fingerprint, samples, shot},
    film::{Enter, Film, Kind},
    sound::{Cue, Deck, RATE, Source},
};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const ENDINGS: [&str; 3] = ["fcpxml", "otio", "xml"];
const LAYERS: usize = 8;
const BATCH: usize = 8;

pub fn is(out: &str) -> bool {
    Path::new(out).extension().is_some_and(|e| ENDINGS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

struct Clip {
    name: String,
    file: String,
    still: bool,
    role: Option<&'static str>,
    track: usize,
    start: i64,
    len: i64,
    gain: f64,
}

struct Line {
    name: String,
    w: u32,
    h: u32,
    fps: i64,
    total: i64,
    clips: Vec<Clip>,
    marks: Vec<(i64, String)>,
}

fn plain(s: &str, most: usize) -> String {
    let t: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let t = t.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    t.chars().take(most).collect::<String>().trim_end_matches('-').to_string()
}

fn over(under: &mut [u8], top: &[u8]) {
    for (u, t) in under.as_chunks_mut::<4>().0.iter_mut().zip(top.as_chunks::<4>().0) {
        let rest = 255 - t[3] as u32;
        for (u, t) in u.iter_mut().zip(t) {
            *u = (*t as u32 + (*u as u32 * rest + 127) / 255).min(255) as u8;
        }
    }
}

fn apart(a: &[u8], b: &[u8]) -> bool {
    let far = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).filter(|(a, b)| a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 12)).count();
    far * 500 > a.len() / 4
}

fn blank(px: &[u8]) -> bool {
    px.as_chunks::<4>().0.iter().all(|p| p[3] == 0)
}

struct Brush {
    open: f64,
}

impl Brush {
    fn key(&self, film: &Film, f: i64) -> (u64, usize) {
        let t = film.turned(f as f64 / film.fps as f64);
        let (x, y) = (shot(film, t), closing(film, t, self.open));
        let n = samples(&x, &y);
        (if n > 1 { fingerprint(&x.ops) ^ fingerprint(&y.ops).rotate_left(17) } else { fingerprint(&x.ops) }, n)
    }

    fn draw(&self, film: &Film, canvas: &mut Canvas, f: i64, n: usize) -> Vec<u8> {
        canvas.average(film, f as f64 / film.fps as f64, n, self.open)
    }

    fn one(&self, film: &Film, canvas: &mut Canvas, f: i64) -> Vec<u8> {
        let n = self.key(film, f).1;
        self.draw(film, canvas, f, n)
    }
}

struct Made {
    from: i64,
    len: i64,
    still: bool,
    file: String,
}

fn encoder(film: &Film, to: &Path) -> Result<std::process::Child, String> {
    Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-filter_threads", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", film.w, film.h), "-r", &film.fps.to_string(), "-i", "-"])
        .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv,setsar=1,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le", "-vendor", "apl0", "-threads", "3", "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709"])
        .arg(to)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| "ffmpeg was not found. A timeline needs it for its pictures".to_string())
}

fn picture(film: &Film, brush: &Brush, (a, b): (i64, i64), dir: &Path, name: &str) -> Result<Option<Made>, String> {
    let keys: Vec<(u64, usize)> = (a..b).into_par_iter().map(|f| brush.key(film, f)).collect();
    let mut runs: Vec<(i64, i64, usize)> = vec![];
    for (i, k) in keys.iter().enumerate() {
        match runs.last_mut() {
            Some(r) if keys[i - 1] == *k => r.1 += 1,
            _ => runs.push((a + i as i64, 1, k.1)),
        }
    }
    let key = |f: i64| keys[(f - a) as usize];
    let draw = |some: &[(i64, i64, usize)]| -> Vec<Vec<u8>> { some.par_iter().map_init(|| Canvas::new(film), |c, r| brush.draw(film, c, r.0, r.2)).collect() };
    let different: BTreeSet<(u64, usize)> = keys.iter().copied().collect();
    if different.len() <= 2 {
        let firsts: Vec<(i64, i64, usize)> = different.iter().filter_map(|k| runs.iter().find(|r| key(r.0) == *k).copied()).collect();
        let drawn: Vec<((u64, usize), Vec<u8>)> = firsts.iter().map(|r| key(r.0)).zip(draw(&firsts)).collect();
        let seen: Vec<&((u64, usize), Vec<u8>)> = drawn.iter().filter(|d| !blank(&d.1)).collect();
        if seen.is_empty() {
            return Ok(None);
        }
        let shown: Vec<&(i64, i64, usize)> = runs.iter().filter(|r| seen.iter().any(|s| s.0 == key(r.0))).collect();
        let (from, to) = (shown[0].0, shown[shown.len() - 1].0 + shown[shown.len() - 1].1);
        if seen.len() == 1 && shown.iter().map(|r| r.1).sum::<i64>() == to - from {
            let file = format!("{name}.png");
            let to_file = dir.join(&file);
            crate::film::free(&to_file)?;
            image::RgbaImage::from_raw(film.w as u32, film.h as u32, crate::render::straight(seen[0].1.clone())).ok_or("the picture could not be made")?.save(&to_file).map_err(|e| format!("can't write {}: {e}", to_file.display()))?;
            return Ok(Some(Made { from, len: to - from, still: true, file }));
        }
    }
    let file = format!("{name}.mov");
    let to_file = dir.join(&file);
    crate::film::free(&to_file)?;
    let stopped = || format!("ffmpeg could not write {}. Is the disk full?", to_file.display());
    let mut run: Option<std::process::Child> = None;
    let (mut from, mut len) = (a, 0i64);
    let mut held: Vec<(Vec<u8>, i64)> = vec![];
    for some in runs.chunks(BATCH) {
        for (r, px) in some.iter().zip(draw(some)) {
            let empty = blank(&px);
            if empty && run.is_none() {
                continue;
            }
            if run.is_none() {
                run = Some(encoder(film, &to_file)?);
                from = r.0;
            }
            let px = crate::render::straight(px);
            if empty {
                held.push((px, r.1));
                continue;
            }
            let pipe = run.as_mut().and_then(|r| r.stdin.as_mut()).ok_or_else(stopped)?;
            for (px, times) in held.drain(..).chain([(px, r.1)]) {
                for _ in 0..times {
                    pipe.write_all(&px).map_err(|_| stopped())?;
                    len += 1;
                }
            }
        }
    }
    let Some(mut run) = run else { return Ok(None) };
    drop(run.stdin.take());
    if !run.wait().map_err(|e| e.to_string())?.success() {
        return Err(stopped());
    }
    Ok(Some(Made { from, len, still: false, file }))
}

fn under(film: &Film, k: usize, i: usize) -> Vec<usize> {
    let mut all = vec![i];
    let mut at = 0;
    while at < all.len() {
        all.extend(film.scenes[k].nodes[all[at]].kids.iter().copied());
        at += 1;
    }
    all
}

fn only(film: &mut Film, k: usize, shown: &[usize], wrappers: &[usize]) {
    let mut sieve = vec![SHOW; film.scenes[k].nodes.len()];
    if !shown.contains(&0) {
        for i in film.scenes[k].nodes[0].kids.clone() {
            under(film, k, i).into_iter().for_each(|x| sieve[x] = GONE);
        }
        sieve[0] = MUTE;
        wrappers.iter().for_each(|x| sieve[*x] = MUTE);
        shown.iter().for_each(|i| under(film, k, *i).into_iter().for_each(|x| sieve[x] = SHOW));
    } else {
        film.scenes[k].nodes[0].kids.iter().for_each(|i| sieve[*i] = GONE);
    }
    film.scenes[k].sieve = sieve;
}

fn units(film: &mut Film, brush: &Brush, k: usize, times: &[i64]) -> (Vec<usize>, Vec<usize>) {
    let mut wrappers: Vec<usize> = vec![];
    let mut all: Vec<usize> = film.scenes[k].nodes[0].kids.clone();
    let mut canvas = Canvas::new(film);
    let mut at = 0;
    while at < all.len() {
        let i = all[at];
        let n = &film.scenes[k].nodes[i];
        let kids = n.kids.clone();
        if !matches!(n.kind, Kind::Box) || kids.is_empty() {
            at += 1;
            continue;
        }
        only(film, k, &[i], &wrappers);
        kids.iter().flat_map(|x| under(film, k, *x)).collect::<Vec<_>>().into_iter().for_each(|x| film.scenes[k].sieve[x] = GONE);
        if times.iter().all(|f| blank(&brush.one(film, &mut canvas, *f))) {
            wrappers.push(i);
            all.splice(at..=at, kids);
        } else {
            at += 1;
        }
    }
    film.scenes[k].sieve.clear();
    let order: Vec<Vec<(usize, usize)>> = times.iter().map(|f| shot(film, *f as f64 / film.fps as f64).facts.iter().enumerate().filter(|(_, x)| x.scene == k).map(|(o, x)| (x.node, o)).collect()).collect();
    let mut placed: Vec<(usize, usize)> = all.iter().enumerate().map(|(n, i)| {
        let inside = under(film, k, *i);
        let first = order.iter().rev().find_map(|facts| facts.iter().filter(|f| inside.contains(&f.0)).map(|f| f.1).min());
        (first.unwrap_or(n), *i)
    }).collect();
    placed.sort_by_key(|p| p.0);
    (placed.into_iter().map(|p| p.1).collect(), wrappers)
}

fn filmed(kind: &Kind) -> bool {
    matches!(kind, Kind::Clip(c) if c.spots.is_none())
}

fn kind(film: &Film, k: usize, group: &[usize]) -> &'static str {
    let all: Vec<&Kind> = group.iter().flat_map(|i| under(film, k, *i)).map(|i| &film.scenes[k].nodes[i].kind).collect();
    if all.iter().any(|k| filmed(k)) {
        "footage"
    } else if group.iter().all(|i| matches!(film.scenes[k].nodes[*i].kind, Kind::Text(_))) {
        "words"
    } else {
        "graphics"
    }
}

fn layers(film: &mut Film, brush: &Brush, k: usize, span: (i64, i64)) -> Result<(Vec<Vec<usize>>, Vec<usize>), String> {
    let (a, b) = span;
    let times: BTreeSet<i64> = (0..9).map(|i| a + (b - 1 - a) * i / 8).collect();
    let times: Vec<i64> = times.into_iter().collect();
    let (all, wrappers) = units(film, brush, k, &times);
    let mut groups: Vec<Vec<usize>> = vec![vec![0]];
    for (n, i) in all.iter().enumerate() {
        match groups.last_mut() {
            Some(g) if n >= LAYERS => g.push(*i),
            _ => groups.push(vec![*i]),
        }
    }
    let mut canvas = Canvas::new(film);
    for f in &times {
        film.scenes[k].sieve.clear();
        let whole = brush.one(film, &mut canvas, *f);
        let mut built = vec![0; whole.len()];
        for g in &groups {
            only(film, k, g, &wrappers);
            over(&mut built, &brush.one(film, &mut canvas, *f));
        }
        film.scenes[k].sieve.clear();
        if apart(&whole, &built) {
            return Err(format!("at {:.2} s the layers put on top of each other do not give the picture of the film (a blend, a glass, a shadow or a look that needs what lies under it)", *f as f64 / film.fps as f64));
        }
    }
    Ok((groups, wrappers))
}

fn frames(film: &Film, t: f64) -> i64 {
    (t * film.fps as f64 - 1e-6).ceil() as i64
}

fn pictures(film: &mut Film, dir: &Path, folder: &str, line: &mut Line, flat: &mut Vec<String>) -> Result<(), String> {
    let brush = Brush { open: film.widest() / film.fps as f64 };
    let grain = film.grain;
    let total = line.total;
    let end = frames(film, film.end()).min(total);
    let add = |film: &Film, line: &mut Line, span: (i64, i64), track: usize, file: String, name: String| -> Result<(), String> {
        if span.1 > span.0
            && let Some(m) = picture(film, &brush, span, dir, &file)?
        {
            line.clips.push(Clip { name, file: format!("{folder}/{}", m.file), still: m.still, role: None, track, start: m.from, len: m.len, gain: 1.0 });
        }
        Ok(())
    };
    for k in 0..film.scenes.len() {
        let (id, start, long, enter) = { let s = &film.scenes[k]; (s.id.clone(), s.start, s.over, s.enter) };
        let a = frames(film, start).min(end);
        let b = film.scenes.get(k + 1).map_or(end, |s| frames(film, s.start).min(end));
        if b <= a {
            continue;
        }
        line.marks.push((a, id.clone()));
        let label = format!("{:02}-{}", k + 1, plain(&id, 24));
        let mixed = if k > 0 && long > 0.0 && enter != Enter::Cut { frames(film, start + long).clamp(a, b) } else { a };
        crate::beat::now(format!("writing the layers of scene {id}"));
        add(film, line, (a, mixed), 0, format!("{label}-change"), format!("{id}: change of scene"))?;
        if mixed >= b {
            continue;
        }
        film.grain = 0.0;
        match layers(film, &brush, k, (mixed, b)) {
            Ok((groups, wrappers)) => {
                for (j, g) in groups.iter().enumerate() {
                    only(film, k, g, &wrappers);
                    let what = if j == 0 { "background" } else { kind(film, k, g) };
                    let title = if j == 0 { "background".to_string() } else { g.iter().map(|i| film.scenes[k].nodes[*i].title((mixed as f64 / film.fps as f64) - start).to_string()).collect::<Vec<_>>().join(", ") };
                    let title: String = title.chars().filter(|c| !c.is_control()).take(60).collect();
                    let made = add(film, line, (mixed, b), j, format!("{label}-{j}-{what}"), format!("{id}: {title}"));
                    film.scenes[k].sieve.clear();
                    made?;
                }
                film.grain = grain;
            }
            Err(why) => {
                film.grain = grain;
                flat.push(format!("scene {id} is one flat clip: {why}"));
                add(film, line, (mixed, b), 0, format!("{label}-flat"), id.clone())?;
            }
        }
    }
    add(film, line, (end, total), 0, "loop-back".into(), "way back to the start".into())
}

fn wav(path: &Path, data: &[[f32; 2]]) -> Result<(), String> {
    crate::film::free(path)?;
    let size = data.len() as u32 * 8;
    let rate = RATE as u32;
    let mut out = Vec::with_capacity(58 + size as usize);
    out.extend(b"RIFF");
    out.extend((50 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(18u32.to_le_bytes());
    out.extend([3u16, 2].iter().flat_map(|v| v.to_le_bytes()));
    out.extend([rate, rate * 8].iter().flat_map(|v| v.to_le_bytes()));
    out.extend([8u16, 32, 0].iter().flat_map(|v| v.to_le_bytes()));
    out.extend(b"fact");
    out.extend(4u32.to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(data.iter().flatten().flat_map(|v| v.to_le_bytes()));
    std::fs::write(path, out).map_err(|e| format!("can't write {}: {e}", path.display()))
}

fn called(film: &Film, c: &Cue) -> (&'static str, String) {
    let long = c.end.min(film.dur) - c.start >= (film.dur * 0.5).min(5.0);
    match &c.source {
        _ if c.speech => ("voice", String::new()),
        Source::File(p, _) => (if c.repeat || long { "music" } else { "effects" }, p.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string())),
        Source::Effect(e) => ("effects", e.clone()),
        Source::Made(r) => (if crate::matter::bed(r.act) { "ambience" } else { "effects" }, String::new()),
    }
}

fn sounds(film: &Film, dir: &Path, folder: &str, line: &mut Line, baked: bool) -> Result<usize, String> {
    let cues: Vec<Cue> = film.cues.iter().filter(|c| !c.absent() && c.volume > 0.0).cloned().collect();
    let lost = film.cues.iter().filter(|c| c.absent()).count();
    if cues.is_empty() {
        return Ok(lost);
    }
    crate::beat::now("writing each sound on its own");
    let mut held: Vec<(usize, Vec<[f32; 2]>)> = cues.iter().map(|_| (0, vec![])).collect();
    Deck::new(&cues, film.dur, 0).play(&|_, _, _| true, &mut |_, _, all| {
        for p in all {
            let (at, data) = &mut held[p.cue];
            if data.is_empty() {
                *at = p.at;
            }
            data.resize(p.at - *at, [0.0; 2]);
            data.extend(&p.data);
        }
        Ok(())
    })?;
    let mut mix = vec![[0f32; 2]; (film.dur * RATE).round() as usize];
    for (at, data) in &held {
        mix.iter_mut().skip(*at).zip(data).for_each(|(m, s)| *m = [m[0] + s[0], m[1] + s[1]]);
    }
    let mut meter = crate::gauge::Gauge::new(false);
    mix.chunks(4096).try_for_each(|c| meter.write_all(&c.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())).map_err(|e| e.to_string())?;
    let loud = meter.done().0;
    let master = if loud.is_finite() { 10f64.powf((-14.0 - loud).clamp(-30.0, 24.0) / 20.0) } else { 1.0 };
    let spf = RATE / line.fps as f64;
    let mut order: Vec<usize> = (0..cues.len()).filter(|n| !held[*n].1.is_empty()).collect();
    order.sort_by_key(|n| held[*n].0);
    let mut rows: Vec<(&'static str, i64)> = vec![];
    for (n, i) in order.into_iter().enumerate() {
        let (at, data) = std::mem::take(&mut held[i]);
        let c = &cues[i];
        let (role, stem) = called(film, c);
        let start = (at as f64 / spf + 1e-9).floor() as i64;
        let lead = (at as f64 - start as f64 * spf).round().max(0.0) as usize;
        let len = ((lead + data.len()) as f64 / spf - 1e-9).ceil() as i64;
        let wanted = c.volume * master;
        let gain = if baked { 1.0 } else { wanted.min(3.9) };
        let by = (wanted / gain / c.volume) as f32;
        let mut all = vec![[0f32; 2]; (len as f64 * spf).round() as usize];
        all.iter_mut().skip(lead).zip(&data).for_each(|(o, s)| *o = [s[0] * by, s[1] * by]);
        let name = [role.to_string(), plain(&stem, 24), format!("{:02}", n + 1)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
        wav(&dir.join(format!("{name}.wav")), &all)?;
        let track = match rows.iter().position(|r| r.0 == role && r.1 <= start) {
            Some(t) => t,
            None => {
                rows.push((role, 0));
                rows.len() - 1
            }
        };
        rows[track].1 = start + len;
        line.clips.push(Clip { file: format!("{folder}/{name}.wav"), name, still: false, role: Some(role), track, start, len, gain });
    }
    Ok(lost)
}

fn safe(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn base(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

fn rows(line: &Line, sound: bool) -> Vec<Vec<&Clip>> {
    let mut out: Vec<Vec<&Clip>> = vec![];
    for c in line.clips.iter().filter(|c| c.role.is_some() == sound) {
        if out.len() <= c.track {
            out.resize(c.track + 1, vec![]);
        }
        out[c.track].push(c);
    }
    out.retain_mut(|r| {
        r.sort_by_key(|c| c.start);
        !r.is_empty()
    });
    out
}

fn fcpxml(line: &Line) -> String {
    let fps = line.fps;
    let time = |f: i64| if f == 0 { "0s".to_string() } else { format!("{f}/{fps}s") };
    let (w, h) = (line.w, line.h);
    let mut res = format!("    <format id=\"r1\" frameDuration=\"1/{fps}s\" width=\"{w}\" height=\"{h}\" colorSpace=\"1-1-1 (Rec. 709)\"/>\n    <format id=\"r2\" name=\"FFVideoFormatRateUndefined\" width=\"{w}\" height=\"{h}\"/>\n");
    let mut body = String::new();
    let lanes: Vec<(i64, Vec<&Clip>)> = rows(line, false).into_iter().enumerate().map(|(i, r)| (i as i64 + 1, r)).chain(rows(line, true).into_iter().enumerate().map(|(i, r)| (-(i as i64) - 1, r))).collect();
    let mut n = 0;
    for (lane, row) in &lanes {
        for c in row {
            n += 1;
            let (id, name, src) = (format!("a{n}"), safe(&c.name), safe(&c.file));
            let about = match (c.role, c.still) {
                (Some(_), _) => format!("start=\"0s\" duration=\"{}\" hasAudio=\"1\" audioSources=\"1\" audioChannels=\"2\" audioRate=\"48000\"", time(c.len)),
                (None, true) => "start=\"0s\" duration=\"0s\" hasVideo=\"1\" format=\"r2\"".into(),
                (None, false) => format!("start=\"0s\" duration=\"{}\" hasVideo=\"1\" format=\"r1\"", time(c.len)),
            };
            res += &format!("    <asset id=\"{id}\" name=\"{}\" {about}>\n      <media-rep kind=\"original-media\" src=\"./{src}\"/>\n    </asset>\n", safe(base(&c.file)));
            let at = format!("ref=\"{id}\" lane=\"{lane}\" offset=\"{}\" name=\"{name}\" start=\"0s\" duration=\"{}\"", time(c.start), time(c.len));
            body += &match c.role {
                None if c.still => format!("            <video {at}/>\n"),
                None => format!("            <asset-clip {at} format=\"r1\" tcFormat=\"NDF\"/>\n"),
                Some(role) => {
                    let role = match role { "voice" => "dialogue", "music" => "music", _ => "effects" };
                    format!("            <asset-clip {at} audioRole=\"{role}\">\n              <adjust-volume amount=\"{:.2}dB\"/>\n            </asset-clip>\n", 20.0 * c.gain.max(1e-4).log10())
                }
            };
        }
    }
    for (f, name) in &line.marks {
        body += &format!("            <marker start=\"{}\" duration=\"1/{fps}s\" value=\"{}\"/>\n", time(*f), safe(name));
    }
    let name = safe(&line.name);
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.10\">\n  <resources>\n{res}  </resources>\n  <library>\n    <event name=\"{name}\">\n      <project name=\"{name}\">\n        <sequence format=\"r1\" duration=\"{total}\" tcStart=\"0s\" tcFormat=\"NDF\" audioLayout=\"stereo\" audioRate=\"48k\">\n          <spine>\n            <gap name=\"{name}\" offset=\"0s\" start=\"0s\" duration=\"{total}\">\n{body}            </gap>\n          </spine>\n        </sequence>\n      </project>\n    </event>\n  </library>\n</fcpxml>\n", total = time(line.total))
}

fn url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if text.starts_with('/') { "file://localhost" } else { "file://localhost/" });
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

fn xmeml(line: &Line, home: &Path) -> String {
    let rate = format!("<rate><timebase>{}</timebase><ntsc>FALSE</ntsc></rate>", line.fps);
    let size = format!("<samplecharacteristics>{rate}<width>{}</width><height>{}</height><anamorphic>FALSE</anamorphic><pixelaspectratio>square</pixelaspectratio><fielddominance>none</fielddominance></samplecharacteristics>", line.w, line.h);
    let heard = "<samplecharacteristics><depth>16</depth><samplerate>48000</samplerate></samplecharacteristics>";
    let mut n = 0;
    let file = |c: &Clip, n: usize| {
        let media = if c.role.is_some() { format!("<audio>{heard}<channelcount>2</channelcount></audio>") } else { format!("<video>{size}</video>") };
        format!("<file id=\"file-{n}\"><name>{}</name><pathurl>{}</pathurl>{rate}<duration>{}</duration><media>{media}</media></file>", safe(base(&c.file)), safe(&url(&home.join(&c.file))), c.len)
    };
    let item = |c: &Clip, id: &str, inside: &str| format!("          <clipitem id=\"{id}\"><name>{}</name><enabled>TRUE</enabled><duration>{len}</duration>{rate}<start>{}</start><end>{}</end><in>0</in><out>{len}</out>{inside}</clipitem>\n", safe(&c.name), c.start, c.start + c.len, len = c.len);
    let mut video = String::new();
    for row in rows(line, false) {
        video += "        <track>\n";
        for c in row {
            n += 1;
            let alpha = "<alphatype>straight</alphatype>";
            video += &item(c, &format!("clip-{n}"), &format!("{}{alpha}<compositemode>normal</compositemode>", file(c, n)));
        }
        video += "        </track>\n";
    }
    let mut audio = String::new();
    let mut across = 0;
    for row in rows(line, true) {
        let mut pair = [String::new(), String::new()];
        for (at, c) in row.into_iter().enumerate() {
            n += 1;
            let links: String = (1..=2).map(|side| format!("<link><linkclipref>clip-{n}-{side}</linkclipref><mediatype>audio</mediatype><trackindex>{}</trackindex><clipindex>{}</clipindex></link>", across + side, at + 1)).collect();
            let level = format!("<filter><effect><name>Audio Levels</name><effectid>audiolevels</effectid><effectcategory>audiolevels</effectcategory><effecttype>audiolevels</effecttype><mediatype>audio</mediatype><parameter><parameterid>level</parameterid><name>Level</name><valuemin>0</valuemin><valuemax>3.98109</valuemax><value>{:.5}</value></parameter></effect></filter>", c.gain);
            for (side, out) in pair.iter_mut().enumerate() {
                let source = if side == 0 { file(c, n) } else { format!("<file id=\"file-{n}\"/>") };
                *out += &item(c, &format!("clip-{n}-{}", side + 1), &format!("{source}<sourcetrack><mediatype>audio</mediatype><trackindex>{}</trackindex></sourcetrack>{level}{links}", side + 1));
            }
        }
        pair.iter().for_each(|p| audio += &format!("        <track>\n{p}        </track>\n"));
        across += 2;
    }
    let marks: String = line.marks.iter().map(|(f, name)| format!("    <marker><name>{}</name><in>{f}</in><out>-1</out></marker>\n", safe(name))).collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE xmeml>\n<xmeml version=\"4\">\n  <sequence id=\"sequence-1\">\n    <name>{}</name>\n    <duration>{}</duration>\n    {rate}\n    <media>\n      <video>\n        <format>{size}</format>\n{video}      </video>\n      <audio>\n        <format>{heard}</format>\n{audio}      </audio>\n    </media>\n{marks}  </sequence>\n</xmeml>\n", safe(&line.name), line.total)
}

fn otio(line: &Line) -> String {
    let time = |f: i64| json!({"OTIO_SCHEMA": "RationalTime.1", "value": f as f64, "rate": line.fps as f64});
    let range = |a: i64, len: i64| json!({"OTIO_SCHEMA": "TimeRange.1", "start_time": time(a), "duration": time(len)});
    let marks: Vec<Value> = line.marks.iter().map(|(f, name)| json!({"OTIO_SCHEMA": "Marker.2", "name": name, "color": "GREEN", "marked_range": range(*f, 1), "metadata": {}})).collect();
    let mut tracks = vec![];
    for (sound, kind, short) in [(false, "Video", "V"), (true, "Audio", "A")] {
        for (i, row) in rows(line, sound).into_iter().enumerate() {
            let mut children = vec![];
            let mut at = 0;
            for c in row {
                if c.start > at {
                    children.push(json!({"OTIO_SCHEMA": "Gap.1", "name": "", "source_range": range(0, c.start - at), "effects": [], "markers": [], "metadata": {}}));
                }
                children.push(json!({"OTIO_SCHEMA": "Clip.1", "name": c.name, "source_range": range(0, c.len), "effects": [], "markers": [], "metadata": {}, "media_reference": {"OTIO_SCHEMA": "ExternalReference.1", "name": base(&c.file), "target_url": c.file, "available_range": range(0, c.len), "metadata": {}}}));
                at = c.start + c.len;
            }
            tracks.push(json!({"OTIO_SCHEMA": "Track.1", "name": format!("{short}{}", i + 1), "kind": kind, "children": children, "source_range": null, "effects": [], "markers": [], "metadata": {}}));
        }
    }
    if let Some(first) = tracks.first_mut() {
        first["markers"] = json!(marks);
    }
    let all = json!({"OTIO_SCHEMA": "Timeline.1", "name": line.name, "global_start_time": time(0), "metadata": {"postyframes": {"width": line.w, "height": line.h}}, "tracks": {"OTIO_SCHEMA": "Stack.1", "name": "tracks", "children": tracks, "source_range": null, "effects": [], "markers": [], "metadata": {}}});
    format!("{all:#}\n")
}

pub fn write(film: &mut Film, file: &str, out: &str) -> Result<String, String> {
    let to = PathBuf::from(out);
    let end = to.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    let home = to.parent().filter(|p| !p.as_os_str().is_empty()).map_or(PathBuf::from("."), Path::to_path_buf);
    let stem = to.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string());
    let folder = format!("{}-media", Some(plain(&stem, 40)).filter(|s| !s.is_empty()).unwrap_or("film".into()));
    let dir = home.join(&folder);
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    crate::film::free(&to)?;
    let fps = film.fps as i64;
    let total = (film.dur * film.fps as f64).round() as i64;
    let name = Path::new(file).file_stem().map_or("film".into(), |s| s.to_string_lossy().to_string());
    let mut line = Line { name, w: film.w as u32, h: film.h as u32, fps, total, clips: vec![], marks: vec![] };
    let mut flat = vec![];
    crate::render::measure(film);
    pictures(film, &dir, &folder, &mut line, &mut flat)?;
    let lost = sounds(film, &dir, &folder, &mut line, end == "otio")?;
    let home = std::fs::canonicalize(&home).unwrap_or(home);
    let text = match end.as_str() {
        "fcpxml" => fcpxml(&line),
        "otio" => otio(&line),
        _ => xmeml(&line, &home),
    };
    std::fs::write(&to, text).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    let bytes: u64 = line.clips.iter().filter_map(|c| std::fs::metadata(home.join(&c.file)).ok()).map(|m| m.len()).sum();
    let heard = line.clips.iter().filter(|c| c.role.is_some()).count();
    let mut say = format!("{out}  timeline of {:.2} s, {}x{}, {fps} frames a second: {} scenes, {} picture clips on {} tracks, {heard} sound clips. Media in {} ({:.1} MB)\n", total as f64 / fps as f64, line.w, line.h, line.marks.len(), line.clips.len() - heard, rows(&line, false).len(), dir.display(), bytes as f64 / 1e6);
    say += "Not carried over:\n  words and graphics are pictures, their text and shapes can't be edited there\n  movements, camera and effects are part of the pictures, not keyframes\n";
    if film.scenes.iter().flat_map(|s| &s.nodes).any(|n| filmed(&n.kind)) {
        say += "  footage is drawn into its layer as the film shows it: your own files are not linked and have no spare frames\n";
    }
    if film.scenes.iter().skip(1).any(|s| s.over > 0.0 && s.enter != Enter::Cut) {
        say += "  changes of scene are pictures of both scenes, not transitions of the program\n";
    }
    if heard > 0 {
        say += "  the limiter at the end of the film's sound mix: fades and music ducking are in each sound file, its level is on the clip\n";
        if end == "otio" {
            say += "  .otio has no clip volume: the level is in the sound files themselves\n";
        }
    }
    if film.grain > 0.0 {
        say += "  film grain, in scenes that have layers\n";
    }
    if lost > 0 {
        say += &format!("  {lost} sounds that could not be made here\n");
    }
    flat.iter().for_each(|f| say += &format!("  {f}\n"));
    say += &match end.as_str() {
        "xml" => format!("This format keeps full paths. After moving the folder, point the program once to one file in {folder} and it finds the others\n"),
        _ => format!("Paths are relative: move {} and {folder} together\n", base(&out.replace('\\', "/"))),
    };
    Ok(say.trim_end().to_string())
}
