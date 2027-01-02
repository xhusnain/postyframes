use crate::{
    clear::{PACE, moment},
    draw::{Fact, shot},
    film::{Film, Kind, Text},
    style::{Color, Fill},
    world::keep::Laid,
};
use rayon::prelude::*;
use std::path::Path;
use vello_cpu::kurbo::Rect;

const NAMED: f32 = 0.05;
const ACROSS: f64 = 0.4;
const DOWN: f64 = 0.22;
const WIDEST: f64 = 0.8;
const SIZES: [f64; 4] = [1.0, 0.9, 0.8, 0.7];

struct Moment {
    k: usize,
    facts: Vec<Fact>,
}

pub struct Card {
    from: usize,
    to: usize,
    line: String,
    told: String,
}

impl Card {
    pub fn put(&self, src: &str) -> String {
        format!("{}{}{}", &src[..self.from], self.line, &src[self.to..])
    }

    pub fn text(&self, src: &str) -> String {
        format!("put a card behind them, write the tag in line {} as {}. {}", src[..self.from].matches('\n').count() + 1, self.line, self.told)
    }
}

fn moments(film: &Film, i: usize, node: usize) -> Vec<Moment> {
    (0..(film.reads(&film.scenes[i]) / PACE).ceil() as usize).filter_map(|k| {
        let facts = shot(film, moment(film, i, k)).facts;
        let shown = facts.iter().any(|f| f.scene == i && f.node == node && f.opacity > 0.3 && !f.ink.is_empty());
        shown.then_some(Moment { k, facts })
    }).collect()
}

fn own(facts: &[Fact], i: usize, node: usize) -> Option<&Fact> {
    facts.iter().find(|f| f.scene == i && f.node == node)
}

fn around(rects: &[Rect]) -> Option<Rect> {
    rects.iter().copied().reduce(|a, b| a.union(b))
}

fn meets(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

fn ratio(words: Color, back: Color) -> f64 {
    let (ink, back) = (words.components, back.components);
    let a = ink[3] as f64;
    let light = |c: [f64; 3]| crate::check::luminance(c);
    let x = light([0, 1, 2].map(|i| ink[i] as f64 * a + back[i] as f64 * (1.0 - a)));
    let y = light([0, 1, 2].map(|i| back[i] as f64));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn ground(film: &Film, i: usize, node: usize, before: &str, words: &[Color], need: f64) -> Option<String> {
    let s = &film.scenes[i];
    let style = &s.nodes[node].style;
    let named = style.vars.get("--card").and_then(|v| crate::style::color(v.trim()).ok());
    let shadow = style.casts.first().map(|c| c.1).filter(|c| c.components[3] > 0.9);
    let world = before.rfind("<world").and_then(|a| crate::things::value(&before[a..], "background")).and_then(|v| v.split_whitespace().find_map(|w| crate::style::color(w).ok()));
    let behind = s.nodes[0].style.fills.iter().find_map(|f| if let Fill::Solid(c) = f { Some(*c) } else { None });
    let mixed = |c: Color, to: f32, part: f32| {
        let m = |i: usize| c.components[i] * part + to * (1.0 - part);
        Color::new([m(0), m(1), m(2), 1.0])
    };
    let own = world.or(behind).unwrap_or(Color::from_rgb8(30, 30, 30));
    [named, shadow, world, behind, Some(mixed(own, 0.0, 0.2)), Some(mixed(own, 1.0, 0.12))].into_iter().flatten().map(|c| {
        let c = c.to_rgba8();
        Color::from_rgb8(c.r, c.g, c.b)
    }).find(|c| words.iter().all(|w| ratio(*w, *c) >= need)).map(|c| {
        let c = c.to_rgba8();
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    })
}

fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in text.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    let out = [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&apos;", "'"), ("&amp;", "&")].iter().fold(out, |o, (a, b)| o.replace(a, b));
    out.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase()
}

fn closing(src: &str, from: usize) -> Option<usize> {
    let mut quote = None;
    for (k, c) in src[from..].char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(from + k),
            _ => {}
        }
    }
    None
}

fn called(tag: &str, label: &str) -> bool {
    let name: String = label.chars().skip(1).take_while(|c| !c.is_whitespace() && !matches!(c, '.' | '#' | '"')).collect();
    let has = |key: &str| crate::things::value(tag, key).is_some_and(|v| v.split_whitespace().any(|w| w == name));
    match label.chars().next() {
        Some('#') => has("id"),
        Some('.') => has("class"),
        _ => tag[1..].starts_with(label.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("")),
    }
}

fn openings(src: &str, label: &str, words: &str) -> Vec<(usize, usize)> {
    let want = plain(words);
    let mut out: Vec<(usize, usize)> = vec![];
    let mut past = 0;
    for (a, _) in src.match_indices('<') {
        let tag: String = src[a + 1..].chars().take_while(char::is_ascii_alphanumeric).collect();
        if a < past || tag.is_empty() || ["film", "scene", "world", "style", "script"].contains(&tag.as_str()) {
            continue;
        }
        let Some(b) = closing(src, a) else { continue };
        let Some(end) = src[b..].find(&format!("</{tag}>")) else { continue };
        if called(&src[a..=b], label) && plain(&src[b + 1..b + end]) == want {
            out.push((a, b + 1));
            past = b + end;
        }
    }
    out
}

fn opening(film: &Film, src: &str, (i, node): (usize, usize)) -> Option<(usize, usize)> {
    let own = &film.scenes[i].nodes[node];
    let Kind::Text(x) = &own.kind else { return None };
    let want = plain(&x.words);
    let same: Vec<(usize, usize)> = film.scenes.iter().enumerate().flat_map(|(k, s)| s.nodes.iter().enumerate().map(move |(m, n)| (k, m, n))).filter(|(_, _, n)| n.label == own.label && matches!(&n.kind, Kind::Text(t) if plain(&t.words) == want)).map(|n| (n.0, n.1)).collect();
    let found = openings(src, &own.label, &x.words);
    (found.len() == same.len()).then(|| same.iter().position(|n| *n == (i, node)).map(|k| found[k])).flatten()
}

fn without(tag: &str, key: &str) -> String {
    let Some(a) = tag.find(&format!(" {key}=")) else { return tag.to_string() };
    let from = a + key.len() + 2;
    let Some(quote) = tag[from..].chars().next().filter(|c| matches!(c, '"' | '\'')) else { return tag.to_string() };
    let Some(b) = tag[from + 1..].find(quote) else { return tag.to_string() };
    format!("{}{}", &tag[..a], &tag[from + b + 2..])
}

fn styled(tag: &str, css: &str) -> String {
    for (start, quote) in [(" style=\"", '"'), (" style='", '\'')] {
        if let Some(a) = tag.find(start) {
            let from = a + start.len();
            if let Some(len) = tag[from..].find(quote) {
                let old = tag[from..from + len].trim().trim_end_matches(';');
                let join = if old.is_empty() { String::new() } else { format!("{old}; ") };
                return format!("{}{join}{css}{}", &tag[..from], &tag[from + len..]);
            }
        }
    }
    let end = if tag.ends_with("/>") { 2 } else { 1 };
    format!("{} style=\"{css}\"{}", &tag[..tag.len() - end], &tag[tag.len() - end..])
}

fn steady(x: &Text) -> bool {
    !x.split && x.count.is_none() && x.caret.is_none() && x.stagger.iter().all(|d| *d <= 0.0) && x.spans.iter().all(|s| s.moves.is_empty())
}

fn padded(ink: Rect, size: f64, pad: [f64; 4]) -> Rect {
    Rect::new(ink.x0 - size * pad[0], ink.y0 - size * pad[1], ink.x1 + size * pad[2], ink.y1 + size * pad[3])
}

struct Ground<'a> {
    laid: &'a Laid,
    place: Vec<Rect>,
    taken: Vec<Vec<Rect>>,
    safe: Rect,
    pad: [f64; 4],
}

impl Ground<'_> {
    fn free(&self, k: usize, card: Rect) -> Option<Vec<f32>> {
        let inside = card.x0 >= self.safe.x0 && card.y0 >= self.safe.y0 && card.x1 <= self.safe.x1 && card.y1 <= self.safe.y1;
        if !inside || self.taken[k].iter().any(|r| meets(*r, card)) {
            return None;
        }
        let p = self.place[k];
        let part = [(card.x0 - p.x0) / p.width(), (card.y0 - p.y0) / p.height(), (card.x1 - p.x0) / p.width(), (card.y1 - p.y0) / p.height()].map(|v| v as f32);
        self.laid.under(k, &part).filter(|all| all.iter().all(|s| *s <= NAMED))
    }

    fn spot(&self, ink: Rect, size: f64, (w, h): (f64, f64)) -> Option<(f64, Rect)> {
        let mut tries: Vec<(f64, f64, Rect)> = vec![];
        for k in SIZES {
            let (wide, tall) = (ink.width() * k, ink.height() * k);
            for a in -24..=24i32 {
                for b in -48..=48i32 {
                    let (dx, dy) = (f64::from(a) * 0.04 * w, f64::from(b) * 0.02 * h);
                    let c = ink.center();
                    let now = Rect::new(c.x + dx - wide / 2.0, c.y + dy - tall / 2.0, c.x + dx + wide / 2.0, c.y + dy + tall / 2.0);
                    let card = padded(now, size * k, self.pad);
                    if (w <= h || card.width() <= w * WIDEST) && card.x0 >= self.safe.x0 && card.y0 >= self.safe.y0 && card.x1 <= self.safe.x1 && card.y1 <= self.safe.y1 {
                        tries.push(((dy.abs() + dx.abs() * 1.5) / h + (1.0 - k) * 1.2, k, now));
                    }
                }
            }
        }
        tries.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = self.place.len();
        let order: Vec<usize> = (0..n).step_by(n.div_ceil(9).max(1)).chain(0..n).collect();
        tries.par_iter().find_first(|(_, k, now)| order.iter().all(|m| self.free(*m, padded(*now, size * k, self.pad)).is_some())).map(|t| (t.1, t.2))
    }
}

pub fn card(film: &Film, (i, j): (usize, usize), node: usize, (src, path): (&str, &Path)) -> Option<Card> {
    let s = &film.scenes[i];
    let n = &s.nodes[node];
    let Kind::Text(x) = &n.kind else { return None };
    let style = &n.style;
    if !steady(x) || n.parents.len() > 1 || style.clip_text || !style.hues.is_empty() || !style.fills.is_empty() || style.border.0 > 0.0 {
        return None;
    }
    let (from, to) = opening(film, src, (i, node))?;
    let seen = moments(film, i, node);
    let late = seen.len() * 3 / 4;
    let rest = own(&seen.get(late)?.facts, i, node)?;
    if rest.lent || rest.turn.abs() > 0.1 || (rest.scale - 1.0).abs() > 0.02 {
        return None;
    }
    let size = x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max);
    let grown = x.glyphs.first().and_then(|g| Some(g.size as f64 / x.spans.get(g.span)?.style.size))?;
    let words: Vec<Color> = x.glyphs.iter().map(|g| if g.span == 0 { rest.color } else { x.spans.get(g.span).map_or(rest.color, |s| s.style.color) }).collect();
    let (w, h) = (film.w as f64, film.h as f64);
    let ink = around(&rest.ink)?;
    let edge = if w < h { [0.035, 0.04] } else { [0.03, 0.03] };
    let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &s.nodes[j].kind else { return None };
    let held = spots.world.get();
    let world = held.as_ref().as_ref()?;
    let settled: Vec<&Moment> = seen.iter().filter(|m| own(&m.facts, i, node).is_some_and(|f| (f.scale - 1.0).abs() < 0.02 && f.opacity > 0.9 && around(&f.ink).is_some_and(|r| (r.center() - ink.center()).hypot() < 3.0))).collect();
    if settled.is_empty() {
        return None;
    }
    let times: Vec<f64> = settled.iter().map(|m| m.k as f64 * PACE).collect();
    let laid = world.coverage(&times);
    let mut ground_of = Ground { laid: &laid, place: vec![], taken: vec![], safe: Rect::new(w * edge[0], h * edge[1], w * (1.0 - edge[0]), h * (1.0 - edge[1])), pad: [ACROSS + 0.05, DOWN, ACROSS + 0.05, DOWN] };
    for m in &settled {
        let stage = own(&m.facts, i, j)?;
        ground_of.place.push(crate::style::seat(stage.rect, (w, h), &s.nodes[j].style).transform_rect_bbox(Rect::new(0.0, 0.0, w, h)));
        ground_of.taken.push(m.facts.iter().filter(|f| f.scene == i && f.order > stage.order && f.node != node && f.opacity > 0.1 && !n.parents.contains(&f.node)).flat_map(|f| if f.ink.is_empty() { vec![f.rect].into_iter().filter(|r| r.area() > 0.0 && r.area() < w * h * 0.5).collect() } else { f.ink.clone() }).collect());
    }
    for _ in 0..3 {
        let (part, want) = ground_of.spot(ink, size, (w, h))?;
        let back = ground(film, i, node, &src[..from], &words, if size * part / h > 0.05 { 3.0 } else { 4.5 })?;
        let tag = if x.fit { without(&src[from..to], "fit") } else { src[from..to].to_string() };
        let set = if x.fit || part < 1.0 { format!("font-size: {:.1}px; ", style.size * grown * part) } else { String::new() };
        let width = (want.width() + size * part * 0.1).ceil();
        let mut at = [want.center().x - width / 2.0 - size * part * ACROSS, want.y0 - size * part * DOWN];
        'place: for _ in 0..4 {
            let css = format!("position: absolute; left: {:.0}px; top: {:.0}px; width: {width:.0}px; height: auto; margin: 0px; {set}box-sizing: content-box; padding: {DOWN}em {ACROSS}em; border-radius: 0.2em; background: {back}", at[0], at[1]);
            let mut card = Card { from, to, line: styled(&tag, &css), told: String::new() };
            let read = crate::clear::quick(|| crate::film::read(&card.put(src), path));
            crate::clear::source(src, path);
            crate::world::keep::source(src);
            let after = read.ok()?.0;
            let new = after.scenes.get(i)?.nodes.get(node)?;
            if new.label != n.label || after.scenes[i].nodes.len() != s.nodes.len() {
                return None;
            }
            let facts = shot(&after, moment(&after, i, seen[late].k)).facts;
            let now = own(&facts, i, node)?;
            let moved = around(&now.ink)?;
            if now.ink.len() != rest.ink.len() || (moved.width() - want.width()).abs() > 0.02 * want.width() + 3.0 || (moved.height() - want.height()).abs() > 0.02 * want.height() + 3.0 {
                return None;
            }
            let off = [want.center().x - moved.center().x, want.center().y - moved.center().y];
            if off[0].abs() > 1.5 || off[1].abs() > 1.5 {
                at = [at[0] + off[0], at[1] + off[1]];
                continue;
            }
            let mut most: Vec<f32> = vec![];
            for (k, m) in settled.iter().enumerate() {
                let facts = shot(&after, moment(&after, i, m.k)).facts;
                let words = own(&facts, i, node)?;
                let (card, ink) = (words.rect, around(&words.ink)?);
                let out = (card.x0 - ink.x0).max(ink.x1 - card.x1).max(card.y0 - ink.y0).max(ink.y1 - card.y1);
                let loose = (card.height() - ink.height()).max(card.width() - ink.width());
                if !words.solid || out > 3.0 || loose > size * 1.6 {
                    return None;
                }
                let Some(under) = ground_of.free(k, card.inset(-2.0)) else {
                    let real = [ink.x0 - card.x0, ink.y0 - card.y0, card.x1 - ink.x1, card.y1 - ink.y1];
                    ground_of.pad = [0, 1, 2, 3].map(|e| ground_of.pad[e].max((real[e] + 4.0) / (size * part)));
                    break 'place;
                };
                most.resize(under.len(), 0.0);
                most.iter_mut().zip(under).for_each(|(a, b)| *a = a.max(b));
            }
            if crate::clear::runs_into(&after, (i, j), node) {
                return None;
            }
            let place = if part < 1.0 || (want.center() - ink.center()).hypot() > 2.0 { "It stands where it hides no head and no main thing" } else { "It stays where the words are" };
            card.told = format!("{place}. {}", laid.told(&most));
            return Some(card);
        }
    }
    None
}
