use crate::{alive::tags, film::Film, note};
use serde_json::{Value, json};

struct Talk {
    words: String,
    stops: Vec<f64>,
}

fn told(part: &str) -> Result<Talk, String> {
    let mut out = Talk { words: String::new(), stops: vec![] };
    for n in note::every(part).into_iter().filter(|n| n.about == note::SPEAKER) {
        out.words = format!("{} {}", out.words, n.text).trim().to_string();
        for v in crate::alive::value(part[n.all.clone()].split_inclusive('>').next().unwrap_or(""), "stops").unwrap_or("").split([' ', ',']).filter(|v| !v.is_empty()) {
            out.stops.push(v.strip_suffix('s').and_then(|v| v.parse().ok()).filter(|v: &f64| *v > 0.0).ok_or(format!("stops=\"{v}\" in a speaker's note: give seconds of the scene, like stops=\"1.2s 3s\""))?);
        }
    }
    out.stops.sort_by(f64::total_cmp);
    Ok(out)
}

pub fn plan(src: &str, film: &Film) -> Result<Value, String> {
    let starts: Vec<usize> = tags(src, "scene").into_iter().map(|t| t.0).collect();
    let parts: Vec<&str> = if starts.is_empty() { vec![src] } else { starts.iter().enumerate().map(|(i, a)| &src[*a..starts.get(i + 1).copied().unwrap_or(src.len())]).collect() };
    let talks = parts.into_iter().map(told).collect::<Result<Vec<_>, _>>()?;
    if talks.len() != film.scenes.len() && talks.iter().any(|t| !t.words.is_empty() || !t.stops.is_empty()) {
        return Err(format!("the film has {} scenes and its text writes {}, so a speaker's note can not find its slide. Write each scene out instead of repeating it", film.scenes.len(), talks.len()));
    }
    let step = 1.0 / film.fps as f64;
    let mut out = vec![];
    for (i, s) in film.scenes.iter().enumerate() {
        let after = film.scenes.get(i + 1).map_or(film.dur, |n| n.start.min(s.start + s.dur));
        let last = ((after - step) * 1000.0).round() / 1000.0;
        let none = Talk { words: String::new(), stops: vec![] };
        let talk = talks.get(i).unwrap_or(&none);
        if let Some(v) = talk.stops.iter().find(|v| s.start + **v > after) {
            return Err(format!("stops=\"{v}s\" in the note of scene {} lies after its end: the scene is {:.1} s long, and the next one begins at {:.1}s of it", if s.id.is_empty() { (i + 1).to_string() } else { s.id.clone() }, s.dur, after - s.start));
        }
        let mut ends: Vec<f64> = talk.stops.iter().map(|v| s.start + v).filter(|v| *v < last - 0.1).collect();
        ends.push(last);
        out.push(json!({"id": s.id, "from": s.start, "stops": ends, "note": talk.words}));
    }
    Ok(json!(out))
}

pub fn page(title: &str, film: &Film, plan: &Value) -> String {
    include_str!("slides.html").replace("__TITLE__", title).replace("__W__", &film.w.to_string()).replace("__H__", &film.h.to_string()).replace("__PLAN__", &plan.to_string().replace("</", "<\\/"))
}
