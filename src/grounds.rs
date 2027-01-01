use crate::{alive::{put, swap, tags, value}, film::{self, Film}, plot::num, track};
use std::path::Path;
use vello_cpu::kurbo::Rect;

const TURN: f64 = 0.8;
const SHORT: f64 = 1.2;
const SPAN: f64 = 2.0;
const STILL: f64 = 0.06;
const COMES: [&str; 9] = ["up", "zoom", "rise", "pop", "grow", "come", "drop", "fade", "in"];

type Rgb = [f64; 3];

fn rgb(hex: &str) -> Option<Rgb> {
    let hex = hex.trim().trim_start_matches('#').get(..6).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(|v| v as f64 / 255.0);
    Some([part(0)?, part(2)?, part(4)?])
}

fn written(c: Rgb) -> String {
    c.iter().fold("#".to_string(), |s, v| s + &format!("{:02x}", (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

fn bright(c: Rgb) -> f64 {
    let line = |v: f64| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * line(c[0]) + 0.7152 * line(c[1]) + 0.0722 * line(c[2])
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (bright(a), bright(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn apart(a: Rgb, b: Rgb) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max) * 255.0
}

fn lit(c: Rgb, by: f64) -> Rgb {
    let (top, low) = (c.iter().copied().fold(0.0, f64::max), c.iter().copied().fold(1.0, f64::min));
    let (light, wide) = ((top + low) / 2.0, top - low);
    let full = |l: f64| 1.0 - (2.0 * l - 1.0).abs();
    let rich = if full(light) > 0.001 { wide / full(light) } else { 0.0 };
    let to = (light + by).clamp(0.02, 0.96);
    let now = if by < 0.0 { rich.min(0.62) } else { rich } * full(to);
    c.map(|v| if wide > 0.001 { to + ((v - low) / wide - 0.5) * now } else { to })
}

fn shades(ground: Rgb, ink: Rgb, things: &[Rgb], calm: bool) -> Vec<Rgb> {
    let away = if bright(ink) < bright(ground) { 1.0 } else { -1.0 };
    let warm = ground[0] > ground[2] + 0.2 && ground[0] >= ground[1] && ground[1] > 0.35;
    let deep = bright(ground) < 0.09;
    let most = if calm { 0.12 } else { 0.16 };
    let shade = |way: f64| {
        (0..6).map(|i| most - i as f64 * 0.025).filter(|k| *k > 0.04 && !((warm || deep) && way < 0.0)).map(|k| lit(ground, k * way)).find(|c| contrast(*c, ink) >= 4.5 && apart(*c, ground) >= 20.0 && things.iter().all(|t| apart(*c, *t) >= 60.0))
    };
    [shade(away), shade(-away)].into_iter().flatten().collect()
}

struct Line {
    from: f64,
    to: f64,
    words: String,
}

fn names(words: &str, thing: &str) -> bool {
    let low = words.to_lowercase();
    let list: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    thing.split('-').filter(|n| n.len() > 2).any(|n| list.iter().any(|w| {
        let same = w.chars().zip(n.chars()).take_while(|(a, b)| a == b).count();
        let last = n.chars().last().unwrap_or(' ');
        same >= 4 || w.strip_prefix(n).is_some_and(|rest| ["", "s", "y"].contains(&rest) || rest == format!("{last}y") && (n.len() > 3 || last != 'r'))
    }))
}

fn lines(text: &str, film: &Film) -> Vec<Line> {
    let dur = film.scenes[0].dur;
    let mut out: Vec<Line> = vec![];
    for t in tags(text, "h1") {
        let tag = &text[t.0..t.1];
        if value(tag, "id") != Some(&format!("words{}", out.len() + 1)) {
            continue;
        }
        let to = value(tag, "until").and_then(|v| v.trim_end_matches('s').parse().ok()).unwrap_or(dur);
        let words = text[t.1..].split('<').next().unwrap_or("").to_string();
        out.push(Line { from: out.last().map_or(0.0, |l| l.to), to, words });
    }
    out
}

fn paint(text: &str, film: &Film, all: &[Line]) -> Option<String> {
    painted(text, film, all, None, false)
}

fn paint_back(text: &str, film: &Film, all: &[Line]) -> Option<String> {
    painted(text, film, all, None, true)
}

fn grown_back(text: &str, film: &Film, all: &[Line]) -> Option<String> {
    let mid = star(text, film)?.1.center();
    painted(text, film, all, Some((mid.x.round(), mid.y.round())), true)
}

fn grown(text: &str, film: &Film, all: &[Line]) -> Option<String> {
    let mid = star(text, film)?.1.center();
    painted(text, film, all, Some((mid.x.round(), mid.y.round())), false)
}

fn star(text: &str, film: &Film) -> Option<(String, Rect)> {
    let stage = tags(text, "svg").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("stage"))?;
    let close = stage.1 + text[stage.1..].find("</svg>")?;
    let mut own: Vec<(usize, usize)> = ["thing", "g"].iter().flat_map(|n| tags(text, n)).filter(|t| t.0 > stage.0 && t.1 < close && value(&text[t.0..t.1], "id").is_some()).collect();
    own.sort_unstable();
    own.iter().find_map(|t| {
        let id = value(&text[t.0..t.1], "id")?;
        let who = track::find(film, &format!("#{id}"), 0)?;
        let r = track::screen(film, who, SPAN.min(film.scenes[0].dur - 0.05))?;
        (track::life(film, who).goes.first().filter(|g| !g.open).map_or(0.0, |g| g.from) < 0.6).then(|| (id.to_string(), r))
    })
}

fn pulled(text: &str, film: &Film, _: &[Line]) -> Option<String> {
    let stage = tags(text, "svg").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("stage"))?;
    let close = stage.1 + text[stage.1..].find("</svg>")?;
    let inner = &text[stage.1..close];
    if inner.contains("<let") || ["thing", "g"].iter().flat_map(|n| tags(inner, n)).filter(|t| value(&inner[t.0..t.1], "id").is_some()).count() != 1 {
        return None;
    }
    let (id, r) = star(text, film)?;
    let at = ["thing", "g"].iter().flat_map(|n| tags(text, n)).find(|t| value(&text[t.0..t.1], "id") == Some(&id))?;
    let tag = &text[at.0..at.1];
    let style = value(tag, "style").unwrap_or("");
    let late = value(tag, "at").and_then(|v| v.trim().strip_suffix('s')?.parse::<f64>().ok());
    let calm: Vec<String> = style.split(';').filter_map(|d| d.trim().strip_prefix("animation:")).flat_map(|v| v.split(',')).map(str::trim).filter(|m| !COMES.contains(&m.split(' ').next().unwrap_or(""))).map(|m| {
        let time = |w: &str| w.strip_suffix('s').is_some_and(|v| v.parse::<f64>().is_ok());
        let mut parts: Vec<String> = m.split(' ').map(str::to_string).collect();
        let first = parts.iter().position(|w| time(w));
        if let (Some(late), Some(first)) = (late, first.filter(|_| parts.iter().filter(|w| time(w)).count() == 1)) {
            parts.insert(first + 1, format!("{}s", num(late)));
        }
        parts.join(" ")
    }).collect();
    let rest: Vec<&str> = style.split(';').map(str::trim).filter(|d| !d.is_empty() && !d.starts_with("animation:")).collect();
    let moves = if calm.is_empty() { String::new() } else { format!("animation: {}", calm.join(", ")) };
    let kept = std::iter::once(moves.as_str()).chain(rest).filter(|d| !d.is_empty()).collect::<Vec<_>>().join("; ");
    let mut plain = put(tag, "style", &kept);
    if late.is_some() {
        plain = plain.replacen(&format!(" at=\"{}\"", value(tag, "at")?), "", 1);
    }
    let css = text.split_once("#stage {")?.1.split_once('}')?.0;
    let place = |key: &str| css.split(';').find_map(|d| d.trim().strip_prefix(key)?.trim().strip_suffix("px")?.parse::<f64>().ok());
    let (left, top) = (place("left:")?, place("top:")?);
    let rest = ((film.h as f64 * 0.94 - r.y0) / r.height()).min(film.w as f64 * 0.88 / r.width()).clamp(1.0, 1.25);
    let more = ((film.h as f64 - r.y0) / (r.height() * 0.76)).min(film.w as f64 * 1.12 / r.width()).min(rest + 0.7) - rest;
    if more < 0.2 {
        return None;
    }
    let (x, y) = (r.center().x - left, r.y0 - top);
    let fine = |v: f64| num((v * 100.0).round() / 100.0);
    let shift = |v: f64| format!("{{{} - {}*near0}}", num((-v * (rest - 1.0)).round()), num((v * more).round()));
    let end = close - (text[..close].len() - text[..close].trim_end().len());
    let open = format!("\n      <let near0=\"1 - ramp(t, 0.1, 1.5)\"/>\n      <g transform=\"translate({} {}) scale({{{} + {}*near0}})\">", shift(x), shift(y), fine(rest), fine(more));
    let text = format!("{}{open}{}{plain}{}\n      </g>{}", &text[..stage.1], &text[stage.1..at.0], &text[at.1..end], &text[end..]);
    Some(text.replace(&format!("<expect what=\"#{id}\" stays=\"in frame\"/>"), &format!("<expect what=\"#{id}\" stays=\"in frame\" from=\"1.6s\"/>")))
}

fn painted(text: &str, film: &Film, all: &[Line], grows: Option<(f64, f64)>, back: bool) -> Option<String> {
    let style = text.split_once("film {")?.1.split_once('}')?.0;
    let read = |key: &str| style.split(';').find_map(|d| d.trim().strip_prefix(key)).and_then(rgb);
    let (ground, ink) = (read("background:")?, read("color:")?);
    let stage = tags(text, "svg").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("stage"))?;
    let things: Vec<Rgb> = tags(text, "thing").iter().filter_map(|t| value(&text[t.0..t.1], "colors")).filter_map(rgb).collect();
    let calm = ["feel=\"calm\"", "feel=\"premium\""].iter().any(|f| text.contains(f));
    let shades = shades(ground, ink, &things, calm);
    if shades.is_empty() {
        return None;
    }
    let (w, h) = (film.w as f64, film.h as f64);
    let first = *shades.last()?;
    let tones: Vec<Rgb> = if shades.len() > 1 { shades } else if grows.is_some() { vec![ground, shades[0]] } else { vec![shades[0], ground] };
    let far = w.hypot(h).ceil();
    let (x, y) = (w / 2.0, h / 2.0);
    let mut out = format!("    <svg id=\"grounds\" decorative viewBox=\"0 0 {w} {h}\" style=\"position: absolute; left: 0px; top: 0px; width: {w}px; height: {h}px\">\n");
    if let Some((x, y)) = grows {
        out += &format!("      <circle id=\"ground0\" cx=\"{x}\" cy=\"{y}\" r=\"{far}\" fill=\"{}\" style=\"animation: widen {SPAN}s linear both; transform-origin: {x}px {y}px\"/>\n", written(first));
    }
    for i in 1..all.len() {
        let fill = written(tones[(i - 1) % tones.len()]);
        out += &if i % 2 == 1 {
            format!("      <circle id=\"ground{i}\" cx=\"{x}\" cy=\"{y}\" r=\"{far}\" fill=\"{fill}\" at=\"#words{i} leaves\" style=\"animation: spread 0.9s soft both; transform-origin: {x}px {y}px\"/>\n")
        } else {
            format!("      <rect id=\"ground{i}\" x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{fill}\" at=\"#words{i} leaves\" style=\"animation: sweep 0.8s soft both\"/>\n")
        };
    }
    out += "    </svg>\n";
    let mut moves = "    @keyframes spread { from { transform: scale(0) } to { transform: scale(1) } }\n".to_string();
    if grows.is_some() {
        moves += &format!("    @keyframes widen {{ from {{ transform: scale({}) }} to {{ transform: scale(0.9) }} }}\n", num((w.min(h) * 0.36 / far * 100.0).round() / 100.0));
    }
    if all.len() > 2 {
        moves += &format!("    @keyframes sweep {{ from {{ transform: translateX({w}px) }} to {{ transform: translateX(0px) }} }}\n");
    }
    let last = if all.len() > 1 { tones[(all.len() - 2) % tones.len()] } else { first };
    let mut text = text.to_string();
    if let Some(close) = tags(&text, "scene").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("close")).filter(|_| back && apart(last, ground) >= 20.0) {
        moves += "    @keyframes shrink { from { transform: scale(1) } to { transform: scale(0) } }\n";
        let y = (h * 0.4).round();
        text.insert_str(close.1, &format!("\n    <svg decorative viewBox=\"0 0 {w} {h}\" style=\"position: absolute; left: 0px; top: 0px; width: {w}px; height: {h}px\">\n      <circle cx=\"{x}\" cy=\"{y}\" r=\"{far}\" fill=\"{}\" until=\"0.8s\" style=\"animation: shrink 0.8s ease-in-out both; transform-origin: {x}px {y}px\"/>\n    </svg>", written(last)));
    }
    let before = text[..stage.0].rfind('\n')? + 1;
    let text = format!("{}{out}{}", &text[..before], &text[before..]);
    Some(text.replacen("  </style>", &format!("{moves}  </style>"), 1))
}

fn frames(text: &str, film: &Film, all: &[Line]) -> Option<String> {
    if text.contains(" goes=\"") {
        return None;
    }
    let stage = tags(text, "svg").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("stage"))?;
    let close = stage.1 + text[stage.1..].find("</svg>")?;
    let floor = tags(text, "rect").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("floor"))?;
    let ground: f64 = value(&text[floor.0..floor.1], "y")?.parse().ok()?;
    let node = track::screen(film, track::find(film, "#floor", 0)?, 0.0)?;
    let top = node.y0 - ground;
    let dur = film.scenes[0].dur;
    let star = tags(text, "thing").iter().find(|t| t.0 > close).and_then(|t| value(&text[t.0..t.1], "name"));
    let lead = tags(text, "thing").iter().filter(|t| t.0 > stage.0 && t.1 < close).position(|t| value(&text[t.0..t.1], "name") == star);
    let cast: Vec<(f64, Rect, &str)> = tags(text, "thing").iter().filter(|t| t.0 > stage.0 && t.1 < close).filter_map(|t| {
        let who = track::find(film, &format!("#{}", value(&text[t.0..t.1], "id")?), 0)?;
        let comes = track::life(film, who).goes.first().filter(|g| !g.open).map_or(0.0, |g| g.from);
        Some((comes, track::screen(film, who, dur - 0.05)? - vello_cpu::kurbo::Vec2::new(0.0, top), value(&text[t.0..t.1], "name")?))
    }).collect();
    if cast.len() < 2 {
        return None;
    }
    let mut cast = cast;
    for t in tags(text, "person").iter().filter(|t| t.0 > stage.0 && t.1 < close) {
        let Some(id) = value(&text[t.0..t.1], "id") else { continue };
        if let Some(r) = track::find(film, &format!("#{id}"), 0).and_then(|who| track::screen(film, who, dur - 0.05)) {
            cast.push((0.0, r - vello_cpu::kurbo::Vec2::new(0.0, top), id));
        }
    }
    let (w, room) = (film.w as f64, ground * 0.86);
    let edge = w * 0.05;
    let clean = |whole: Rect, others: &[Rect]| {
        let most = (w * 0.84 / whole.width()).min(room / (ground - whole.y0).max(1.0)).clamp(1.0, 3.0);
        (0..8).map(|i| most - i as f64 * 0.12).filter(|k| *k >= 1.15).find_map(|size| {
            let (from, to) = (edge - size * whole.x0, w - edge - size * whole.x1);
            let middle = w / 2.0 - size * whole.center().x;
            let free = |x: f64| others.iter().all(|o| size * o.x1 + x <= 0.0 || size * o.x0 + x >= w || size * o.x0 + x >= 0.0 && size * o.x1 + x <= w);
            let mut tries: Vec<f64> = (0..=24).map(|k| from + (to - from) * k as f64 / 24.0).collect();
            tries.push(middle.clamp(from.min(to), to.max(from)));
            tries.sort_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()));
            tries.into_iter().find(|x| free(*x)).map(|x| (size, x, ground - size * ground))
        }).or_else(|| (most >= 1.6).then(|| (most, w / 2.0 - most * whole.center().x, ground - most * ground)))
    };
    let still = (1.0, 0.0, 0.0);
    let mut shots: Vec<(f64, f64, f64)> = vec![];
    let mut starts: Vec<f64> = vec![];
    for (i, l) in all.iter().enumerate() {
        let mut new: Vec<&(f64, Rect, &str)> = cast.iter().filter(|c| if i == 0 { c.0 < 0.6 } else { c.0 >= l.from - 0.2 && c.0 < l.from + 1.2 }).collect();
        if new.is_empty() {
            new.extend(cast.get(i).filter(|c| c.0 < l.from && c.0 > 0.6));
        }
        let said: Vec<&(f64, Rect, &str)> = cast.iter().filter(|c| c.0 < l.to - 0.8 && names(&l.words, c.2)).collect();
        if !said.is_empty() {
            new = said;
        }
        let first = new.iter().map(|c| c.0).fold(f64::MAX, f64::min);
        starts.push(if new.is_empty() { l.from } else { first.clamp(l.from, l.from + 1.2) });
        let late = |c: &(f64, Rect, &str)| c.0 >= l.to - 0.3;
        let Some(core) = new.iter().map(|c| c.1).reduce(|a, b| a.union(b)).filter(|_| i + 1 < all.len()) else {
            shots.push(still);
            continue;
        };
        let near = |r: &Rect| core.intersect(*r).area() > r.area().min(core.area()) * 0.2;
        let whole = cast.iter().map(|c| c.1).filter(|r| near(r)).fold(core, |a, b| a.union(b));
        let others: Vec<Rect> = cast.iter().filter(|c| !near(&c.1) && !late(c)).map(|c| c.1).collect();
        shots.push(clean(whole, &others).unwrap_or(still));
    }
    if let Some(c) = lead.and_then(|i| cast.get(i)).filter(|_| film.h >= film.w && all.last().is_some_and(|l| l.to - l.from > 1.8)) {
        shots.push(clean(c.1, &[]).unwrap_or((1.0, w / 2.0 - c.1.center().x, 0.0)));
        starts.push(dur - TURN);
    }
    let turns: Vec<usize> = (1..shots.len()).filter(|i| (shots[*i].0 - shots[i - 1].0).abs() > 0.02 || (shots[*i].1 - shots[i - 1].1).abs() > 8.0).collect();
    if turns.is_empty() {
        return None;
    }
    let sum = |pick: fn(&(f64, f64, f64)) -> f64, unit: f64| {
        let round = |v: f64| (v / unit).round() * unit;
        turns.iter().fold(num(round(pick(&shots[0]))), |s, i| {
            let by = round(pick(&shots[*i])) - round(pick(&shots[i - 1]));
            if by.abs() < unit / 2.0 { s } else { s + &format!(" {} {}*near{i}", if by < 0.0 { "-" } else { "+" }, num(by.abs())) }
        })
    };
    let lets: String = turns.iter().map(|i| format!(" near{i}=\"ramp(t, {}, {})\"", num(starts[*i]), num(starts[*i] + TURN))).collect();
    let open = format!("\n      <let{lets}/>\n      <g transform=\"translate({{{}}} {{{}}}) scale({{{}}})\">", sum(|s| s.1, 1.0), sum(|s| s.2, 1.0), sum(|s| s.0, 0.01));
    let tag = text[floor.0..floor.1].to_string();
    let wide = put(&put(&tag, "x", &num(-w * 4.0)), "width", &num(w * 9.0));
    let end = close - (text[..close].len() - text[..close].trim_end().len());
    let text = format!("{}\n      </g>{}", &text[..end], &text[end..]);
    let text = swap(&text, floor, &wide);
    Some(format!("{}{open}{}", &text[..stage.1], &text[stage.1..]))
}

fn wrong(text: &str, path: &Path) -> Option<Vec<(String, f64)>> {
    let (film, bad) = film::read(text, path).ok()?;
    if bad.iter().any(|p| p.error && p.code != "broken") {
        return None;
    }
    let mut all: Vec<(String, f64)> = crate::check::check(&film).into_iter().filter(|p| p.code != "broken").map(|p| (p.code.to_string(), p.time.map_or(0.0, |t| t.1 - t.0) + 0.3)).collect();
    let at: Vec<f64> = (2..).map(|i| i as f64 * 0.25).take_while(|t| *t < film.end() - 0.2).collect();
    let bare = crate::found::fills(&film, &at, None).iter().filter(|f| **f < 0.2).count();
    if bare > 0 {
        all.push(("sparse".into(), bare as f64 * 0.25));
    }
    Some(all)
}

fn warm(c: Rgb) -> Rgb {
    if c[0] >= c[1] { c } else { std::array::from_fn(|i| c[i] * 0.35 + [1.0, 0.82, 0.55][i] * 0.65) }
}

pub fn glow(hue: &str) -> String {
    rgb(hue).map_or(hue.to_string(), |c| written(warm(c)))
}

const PASS: f64 = 0.8;

fn placed(text: &str, film: &Film, all: &[Line], name: &str, way: &[(f64, &str)]) -> Option<String> {
    let stage = tags(text, "svg").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("stage"))?;
    let floor = tags(text, "rect").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("floor"))?;
    let (w, h) = (film.w as f64, film.h as f64);
    let line = track::screen(film, track::find(film, "#floor", 0)?, 0.0)?.y0 / h;
    let words = (1..=all.len()).filter_map(|i| track::screen(film, track::find(film, &format!("#words{i}"), 0)?, all[i - 1].to - 0.1)).map(|r| r.y1).fold(0.0, f64::max) / h;
    let words = if words > line + 0.06 { 0.03 } else { words };
    let (clear, line) = (((words + 0.055) * 100.0).round() / 100.0, ((line - 0.03) * 100.0).round() / 100.0);
    if line > 0.95 || line < clear + 0.2 {
        return None;
    }
    let ground = text.split("film { background: ").nth(1)?.split(';').next()?.trim().to_string();
    let thing = tags(text, "thing").into_iter().find_map(|t| value(&text[t.0..t.1], "colors"))?;
    let mut hues: Vec<&str> = thing.split_whitespace().take(2).filter(|c| rgb(c).is_some()).collect();
    let heat = |c: &str| rgb(c).map_or(0.0, |c| c[0] + 0.7 * c[1] - 0.5 * c[2]);
    hues.sort_by(|a, b| heat(b).total_cmp(&heat(a)));
    let light = warm(rgb(hues[0])?);
    let hues = format!("{} {}", written(light), hues.join(" "));
    let soft = w.min(h) / 100.0;
    let full = format!("position: absolute; left: 0px; top: 0px; width: {w}px; height: {h}px");
    let lit = |name: &str| crate::flats::ALL.iter().any(|a| a.0 == name && a.2.contains("lights="));
    let other = text.split("--accent: ").nth(1).and_then(|a| rgb(a.split([';', ' ', '}']).next()?)).unwrap_or(light);
    let own = |i: usize| rgb(&ground).filter(|_| i > 1).map_or(ground.clone(), |g| written(std::array::from_fn(|k| g[k] + (if i == 2 { light[k] } else { other[k] } - g[k]) * if i == 2 { 0.12 } else { 0.34 })));
    let set = |name: &str, seed: usize, lights: String| format!("<set name=\"{name}\" colors=\"{} {hues}\" clear=\"{}\" floor=\"{}\"{}{}/>", own(seed), num(clear), num(line), if seed > 1 { format!(" seed=\"{seed}\"") } else { String::new() }, if lit(name) { format!(" lights=\"{lights}\"") } else { String::new() });
    let dur = film.scenes[0].dur;
    let long = (dur * 0.24).max(1.5);
    let mut stops: Vec<(f64, &str)> = vec![(0.0, way.first().map_or(name, |p| p.1))];
    for (i, (part, name)) in way.iter().enumerate().skip(1) {
        let rest = (way.len() - i) as f64;
        let own = (part * dur).max(stops[i - 1].0 + long).min(dur - rest * long);
        let near = all.iter().map(|l| l.from).filter(|f| (f - own).abs() < 0.5).min_by(|a, b| (a - own).abs().total_cmp(&(b - own).abs())).unwrap_or(own);
        stops.push(((near * 10.0).round() / 10.0, name));
    }
    if stops.windows(2).any(|p| p[1].0 - p[0].0 < 1.0) {
        stops.truncate(1);
    }
    let last = stops[stops.len() - 1].1;
    let mut out = text.to_string();
    let close = tags(text, "scene").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("close"))?;
    out.insert_str(close.1, &format!("\n    <svg decorative viewBox=\"0 0 {w} {h}\" style=\"{full}\">\n      {}\n      <rect width=\"{w}\" height=\"{h}\" fill=\"{ground}\" opacity=\"{{0.82*ramp(t, 0, 0.7)}}\"/>\n    </svg>", set(last, stops.len(), "1".into())));
    out.replace_range(floor.0..floor.1, &put(&text[floor.0..floor.1], "opacity", "0"));
    for t in tags(&out, "thing").into_iter().rev().filter(|t| t.0 > stage.0 && t.0 < close.0) {
        out.replace_range(t.0..t.1, &put(&out[t.0..t.1], "shadow", &format!("0 {} {} #0006", num((soft * 1.2).round()), num((soft * 3.0).round()))));
    }
    let before = out[..stage.0].rfind('\n')? + 1;
    let mut places = String::new();
    for (i, (from, name)) in stops.iter().enumerate() {
        let until = stops.get(i + 1).map_or(dur, |n| n.0 + PASS);
        let drawn = set(name, i + 1, format!("{{ramp(t, {}, {})}}", num(*from), num(((from + (until - from) * 0.8) * 10.0).round() / 10.0)));
        let drawn = if stops[..i].iter().any(|s| s.1 == *name) { format!("<g transform=\"translate({w} 0) scale(-1 1)\">{drawn}</g>") } else { drawn };
        places += &if i == 0 { format!("        {drawn}\n") } else {
            format!("        <clipPath id=\"door{i}\"><rect x=\"{{{w}*(1 - pass{i})}}\" y=\"0\" width=\"{w}\" height=\"{h}\"/></clipPath>\n        <g clip-path=\"url(#door{i})\"><g transform=\"translate({{{}*(1 - pass{i})}} 0)\">{drawn}</g></g>\n", num(w * 0.4))
        };
    }
    let passes: String = stops.iter().enumerate().skip(1).map(|(i, s)| format!(" pass{i}=\"ramp(t, {}, {})\"", num(s.0), num(s.0 + PASS))).collect();
    out.insert_str(before, &format!("    <svg id=\"place\" decorative viewBox=\"0 0 {w} {h}\" style=\"{full}\">\n      <let near=\"1.16 - 0.16*ramp(t, 0, 2.4)\"{passes}/>\n      <g transform=\"translate({{-{}*(near - 1)}} {{-{}*(near - 1)}}) scale({{near}})\">\n{places}      </g>\n    </svg>\n", num(w / 2.0), num((if name == "shelf" { clear } else { line } * h).round())));
    Some(out)
}

pub fn lay(text: String, path: &Path, place: Option<&str>, way: &[(f64, &str)]) -> (String, String) {
    let ready = |text: &str| film::read(text, path).ok().filter(|r| r.1.iter().all(|p| !p.error || p.code == "broken")).map(|r| r.0);
    if text.contains("<world") || !text.contains("id=\"stage\"") {
        return (text, String::new());
    }
    let Some(film) = ready(&text) else { return (text, String::new()) };
    let all = lines(&text, &film);
    if all.is_empty() || all.iter().any(|l| l.to - l.from < SHORT) {
        return (text, String::new());
    }
    let Some(mut had) = wrong(&text, path) else { return (text, String::new()) };
    let mut text = text;
    let mut said = String::new();
    for way in [way, &[]] {
        let Some((name, new)) = place.or(way.first().map(|p| p.1)).and_then(|n| Some((n, placed(&text, &film, &all, n, way)?))) else { break };
        let Some(now) = wrong(&new, path).filter(|now| now.iter().all(|c| had.iter().any(|h| h.0 == c.0))) else { continue };
        let moves = new.contains(" pass1=\"");
        (text, had) = (new, now);
        said += &if moves {
            "It plays in the places of the brief, one after another: each <set> in <svg id=\"place\"> slides in at its pass1, pass2 time. Change the time there, or name= and seed= for another place. The upper part stays calm for the words.\n".to_string()
        } else {
            format!("It plays in a place: <set name=\"{name}\"> in <svg id=\"place\">, in the colours of the brief, with the upper part calm for the words. The camera settles in the first 2.4 s (near). seed=\"2\" lays it out differently, `postyframes sets flat` shows the others.\n")
        };
        break;
    }
    type Make = fn(&str, &Film, &[Line]) -> Option<String>;
    let close: (Make, &str) = (frames, "Each line brings its own thing close, the last one shows them all: near1, near2 in <svg id=\"stage\"> are the times.\n");
    const SHADES: &str = "Each line has its own ground, a shade of the first colour: <svg id=\"grounds\">. The close comes back to the colour of the brief.\n";
    const GROWS: &str = "Each line has its own ground, a shade of the first colour: <svg id=\"grounds\">. The first one grows from behind the drawing. The close comes back to the colour of the brief.\n";
    let shades: [(Make, &str); 2] = [(paint_back, SHADES), (paint, SHADES)];
    let grows: [(Make, &str); 2] = [(grown_back, GROWS), (grown, GROWS)];
    let pull: (Make, &str) = (pulled, "The film opens close on the drawing and moves back: near0 in <svg id=\"stage\"> is the time.\n");
    let mut tries = vec![close];
    if crate::alive::early(&film) < STILL {
        tries = vec![pull, close];
        tries.extend(grows);
    }
    tries.extend(shades);
    if all.len() < 2 {
        tries.retain(|t| t.1.contains("near0") || t.1.contains("grows"));
    }
    for (make, words) in tries {
        if text.contains("id=\"grounds\"") {
            break;
        }
        if text.contains("id=\"place\"") && words.contains("grounds") {
            continue;
        }
        let Some(new) = make(&text, &film, &all) else { continue };
        let Some(now) = wrong(&new, path) else { continue };
        let long = |list: &[(String, f64)], c: &str| list.iter().filter(|x| x.0 == c).map(|x| x.1).sum::<f64>();
        if now.iter().all(|c| had.iter().any(|h| h.0 == c.0) && long(&now, &c.0) <= long(&had, &c.0) + 0.4) {
            (text, had) = (new, now);
            said += words;
        }
    }
    (text, said)
}

pub fn hand_over(text: String, path: &Path) -> String {
    let Some(new) = held(&text) else { return text };
    let (Some(had), Some(now)) = (wrong(&text, path), wrong(&new, path)) else { return text };
    if now.iter().all(|c| had.iter().any(|h| h.0 == c.0)) { new } else { text }
}

fn held(text: &str) -> Option<String> {
    let close = tags(text, "scene").into_iter().find(|t| value(&text[t.0..t.1], "id") == Some("close") && value(&text[t.0..t.1], "enter") == Some("cut"))?;
    let ending = close.1 + text[close.1..].find("    <ending ").filter(|n| text[close.1 + n..].contains("join=\"#"))?;
    let last = tags(text, "h1").into_iter().rfind(|t| t.0 < close.0 && value(&text[t.0..t.1], "class") == Some("word"))?;
    if value(&text[last.0..last.1], "until").is_some() {
        return None;
    }
    let words = text[last.1..].split("</h1>").next()?;
    Some(format!("{}    <h1 class=\"word\" fit=\"{}\" until=\"0.36s\">{words}</h1>\n{}", &text[..ending], value(&text[last.0..last.1], "fit").unwrap_or("3"), &text[ending..]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_names_a_thing_by_its_stem_and_not_by_chance() {
        for (words, thing) in [("Sunny", "sun"), ("Cloudy", "cloud"), ("Rainy days", "raindrop"), ("Two cups", "cup"), ("Pour the coffee", "coffee-cup")] {
            assert!(super::names(words, thing), "{words} {thing}");
        }
        for (words, thing) in [("Card paid", "car"), ("Carry on", "car"), ("Today", "sun"), ("of your body is water", "flag"), ("", "sun")] {
            assert!(!super::names(words, thing), "{words} {thing}");
        }
    }
}
