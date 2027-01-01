use crate::{
    source::{Patch, Source},
    style::Ease,
};

const SOFT: Ease = Ease::Bezier(0.42, 0.0, 0.58, 1.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: f64,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

fn way(id: &str) -> String {
    format!("way-{id}")
}

fn short(v: f64, digits: usize) -> String {
    let t = format!("{v:.digits$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.into() }
}

fn parts(v: &str) -> Vec<String> {
    let (mut out, mut deep) = (vec![String::new()], 0);
    for c in v.chars() {
        deep += i32::from(c == '(') - i32::from(c == ')');
        if c == ',' && deep == 0 { out.push(String::new()) } else { out.last_mut().unwrap().push(c) }
    }
    out.iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty() && p != "none").collect()
}

fn moves(src: &Source, i: usize) -> Vec<String> {
    src.origin(i, "animation").map_or(vec![], |o| parts(src.value(&o)))
}

pub fn read(src: &Source, i: usize) -> Vec<Point> {
    let Some(id) = src.attr(i, "id") else { return vec![] };
    let name = way(id);
    let Some(time) = moves(src, i).iter().find(|m| m.split_whitespace().next() == Some(&name)).and_then(|m| m.split_whitespace().nth(1)?.trim_end_matches('s').parse::<f64>().ok()) else { return vec![] };
    let Some(r) = src.frames.iter().rfind(|r| r.head.split_whitespace().nth(1) == Some(&name)) else { return vec![] };
    let mut out: Vec<Point> = src.text(r.file, r.body.clone()).split('}').filter_map(|stop| {
        let (at, rest) = stop.split_once('{')?;
        let at = at.trim().strip_suffix('%')?.parse::<f64>().ok()? * time / 100.0;
        let find = |k: &str| rest.split(';').find_map(|d| d.split_once(':').filter(|d| d.0.trim() == k)).map(|d| d.1.trim());
        let px: Vec<f64> = find("translate")?.split_whitespace().filter_map(|v| v.trim_end_matches("px").parse().ok()).collect();
        Some(Point { at: (at * 100.0).round() / 100.0, x: *px.first()?, y: *px.get(1)?, size: find("scale")?.parse().ok()? })
    }).collect();
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

pub fn at(list: &[Point], t: f64) -> Option<Point> {
    let (first, last) = (list.first()?, list.last()?);
    if t <= first.at || t >= last.at {
        return Some(Point { at: t, ..if t <= first.at { *first } else { *last } });
    }
    let w = list.windows(2).find(|w| t <= w[1].at)?;
    let p = SOFT.at((t - w[0].at) / (w[1].at - w[0].at).max(1e-6));
    let mix = |a: f64, b: f64| a + (b - a) * p;
    Some(Point { at: t, x: mix(w[0].x, w[1].x), y: mix(w[0].y, w[1].y), size: mix(w[0].size, w[1].size) })
}

pub fn write(src: &Source, i: usize, id: &str, list: &[Point]) -> Vec<Patch> {
    let name = way(id);
    let time = list.last().map_or(0.0, |p| p.at).max(0.1);
    let stop = |k: f64, p: &Point| format!("{}% {{ translate: {}px {}px; scale: {} }}", short(k, 3), short(p.x, 1), short(p.y, 1), short(p.size, 3));
    let stops: Vec<String> = list.iter().map(|p| stop(p.at / time * 100.0, p)).collect();
    let text = format!("@keyframes {name} {{ {} }}", stops.join(" "));
    let mut out = vec![];
    match src.frames.iter().rfind(|r| r.head.split_whitespace().nth(1) == Some(&name)) {
        Some(r) => {
            let all = &src.files[r.file].1;
            let from = all[..r.body.start].rfind("@keyframes").unwrap_or(r.body.start);
            let to = all[r.body.end..].find('}').map_or(r.body.end, |e| r.body.end + e + 1);
            out.push(Patch { file: r.file, at: from..to, text: if list.is_empty() { String::new() } else { text } });
        }
        None if list.is_empty() => {}
        None => {
            let all = &src.files[0].1;
            let (at, text) = match all.find("</style") {
                Some(e) => (e, format!("\n    {text}\n  ")),
                None => {
                    let e = all.find("<film").and_then(|f| crate::note::end_of_tag(all, f)).unwrap_or(0);
                    (e, format!("\n  <style>{text}</style>"))
                }
            };
            out.push(Patch { file: 0, at: at..at, text });
        }
    }
    let mut now: Vec<String> = moves(src, i).into_iter().filter(|m| m.split_whitespace().next() != Some(&name)).collect();
    if !list.is_empty() {
        now.push(format!("{name} {}s ease-in-out both", short(time, 2)));
    }
    out.push(src.put_inline(i, "animation", &if now.is_empty() { "none".to_string() } else { now.join(", ") }));
    out
}

pub fn shift(x: f64, y: f64) -> String {
    let one = |v: f64, more: &str, less: &str| (v.abs() >= 0.5).then(|| format!("{:.0} px {}", v.abs(), if v > 0.0 { more } else { less }));
    let all: Vec<String> = [one(x, "right", "left"), one(y, "down", "up")].into_iter().flatten().collect();
    if all.is_empty() { "at its place".into() } else { all.join(", ") }
}

pub fn free(src: &Source, like: &str) -> String {
    let base = like.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('-');
    (2..).map(|n| format!("{base}-{n}")).find(|n| src.files.iter().all(|f| !f.1.contains(&format!("\"{n}\"")) && !f.1.contains(&format!("#{n}")))).unwrap()
}

pub fn shared(src: &Source, id: &str, twin: &str) -> Vec<Patch> {
    let own = format!("#{id}");
    let holds = |s: &str| s.match_indices(&own).any(|(k, _)| !s[k + own.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_'));
    src.rules.iter().filter(|r| holds(&r.head)).filter_map(|r| {
        let from = src.files[r.file].1[..r.body.start].rfind(r.head.as_str())?;
        let more: Vec<String> = r.head.split(',').filter(|s| holds(s)).map(|s| s.trim().replace(&own, &format!("#{twin}"))).collect();
        let end = from + r.head.trim_end().len();
        Some(Patch { file: r.file, at: end..end, text: format!(", {}", more.join(", ")) })
    }).collect()
}

fn six(c: &str) -> Option<String> {
    let c = c.to_lowercase();
    match c.len() {
        6 => Some(format!("#{c}")),
        3 => Some(c.chars().fold("#".to_string(), |o, c| format!("{o}{c}{c}"))),
        _ => None,
    }
}

fn hues(text: &str) -> Vec<(std::ops::Range<usize>, String)> {
    text.match_indices('#').filter_map(|(k, _)| {
        let n = text[k + 1..].bytes().take_while(|b| b.is_ascii_hexdigit()).count();
        let after = text[k + 1 + n..].chars().next();
        let (before, raw) = (&text[..k], &text[k + 1..k + 1 + n]);
        if after.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_') || before.ends_with(|c: char| c.is_alphanumeric() || c == '&') || before.ends_with("url(") || text.contains(&format!("id=\"{raw}\"")) {
            return None;
        }
        six(raw).map(|c| (k..k + 1 + n, c))
    }).collect()
}

pub fn colours(src: &Source) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for (_, c) in src.files.iter().flat_map(|f| hues(&f.1)) {
        match out.iter_mut().find(|o| o.0 == c) {
            Some(o) => o.1 += 1,
            None => out.push((c, 1)),
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.1));
    out.truncate(12);
    out
}

pub fn recolour(src: &Source, from: &str, to: &str) -> Vec<Patch> {
    src.files.iter().enumerate().flat_map(|(file, f)| hues(&f.1).into_iter().filter(|h| h.1 == from.to_lowercase()).map(move |h| Patch { file, at: h.0, text: to.to_string() })).collect()
}

pub fn markers(text: &str) -> Vec<(f64, String, std::ops::Range<usize>)> {
    let mut out: Vec<_> = crate::note::all(text).into_iter().filter_map(|n| {
        let name = n.text.strip_prefix("Marker:")?.trim().to_string();
        let at = text[n.all.clone()].split_once("at=\"")?.1.split('"').next()?.trim_end_matches('s').parse::<f64>().ok()?;
        Some((at, name, n.all))
    }).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(text: &str) -> Source {
        Source::read(vec![(String::new(), text.to_string())])
    }

    #[test]
    fn key_points_are_written_read_changed_and_taken_out() {
        let s = src(r#"<film width="100" height="100"><style>#a { color: #FF0000; animation: fade 1s }</style><scene duration="3s"><p id="a">Hi</p></scene></film>"#);
        let i = s.tags.iter().position(|t| t.name == "p").unwrap();
        let list = [Point { at: 0.0, x: 0.0, y: 0.0, size: 1.0 }, Point { at: 1.37, x: 40.0, y: -12.5, size: 1.5 }, Point { at: 2.0, x: 0.0, y: 0.0, size: 1.0 }];
        let next = Source::read(s.with(&write(&s, i, "a", &list)));
        assert_eq!(read(&next, i), list);
        assert!(next.files[0].1.contains("animation: fade 1s, way-a 2s ease-in-out both"), "{}", next.files[0].1);
        assert_eq!(at(&list, 0.685).map(|p| (p.x.round(), (p.size * 100.0).round())), Some((20.0, 125.0)));
        assert_eq!(at(&list, 9.0).map(|p| p.x), Some(0.0));
        let gone = Source::read(next.with(&write(&next, i, "a", &[])));
        assert!(!gone.files[0].1.contains("way-a") && gone.files[0].1.contains("fade 1s"), "{}", gone.files[0].1);
    }

    #[test]
    fn a_colour_changes_everywhere_and_a_twin_keeps_the_looks() {
        let s = src(r##"<film><style>.x, #a b { color: #F00 } #ab { color: #ff0000 }</style><scene><p id="a" style="color: #ff0000">&#123;</p></scene></film>"##);
        assert_eq!(colours(&s), vec![("#ff0000".to_string(), 3)]);
        let next = s.with(&recolour(&s, "#ff0000", "#00aa00"));
        assert_eq!(next[0].1.matches("#00aa00").count(), 3);
        let twin = s.with(&shared(&s, "a", "a-2"));
        assert!(twin[0].1.contains(".x, #a b, #a-2 b {") && !twin[0].1.contains("#a-2b"), "{}", twin[0].1);
        assert_eq!(free(&s, "a"), "a-2");
        assert_eq!(markers(r#"<film><note at="2.5s">Marker: Drop</note><note>Other</note></film>"#).iter().map(|m| (m.0, m.1.as_str())).collect::<Vec<_>>(), [(2.5, "Drop")]);
    }
}
