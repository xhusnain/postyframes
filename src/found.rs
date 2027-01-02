use crate::{brief, check::{self, Moment, Read}, draw::Canvas, film::{self, Film, Problem}, memo, render};
use rayon::prelude::*;
use std::path::Path;

pub struct Found {
    pub list: Vec<Problem>,
    pub extra: usize,
    pub close: Option<(f64, f64)>,
    pub quiet: Vec<Problem>,
    pub moments: Vec<Moment>,
    pub reads: Vec<Read>,
    pub covers: Vec<crate::over::Cover>,
    pub unread: Option<String>,
    pub fine: bool,
    pub took: f64,
    pub sheet: Option<(image::RgbaImage, f64)>,
    pub line: String,
    pub kept: Vec<String>,
    pub aside: Option<String>,
}

impl Found {
    pub fn told(&self) -> Vec<Problem> {
        let late = |p: &Problem| !crate::close::about(p, self.close);
        let mut seen = self.list[..self.extra].to_vec();
        seen.sort_by_key(late);
        let mut out = check::short(seen);
        out.extend_from_slice(&self.list[self.extra..]);
        out.sort_by_key(|p| (!p.error, !matches!(p.code, "broken" | "expect"), late(p)));
        out
    }
}

pub fn mark(film: &Film, t: f64) -> u64 {
    let look = crate::draw::fingerprint(&crate::draw::shot(film, t).ops);
    film::hash(format!("fill {} {look} {} {} {} {}", crate::clip::rough(), film.w, film.h, film.grain, film.clear).as_bytes())
}

pub fn fills(film: &Film, at: &[f64], old: Option<&Film>) -> Vec<f64> {
    at.par_iter()
        .map_init(|| None, |c: &mut Option<Canvas>, t| {
            if check::pictured(film, &crate::draw::shot(film, *t).facts) {
                return 1.0;
            }
            let key = mark(film, *t);
            if memo::get(key).is_none()
                && let Some(least) = old.and_then(|o| kept(film, o, *t)).filter(|v| *v >= ENOUGH) {
                return least;
            }
            memo::numbers(key, || {
                let c = c.get_or_insert_with(|| Canvas::new(film));
                let px = render::over_grey(c.measured(film, *t));
                crate::alive::keep(key, &px, film);
                crate::lull::keep(key, &px);
                image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).map_or(vec![1.0, 0.0, 0.0, 0.0], |i| crate::busy(&i))
            })[0]
        })
        .collect()
}

const ENOUGH: f64 = 0.4;

fn faint(film: &Film, t: f64) -> bool {
    let key = film::hash(format!("faint {}", mark(film, t)).as_bytes());
    memo::numbers(key, || {
        let px = render::over_grey(Canvas::new(film).measured(film, t));
        let light = |p: &[u8; 4]| (p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8;
        let mut many = [0usize; 256];
        px.as_chunks::<4>().0.iter().for_each(|p| many[light(p) as usize] += 1);
        let all = px.len() / 4;
        let mut seen = 0;
        let mid = many.iter().position(|n| { seen += n; seen * 2 >= all }).unwrap_or(0);
        let off = |by: usize| many.iter().enumerate().filter(|(v, _)| v.abs_diff(mid) >= by).map(|(_, n)| *n).sum::<usize>();
        vec![(off(10) * 100 >= all || off(48) * 10_000 >= all) as u8 as f64]
    })[0] > 0.0
}

fn kept(film: &Film, old: &Film, t: f64) -> Option<f64> {
    if (film.w, film.h, film.grain.to_string(), film.clear.to_string()) != (old.w, old.h, old.grain.to_string(), old.clear.to_string()) || t > old.dur {
        return None;
    }
    let cells = memo::get(mark(old, t)).filter(|c| c.len() == 4 && c[0] >= ENOUGH)?;
    let touched = crate::area::touched(&crate::draw::shot(old, t).ops, &crate::draw::shot(film, t).ops)?;
    Some(crate::area::least(&cells[1..], &touched, (film.w as f64, film.h as f64)))
}

pub fn find(film: &Film, file: &str, src: Option<&str>, wishes: &str, sheet: bool, old: Option<&Film>) -> Found {
    let start = std::time::Instant::now();
    let _small = crate::clip::Small::on();
    crate::clear::BARE.set(old.is_some());
    let whole = check::whole(film, !sheet);
    crate::clear::BARE.set(false);
    let passed = crate::clear::passed();
    let mut list = whole.list;
    list.extend(crate::clear::hanging(film));
    list.extend(crate::clear::clashing(film));
    list.extend(crate::behind::find(film));
    list.extend(crate::clear::beaded(film));
    list.extend(crate::clear::sheets(film));
    list.extend(crate::clear::flips(film));
    list.extend(crate::clear::misses(film));
    list.extend(crate::clear::grounded(film));
    let extra = list.len();
    let (kept, broken) = crate::expect::answers(film);
    list.extend(broken);
    let first = || film.scenes.first().map_or(String::new(), |s| s.id.clone());
    let (_, _, [closing, opening], worded) = crate::read(film);
    if !src.unwrap_or(wishes).contains("shape=\"text\"") {
        list.extend(crate::lull::wordless(film, &worded));
    }
    let speaks = film.cues.iter().any(|c| c.speech && c.start < 1.0) && film.scenes.first().is_some_and(|s| s.nodes.iter().any(|n| matches!(n.kind, crate::film::Kind::Clip(_)) && n.rect.area() > film.w as f64 * film.h as f64 * 0.5));
    if let Some((said, at, size)) = opening.filter(|l| film.dur >= 4.0 && l.2 < film.w.min(film.h) as f64 * if speaks { 0.055 } else { 0.12 }) {
        list.push(Problem { error: false, code: "small-open", text: format!("the opening words \"{}\" are {size:.0} px. Films whose first words are small are rated lower on the first second: about {:.0} px here, or as large as the width allows", said.chars().take(40).collect::<String>(), film.w.min(film.h) as f64 * 0.17), place: first(), time: Some((at, at)) });
    }
    if let Some((said, at, size)) = closing.filter(|l| film.dur >= 4.0 && l.2 < film.w.min(film.h) as f64 * 0.16) {
        let place = film.scenes.iter().rfind(|s| s.start <= at).map_or(String::new(), |s| s.id.clone());
        list.push(Problem { error: false, code: "small-close", text: format!("the closing words \"{}\" are {size:.0} px. They are the largest words of the close. In well rated films the close is large: about {:.0} px here, or as large as the width allows, on two lines if the name is long", said.chars().take(40).collect::<String>(), film.w.min(film.h) as f64 * 0.2), place, time: Some((at, at)) });
    }
    let (asked, aside) = crate::past::brief(film, Path::new(file));
    let mut aside: Vec<String> = aside.into_iter().chain(passed).collect();
    if let Some(src) = src.filter(|_| !asked.is_empty()) {
        let mine = crate::past::follows(film, Path::new(file), &asked);
        let (unnamed, told): (Vec<_>, Vec<_>) = brief::problems(film, &crate::note::strip(src), &asked, None).into_iter().partition(|p| p.code == brief::UNNAMED);
        list.extend(told.into_iter().map(|p| Problem { error: p.error && mine, ..p }));
        aside.extend(unnamed.into_iter().map(|p| p.text));
    }
    let aside = aside.into_iter().reduce(|a, b| format!("{a}\n{b}"));
    list.extend(crate::seam::problems(film));
    list.extend(crate::veil::problems(film, Path::new(file)));
    list.extend(crate::early::problems(film, src.unwrap_or(wishes)));
    list.extend(crate::meant::problems(film, wishes));
    list.extend(crate::zones::problems(film, if asked.is_empty() { vec![] } else { crate::past::apps(Path::new(file)) }));
    list.extend(crate::wish::problems(film, wishes));
    let away = film.notes.iter().any(|p| p.code == "voice-away");
    list.extend(crate::flicker::seen(film));
    if away {
        film::guessed(&mut list);
    }
    let took = start.elapsed().as_secs_f64() * 1000.0;
    let fine = !list.iter().any(|p| p.error);
    let paces = sheet && old.is_none() && !away && film.dur >= 3.0;
    crate::alive::remember(paces);
    let mut made = None;
    let mut quiet = vec![];
    if film.dur >= 3.0 {
        if fine || !sheet {
            let at: Vec<f64> = crate::render::moments(film).into_iter().map(|t| t.min(film.dur - 0.01)).collect();
            made = if sheet { crate::page(film, &at).ok() } else { None };
            let fill = made.as_ref().map_or_else(|| {
                let all = fills(film, &at, old);
                let mean = |all: &[f64]| all.iter().fold(0.0, |s, v| s + v / all.len().max(1) as f64);
                let least = mean(&all);
                if old.is_some() && least < ENOUGH { mean(&fills(film, &at, None)) } else { least }
            }, |m| m.1);
            if fill < 0.4 {
                let text = format!("only {:.0}% of the frame has something in it, averaged over the film. Films that fill half of the frame or more are rated clearly better. Make the main thing bigger, and put something in the empty parts", fill * 100.0);
                let p = Problem { error: false, code: "empty", text, place: first(), time: None };
                if fine { list.push(p) } else { quiet.push(p) }
            }
        }
        let at: Vec<f64> = (2..).map(|i| i as f64 * 0.25).take_while(|t| *t < film.end() - 0.2).collect();
        let fill = fills(film, &at, old);
        list.extend(crate::lull::dark(film, &at, |t| mark(film, t)));
        let seams: Vec<(f64, &str)> = film.scenes.iter().skip(1).flat_map(|s| [-0.1, 0.0, 0.1, 0.2, 0.3].map(|d| (s.start + d, s.id.as_str()))).filter(|x| x.0 > 0.3 && x.0 < film.end() - 0.2).collect();
        let bare = fills(film, &seams.iter().map(|s| s.0).collect::<Vec<_>>(), old);
        let mut told: Vec<&str> = vec![];
        for ((t, id), _) in seams.iter().zip(&bare).filter(|x| *x.1 < 0.02) {
            if !told.contains(id) && !faint(film, *t) {
                told.push(id);
                let text = format!("the frame is completely empty at {t:.1} s, where {id} begins. Have its main thing there from its first frame, or keep the picture before it until the next has arrived");
                list.push(Problem { error: !away, code: "blank", text, place: id.to_string(), time: Some((*t, *t)) });
            }
        }
        let mut spans: Vec<(f64, f64, f64)> = vec![];
        for (t, f) in at.iter().zip(&fill).filter(|x| *x.1 < 0.2) {
            match spans.last_mut() {
                Some(s) if t - s.1 < 0.3 => (s.1, s.2) = (*t, s.2.min(*f)),
                _ => spans.push((*t, *t, *f)),
            }
        }
        if let Some(low) = spans.iter().map(|s| s.2).reduce(f64::min) {
            let (low_at, high) = at.iter().zip(&fill).filter(|x| *x.1 < 0.2).fold((0.0, 0.0f64), |(t, h), (a, f)| (if *f <= low { *a } else { t }, h.max(*f)));
            let when = spans.iter().take(4).map(|s| if s.1 > s.0 { format!("{:.1}–{:.1} s", s.0, s.1 + 0.25) } else { format!("{:.1} s", s.0) }).collect::<Vec<_>>().join(", ");
            let share = |v: f64| format!("{:.0}%", v * 100.0);
            let used = if share(low) == share(high) { share(low) } else { format!("{} to {}, least at {low_at:.2} s,", share(low), share(high)) };
            let alone = crate::see::only_words(film, spans.iter().flat_map(|s| at.iter().filter(move |t| **t >= s.0 && **t <= s.1)).copied());
            let text = match alone {
                Some(said) => format!("only words are on screen at {when} ({said}), no drawing or thing: {used} of the frame is used. Keep the drawing until the next has arrived, or bring the next in earlier and bigger"),
                None => format!("the frame is almost empty at {when}: {used} of it has something in it. Keep the last thing on screen until the next has arrived, or bring the next in earlier and bigger"),
            };
            list.push(Problem { error: false, code: "sparse", text, place: film.scenes.iter().rfind(|s| s.start <= spans[0].0 + 0.01).map_or_else(first, |s| s.id.clone()), time: Some((spans[0].0, spans[spans.len() - 1].1)) });
        }
    }
    list.extend(crate::flow::melted(film));
    let pace = if paces { crate::alive::paced(film, mark) } else { None };
    let aside = aside.into_iter().chain(pace.as_ref().map(|p| p.0.clone())).reduce(|a, b| format!("{a}\n{b}"));
    let told = list.iter().any(|p| matches!(p.code, "still-start" | "slow-start"));
    list.extend(pace.into_iter().flat_map(|p| p.1).filter(|p| !(told && p.code == "frozen-start")));
    let (sounds, line) = crate::hear::problems(film, file);
    list.extend(sounds);
    Found { list, extra, close: whole.close, quiet, moments: whole.moments, reads: whole.reads, covers: whole.covers, unread: whole.unread, fine, took, sheet: made, line, kept, aside }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_concerns_the_close_comes_first_and_is_never_folded_away() {
        let one = |code: &'static str, a: f64, b: f64| Problem { error: false, code, text: format!("{a}"), place: "main".into(), time: Some((a, b)) };
        let list: Vec<Problem> = (0..5).map(|i| one("cut-3d", i as f64, i as f64 + 0.5)).chain([one("cut-3d", 8.0, 10.0), one("small-close", 7.5, 7.5), one("crowded", 0.0, 10.0)]).collect();
        let all = |close| Found { extra: 7, list: list.clone(), close, quiet: vec![], moments: vec![], reads: vec![], covers: vec![], unread: None, fine: true, took: 0.0, sheet: None, line: String::new(), kept: vec![], aside: None }.told();
        let told = all(Some((7.5, 10.0)));
        assert!(told[0].code == "small-close" && told[1].code == "cut-3d" && told[1].time == Some((8.0, 10.0)), "{:?}", told.iter().map(|p| (p.code, p.time)).collect::<Vec<_>>());
        assert!(told.iter().any(|p| p.text.contains("And 3 more like this")) && told.last().is_some_and(|p| p.code == "crowded"));
        assert!(all(None)[0].time == Some((0.0, 0.5)));
    }
}
