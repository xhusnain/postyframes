use std::collections::BTreeMap;

use crate::film::{Film, Kind, Problem};

const READ: f64 = 1.2;

type Shown = BTreeMap<(usize, usize), (f64, f64, f64, f64, usize)>;

pub fn begins(film: &Film, shown: &Shown) -> Option<((usize, usize), f64)> {
    let end = film.end();
    if end < 4.0 {
        return None;
    }
    let words = |id: &(usize, usize)| match &film.scenes[id.0].nodes[id.1].kind {
        Kind::Text(x) => Some(x.words.as_str()),
        _ => None,
    };
    let counts = |id: &(usize, usize)| {
        let s = &film.scenes[id.0];
        !s.nodes[id.1].quiet && !s.nodes[id.1].parents.iter().any(|p| s.nodes[*p].label == ".pf-caps") && words(id).is_some_and(|w| w.chars().any(char::is_alphabetic))
    };
    let last: Vec<_> = shown.iter().filter(|(id, s)| s.1 >= end - 0.1 && s.2.is_finite() && counts(id)).collect();
    let largest = last.iter().map(|x| x.1.2).fold(0.0, f64::max);
    let since = |id: &(usize, usize), mut from: f64| {
        while let Some(before) = shown.iter().filter(|(o, s)| *o != id && s.0 < from - 0.05 && s.1 >= from - 0.15 && words(o) == words(id)).map(|(_, s)| s.0).min_by(f64::total_cmp) {
            from = before;
        }
        from
    };
    last.iter().filter(|x| x.1.2 >= largest * 0.75).map(|(id, s)| (**id, since(id, s.0))).min_by(|a, b| a.1.total_cmp(&b.1))
}

pub fn late(film: &Film, shown: &Shown) -> Option<Problem> {
    let (end, (id, from)) = (film.end(), begins(film, shown)?);
    let long = end - from;
    if long >= READ - 1e-6 {
        return None;
    }
    let more = ((READ - long) * 10.0).ceil() / 10.0;
    let text = format!("{}: the largest words of the last picture come so late that they are there for only {long:.1} s before the film ends. A close is held {READ} s or more, so that the name can be read. Let them come {more:.1} s earlier, or make the last scene that much longer", film.scenes[id.0].nodes[id.1].label);
    Some(Problem { error: false, code: "late-close", text, place: film.scenes[id.0].id.clone(), time: Some((from, end)) })
}

pub fn about(p: &Problem, close: Option<(f64, f64)>) -> bool {
    close.is_some_and(|(from, end)| matches!(p.code, "late-close" | "small-close" | "cut-close" | "full-ending") || p.time.is_some_and(|(a, b)| a >= from - 1.0 && b >= end - 0.5))
}

pub fn line(list: &[Problem], close: Option<(f64, f64)>) -> Option<String> {
    let n = list.iter().filter(|p| !p.error && about(p, close)).count();
    let (from, _) = close.filter(|_| n > 0 && n < list.len())?;
    Some(format!("The close, from {from:.1} s on, is the picture that stays: the {} about it stand{} before the other warnings", if n == 1 { "warning".into() } else { format!("{n} warnings") }, if n == 1 { "s" } else { "" }))
}

pub fn larger_on_two(title: &str, wide: f64, high: f64) -> bool {
    let long = |s: &[&str]| s.join(" ").chars().count() as f64 * 0.56;
    let words: Vec<&str> = title.split_whitespace().collect();
    let Some(half) = (1..words.len()).map(|i| long(&words[..i]).max(long(&words[i..]))).min_by(f64::total_cmp) else { return false };
    (wide / half).min(high / 2.0) > (wide / long(&words)).min(high) * 1.1
}

pub fn plaque(film: &str) -> String {
    let Some((ground, rest)) = film.split_once("film { background: #").and_then(|f| f.1.split_once("; color: #")).filter(|_| film.contains("<h1 id=\"name\"")) else { return String::new() };
    let light = |x: &str| crate::check::luminance([0, 2, 4].map(|i| x.get(i..i + 2).and_then(|v| u8::from_str_radix(v, 16).ok()).unwrap_or(0) as f64 / 255.0));
    let ink = light(rest);
    let apart = |x: &&str| (light(x).max(ink) + 0.05) / (light(x).min(ink) + 0.05);
    let under = Some(ground).filter(|g| apart(g) >= 4.5).unwrap_or(if apart(&"fbf7ec") > apart(&"16181f") { "fbf7ec" } else { "16181f" });
    format!("The close: the last <shot> keeps the main thing whole and large, and #name stands clear of it on plain wall or sky. When a picture, a door or a tree of yours comes behind #name, give it a plaque, in its style: background: #{under}; border-radius: 28px; padding: 26px 40px\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_goes_on_two_lines_only_where_that_makes_it_larger() {
        assert!(larger_on_two("Oxenby Careful Movers", 920.0, 281.0));
        assert!(!larger_on_two("Sedgeway Narrowboats", 1760.0, 238.0) && !larger_on_two("Oxenby", 920.0, 281.0));
    }

    #[test]
    fn a_plaque_stands_out_from_the_letters() {
        let film = |ground: &str, ink: &str| plaque(&format!("film {{ background: #{ground}; color: #{ink} }}<h1 id=\"name\">"));
        assert!(film("bfcbb5", "1f2f58").contains("background: #bfcbb5;"));
        assert!(film("f7ebd0", "f7ebd0").contains("background: #16181f;") && film("202020", "16181f").contains("background: #fbf7ec;"));
        assert!(plaque("<film>").is_empty());
    }
}
