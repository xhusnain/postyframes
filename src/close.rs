use std::collections::BTreeMap;

use crate::film::{Film, Kind, Problem};

const READ: f64 = 1.2;

type Shown = BTreeMap<(usize, usize), (f64, f64, f64, f64, usize)>;

pub fn late(film: &Film, shown: &Shown) -> Option<Problem> {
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
    let (id, from) = last.iter().filter(|x| x.1.2 >= largest * 0.75).map(|(id, s)| (**id, since(id, s.0))).min_by(|a, b| a.1.total_cmp(&b.1))?;
    let long = end - from;
    if long >= READ - 1e-6 {
        return None;
    }
    let more = ((READ - long) * 10.0).ceil() / 10.0;
    let text = format!("{}: the largest words of the last picture come so late that they are there for only {long:.1} s before the film ends. A close is held {READ} s or more, so that the name can be read. Let them come {more:.1} s earlier, or make the last scene that much longer", film.scenes[id.0].nodes[id.1].label);
    Some(Problem { error: false, code: "late-close", text, place: film.scenes[id.0].id.clone(), time: Some((from, end)) })
}
