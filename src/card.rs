use crate::{
    clear::{PACE, moment},
    draw::{Fact, shot},
    film::{Film, Kind, Text},
    style::{Color, Fill},
};
use std::path::PathBuf;
use vello_cpu::kurbo::Rect;

const NAMED: f32 = 0.1;

struct Moment {
    t: f64,
    facts: Vec<Fact>,
}

fn moments(film: &Film, i: usize, node: usize) -> Vec<Moment> {
    (0..(film.reads(&film.scenes[i]) / PACE).ceil() as usize).filter_map(|k| {
        let facts = shot(film, moment(film, i, k)).facts;
        let shown = facts.iter().any(|f| f.scene == i && f.node == node && f.opacity > 0.3 && !f.ink.is_empty());
        shown.then_some(Moment { t: k as f64 * PACE, facts })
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

fn ground(film: &Film, i: usize, node: usize, words: &[Color], need: f64) -> Option<String> {
    let s = &film.scenes[i];
    let style = &s.nodes[node].style;
    let named = style.vars.get("--card").and_then(|v| crate::style::color(v.trim()).ok());
    let shadow = style.casts.first().map(|c| c.1);
    let behind = s.nodes[0].style.fills.iter().find_map(|f| if let Fill::Solid(c) = f { Some(*c) } else { None });
    [named, shadow, behind].into_iter().flatten().map(|c| {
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

fn opening(src: &str, tag: &str, words: &str) -> Option<(usize, usize)> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let found: Vec<(usize, usize)> = src.match_indices(&open).filter_map(|(a, _)| {
        src[a + open.len()..].chars().next().filter(|c| c.is_whitespace() || *c == '>')?;
        let b = closing(src, a)?;
        let end = src[b..].find(&close)?;
        (plain(&src[b + 1..b + end]) == plain(words)).then_some((a, b + 1))
    }).collect();
    (found.len() == 1).then(|| found[0])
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

pub fn card(film: &Film, (i, j): (usize, usize), node: usize, (src, path): (String, PathBuf)) -> Option<String> {
    let s = &film.scenes[i];
    eprintln!("CARDAT ok 1");
    let n = &s.nodes[node];
    eprintln!("CARDAT ok 2");
    let Kind::Text(x) = &n.kind else { return None };
    eprintln!("CARDAT ok 3");
    let style = &n.style;
    eprintln!("CARDAT ok 4");
    if !steady(x) || n.parents.len() > 1 || style.clip_text || !style.hues.is_empty() || !style.fills.is_empty() || style.border.0 > 0.0 {
        eprintln!("CARDAT ret 6");
        return None;
    }
    let seen = moments(film, i, node);
    eprintln!("CARDAT ok 8");
    let rest = own(&seen.get(seen.len() * 3 / 4)?.facts, i, node)?;
    eprintln!("CARDAT ok 9");
    if rest.lent || rest.turn.abs() > 0.1 || (rest.scale - 1.0).abs() > 0.02 {
        eprintln!("CARDAT ret 11");
        return None;
    }
    let size = x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max);
    eprintln!("CARDAT ok 13");
    let words: Vec<Color> = x.glyphs.iter().map(|g| if g.span == 0 { rest.color } else { x.spans.get(g.span).map_or(rest.color, |s| s.style.color) }).collect();
    eprintln!("CARDAT ok 14");
    let back = ground(film, i, node, &words, if size / film.h as f64 > 0.05 { 3.0 } else { 4.5 })?;
    eprintln!("CARDAT ok 15");
    let ink = around(&rest.ink)?;
    eprintln!("CARDAT ok 16");
    let tag = n.label.chars().take_while(char::is_ascii_alphanumeric).collect::<String>();
    eprintln!("CARDAT ok 17");
    let (a, b) = opening(&src, &tag, &x.words)?;
    eprintln!("CARDAT ok 18");
    let width = (ink.width() + size * 0.1).ceil();
    eprintln!("CARDAT ok 19");
    let mut at = [ink.center().x - width / 2.0 - size * 0.4, ink.y0 - size * 0.22];
    eprintln!("CARDAT ok 20");
    let mut made = None;
    eprintln!("CARDAT ok 21");
    for _ in 0..3 {
        let css = format!("position: absolute; left: {:.0}px; top: {:.0}px; width: {width:.0}px; margin: 0px; box-sizing: content-box; padding: 0.22em 0.4em; border-radius: 0.2em; background: {back}", at[0], at[1]);
        eprintln!("CARDAT ok 23");
        let line = styled(&src[a..b], &css);
        eprintln!("CARDAT ok 24");
        let changed = format!("{}{line}{}", &src[..a], &src[b..]);
        eprintln!("CARDAT ok 25");
        let read = crate::clear::quick(|| crate::film::read(&changed, &path));
        eprintln!("CARDAT ok 26");
        crate::clear::source(&src, &path);
        crate::world::keep::source(&src);
        let after = read.ok()?.0;
        eprintln!("CARDAT ok 29");
        let new = after.scenes.get(i)?.nodes.get(node)?;
        eprintln!("CARDAT ok 30");
        if new.label != n.label || after.scenes[i].nodes.len() != s.nodes.len() {
            eprintln!("CARDAT ret 32");
            return None;
        }
        let facts = shot(&after, moment(&after, i, (seen[seen.len() * 3 / 4].t / PACE).round() as usize)).facts;
        eprintln!("CARDAT ok 34");
        let now = own(&facts, i, node)?;
        eprintln!("CARDAT ok 35");
        let moved = around(&now.ink)?;
        eprintln!("CARDAT ok 36");
        let off = [ink.x0 - moved.x0, ink.y0 - moved.y0];
        eprintln!("CARDAT ok 37");
        if now.ink.len() != rest.ink.len() || (moved.width() - ink.width()).abs() > 3.0 || (moved.height() - ink.height()).abs() > 3.0 {
            eprintln!("CARDAT ret 39");
            return None;
        }
        if off[0].abs() <= 1.5 && off[1].abs() <= 1.5 {
            made = Some((after, line));
            break;
        }
        at = [at[0] + off[0], at[1] + off[1]];
    }
    let (after, line) = made?;
    eprintln!("CARDAT ok 47");
    let (w, h) = (after.w as f64, after.h as f64);
    eprintln!("CARDAT ok 48");
    let edge = if w < h { [0.035, 0.04] } else { [0.03, 0.03] };
    eprintln!("CARDAT ok 49");
    let safe = Rect::new(w * edge[0], h * edge[1], w * (1.0 - edge[0]), h * (1.0 - edge[1]));
    eprintln!("CARDAT ok 50");
    let mut cards: Vec<(f64, [f32; 4])> = vec![];
    eprintln!("CARDAT ok 51");
    for m in &seen {
        let facts = shot(&after, moment(&after, i, (m.t / PACE).round() as usize)).facts;
        eprintln!("CARDAT ok 53");
        let (stage, words) = (own(&facts, i, j)?, own(&facts, i, node)?);
        eprintln!("CARDAT ok 54");
        let card = words.rect;
        eprintln!("CARDAT ok 55");
        if words.opacity > 0.9 {
            let ink = around(&words.ink)?;
            let out = (card.x0 - ink.x0).max(ink.x1 - card.x1).max(card.y0 - ink.y0).max(ink.y1 - card.y1);
            if !words.solid || out > 3.0 || card.x0 < safe.x0 || card.y0 < safe.y0 || card.x1 > safe.x1 || card.y1 > safe.y1 {
                eprintln!("CARDAT ret 60");
                return None;
            }
        }
        let hides = facts.iter().filter(|f| f.scene == i && f.order > stage.order && f.node != node && f.node != j && f.opacity > 0.1 && !n.parents.contains(&f.node)).any(|f| {
            if f.ink.is_empty() { f.rect.area() < w * h * 0.5 && meets(f.rect, card) } else { f.ink.iter().any(|r| meets(*r, card)) }
        });
        if hides {
            eprintln!("CARDAT ret 67");
            return None;
        }
        let place = crate::style::seat(stage.rect, (w, h), &after.scenes[i].nodes[j].style).transform_rect_bbox(Rect::new(0.0, 0.0, w, h));
        eprintln!("CARDAT ok 69");
        cards.push((m.t, [(card.x0 - place.x0) / place.width(), (card.y0 - place.y0) / place.height(), (card.x1 - place.x0) / place.width(), (card.y1 - place.y0) / place.height()].map(|v| v as f32)));
    }
    let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &s.nodes[j].kind else { return None };
    eprintln!("CARDAT ok 72");
    let held = spots.world.get();
    eprintln!("CARDAT ok 73");
    let (head, named) = held.as_ref().as_ref()?.under_card(&cards);
    eprintln!("CARDAT ok 74");
    if head || named.iter().any(|n| n.1 > NAMED) {
        eprintln!("CARDAT ret 76");
        return None;
    }
    let covers = if named.is_empty() { "It covers nothing the film names".to_string() } else { format!("It covers {}", named.iter().map(|n| format!("{:.0}% of {}", (n.1 * 100.0).max(1.0), n.0)).collect::<Vec<_>>().join(", ")) };
    eprintln!("CARDAT ok 78");
    Some(format!("put a card behind them, write the line as {line}. {covers}"))
}
