use crate::things::value;

const ALL: &str = include_str!("../assets/sets.txt");
const KEYS: [&str; 6] = ["$a", "$b", "$c", "$d", "$e", "$f"];

pub struct Set {
    pub name: &'static str,
    pub also: &'static str,
    pub place: Vec<&'static str>,
    pub colors: Vec<&'static str>,
    pub joints: Vec<(&'static str, &'static str)>,
    pub note: &'static str,
    pub free: &'static str,
    pub shot: &'static str,
    pub light: &'static str,
    pub air: &'static str,
    pub body: &'static str,
}

pub fn all() -> Vec<Set> {
    crate::things::list(ALL)
        .into_iter()
        .map(|(name, also, body)| {
            let mut s = Set { name, also, place: vec![], colors: vec![], joints: vec![], note: "", free: "", shot: "", light: "day", air: "", body: "" };
            let mut rest = body;
            while let Some(line) = rest.lines().next() {
                match line.split_once(": ").filter(|_| !line.starts_with('<')) {
                    Some(("colors", v)) => s.colors = v.split_whitespace().collect(),
                    Some(("joints", v)) => s.joints = v.split_whitespace().filter_map(|j| j.split_once('=')).collect(),
                    Some(("place", v)) => s.place = v.split_whitespace().collect(),
                    Some(("note", v)) => s.note = v,
                    Some(("free", v)) => s.free = v,
                    Some(("shot", v)) => s.shot = v,
                    Some(("light", v)) => s.light = v,
                    Some(("air", v)) => s.air = v,
                    _ => break,
                }
                rest = rest[line.len()..].trim_start_matches(['\r', '\n']);
            }
            s.body = rest;
            s
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_string).collect()
}

pub fn find(text: &str) -> Vec<Set> {
    let asked = words(text);
    all().into_iter().filter(|s| asked.iter().any(|w| s.name.split('-').any(|n| n == w) || s.also.split(' ').any(|a| a == w))).collect()
}

fn furniture(asked: &[String], i: usize) -> bool {
    asked.get(i + 1).is_some_and(|w| ["table", "tables", "chair", "chairs"].contains(&w.as_str())) && !asked[i.saturating_sub(3)..i].iter().any(|w| ["on", "onto", "at", "in", "across", "over"].contains(&w.as_str())) && asked.iter().any(|w| ["tree", "trees", "street", "road", "path", "garden", "park", "grass", "house", "lawn"].contains(&w.as_str()))
}

pub fn seen(text: &str) -> Option<Set> {
    let asked = words(text);
    let at = |w: &str| asked.iter().position(|x| x == w || x.strip_suffix('s') == Some(w) || x.strip_suffix("es") == Some(w));
    all()
        .into_iter()
        .filter_map(|s| {
            let found: Vec<usize> = s.place.iter().filter_map(|w| at(w)).filter(|i| !furniture(&asked, *i)).collect();
            Some(((found.len(), std::cmp::Reverse(*found.iter().min()?)), s))
        })
        .max_by_key(|f| f.0)
        .map(|f| f.1)
}

fn piece<'a>(body: &'a str, from: usize) -> (&'a str, usize, Vec<&'a str>) {
    let end = crate::parts::tag_end(&body[from..]).map_or(body.len(), |e| from + e + 1);
    let tag = &body[from..end];
    let kinds = value(tag, "kind").map(|k| k.split(' ').collect()).or_else(|| value(tag, "name").filter(|_| tag.starts_with("<thing ")).map(|n| vec![n])).unwrap_or_default();
    (tag, end, kinds)
}

fn bare(body: &str, gone: &[&str]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    while let Some(i) = body[at..].find('<').map(|i| at + i) {
        out.push_str(&body[at..i]);
        let (tag, end, kinds) = piece(body, i);
        at = end;
        if !kinds.iter().any(|k| gone.contains(k)) {
            match value(tag, "kind") {
                Some(k) => {
                    let first = k.split(' ').next().unwrap_or("");
                    let mark = if tag.starts_with("<group ") || tag.starts_with("<mesh ") { format!(" data-piece=\"{first}\"") } else { String::new() };
                    out += &tag.replacen(&format!(" kind=\"{k}\""), &mark, 1);
                }
                None => out += tag,
            }
            continue;
        }
        let name = tag[1..].split([' ', '>', '/']).next().unwrap_or("");
        let mut deep = i32::from(!tag.ends_with("/>"));
        while deep > 0 {
            let Some(j) = body[at..].find('<').map(|j| at + j) else { break };
            let (tag, end, _) = piece(body, j);
            at = end;
            if tag.starts_with(&format!("</{name}>")) {
                deep -= 1;
            } else if tag[1..].split([' ', '>', '/']).next() == Some(name) && !tag.ends_with("/>") {
                deep += 1;
            }
        }
    }
    out + &body[at..]
}

impl Set {
    fn kinds(&self) -> Vec<Vec<&'static str>> {
        self.body.match_indices('<').map(|(i, _)| piece(self.body, i).2).filter(|k| !k.is_empty()).collect()
    }

    pub fn pieces(&self) -> Vec<&'static str> {
        let mut out: Vec<&str> = vec![];
        for k in self.kinds() {
            if !out.contains(&k[0]) {
                out.push(k[0]);
            }
        }
        out
    }

    pub fn deep(&self) -> Option<f64> {
        let words: Vec<&str> = self.free.split_whitespace().collect();
        let at = words.iter().position(|w| w.trim_end_matches(['.', ',']) == "deep")?;
        words[at.checked_sub(1)?].parse().ok()
    }

    pub fn holds(&self, word: &str) -> bool {
        self.kinds().iter().any(|k| k.contains(&word))
    }

    pub fn tag(&self) -> String {
        format!("<set name=\"{}\" colors=\"{}\"{}/>", self.name, self.colors.join(" "), self.joints.iter().map(|j| format!(" {}=\"{}\"", j.0, j.1)).collect::<String>())
    }

    pub fn about(&self) -> String {
        let own = self.pieces();
        let less = if own.is_empty() { String::new() } else { format!("\n  Can be left out, so your own does not stand there twice: without=\"{}\"{}", own[0], if own.len() > 1 { format!(" (also: {})", own[1..].join(", ")) } else { String::new() }) };
        format!("{}\n  {}\n  Free for the product: {}{less}\n  Camera that fits: {}\n  Looks best with <world light=\"{}\"{}>; {}.", self.tag(), self.note, self.free, self.shot, self.light, if self.air.is_empty() { String::new() } else { format!(" {}", self.air) }, if self.air.is_empty() { "every light and <mood> works" } else { "its air belongs to it" })
    }
}

fn dusk(name: Option<&str>) -> f64 {
    match name.map(str::trim) {
        Some("night") => 1.0,
        Some("golden") => 0.6,
        Some("studio") => 0.8,
        _ => 0.0,
    }
}

fn lamps(world: &str) -> String {
    let head = &world[..world.find('>').unwrap_or(world.len())];
    let mut now = dusk(value(head, "light"));
    let mut said = format!("{now}");
    let secs = |v: Option<&str>| v.and_then(|v| v.trim().trim_end_matches('s').parse::<f64>().ok());
    let mut moods: Vec<(f64, f64, f64)> = world
        .match_indices("<mood")
        .filter_map(|(i, _)| {
            let tag = &world[i + 5..i + world[i..].find('>')?];
            let tag = tag.trim_end_matches('/');
            Some((secs(value(tag, "at"))?, secs(value(tag, "over")).unwrap_or(2.0).max(0.01), dusk(Some(value(tag, "light")?))))
        })
        .collect();
    moods.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (at, over, to) in moods {
        if to != now {
            said += &format!(" + ({})*ramp(t, {at}, {})", to - now, at + over);
        }
        now = to;
    }
    said
}

fn picked(body: &str) -> String {
    let mut parts = body.split("\"@@");
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let (list, rest) = part.split_once('"').unwrap_or((part, ""));
        let (at, list) = list.split_once(' ').unwrap_or(("0", list));
        let all: Vec<&str> = list.split_whitespace().collect();
        let at = at.parse::<f64>().unwrap_or(0.0) as usize;
        out += &format!("\"{}\"{rest}", all.get(at % all.len().max(1)).unwrap_or(&"#888888"));
    }
    out
}

fn made(attrs: &str, world: &str) -> Result<String, String> {
    let name = value(attrs, "name").unwrap_or("");
    let Some(s) = all().into_iter().find(|s| s.name == name) else {
        return Err(format!("\"{name}\" is not a ready place. Use one of: {}. `postyframes sets` tells what each shows", all().iter().map(|s| s.name).collect::<Vec<_>>().join(", ")));
    };
    let known = ["name", "id", "pos", "turn", "scale", "opacity", "from", "to", "colors", "seed", "avoid", "without"];
    let joints: Vec<&str> = s.joints.iter().map(|j| j.0).collect();
    let wrong = crate::known::ready("set", name, &known, &joints, attrs);
    if !wrong.is_empty() {
        return Err(wrong.join(". "));
    }
    let seed = value(attrs, "seed").unwrap_or("1").trim();
    let seed: u32 = seed.parse().map_err(|_| format!("<set> seed=\"{seed}\" is a whole number, like seed=\"3\": another number lays the place out differently"))?;
    let given: Vec<&str> = value(attrs, "colors").unwrap_or("").split_whitespace().collect();
    let gone: Vec<&str> = value(attrs, "without").unwrap_or("").split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    if let Some(w) = gone.iter().find(|w| !s.holds(w)) {
        return Err(format!("<set name=\"{name}\"> has no {w} to leave out. without= takes: {}", s.pieces().join(", ")));
    }
    let mut body = bare(s.body, &gone).replace("$seed", &seed.to_string());
    for (i, key) in KEYS.iter().enumerate() {
        body = body.replace(key, given.get(i).or(s.colors.get(i)).copied().unwrap_or("#888888"));
    }
    let auto = lamps(world);
    let mut joints = s.joints.clone();
    joints.sort_by_key(|j| std::cmp::Reverse(j.0.len()));
    for (joint, usual) in joints {
        let v = value(attrs, joint).unwrap_or(usual).trim().trim_start_matches('{').trim_end_matches('}');
        let v = if v == "auto" { &auto } else { v };
        body = body.replace(&format!("@{joint}"), &format!("({v})"));
    }
    let kept: String = ["pos", "turn", "scale", "opacity", "from", "to", "avoid"].iter().filter_map(|k| value(attrs, k).map(|v| format!(" {k}=\"{v}\""))).collect();
    let body = crate::formula::repeat(&crate::formula::tidy(&body), &crate::formula::Names::new(), &mut 2_000_000)?;
    let body = picked(&body);
    Ok(format!("<group scenery=\"\"{kept}>{body}</group>"))
}

fn flat(attrs: &str, svg: &str, at: usize) -> Result<String, String> {
    let name = value(attrs, "name").unwrap_or("").trim();
    let names = || crate::flats::ALL.iter().map(|a| a.0).collect::<Vec<_>>().join(", ");
    if !crate::flats::ALL.iter().any(|a| a.0 == name) {
        let deep = if all().iter().any(|s| s.name == name) { " It is a 3D place, for inside a <world>." } else { "" };
        return Err(format!("\"{name}\" is not a ready place for a drawing.{deep} In an <svg> use one of: {}. `postyframes sets flat` tells what each shows", names()));
    }
    let known = ["name", "id", "colors", "seed", "clear", "floor", "pan", "lights", "opacity"];
    let wrong = crate::known::ready("set", name, &known, &[], attrs);
    if !wrong.is_empty() {
        return Err(wrong.join(". "));
    }
    let head = &svg[..crate::parts::tag_end(svg).unwrap_or(svg.len())];
    let area: Vec<f64> = value(head, "viewBox").or(value(head, "viewbox")).unwrap_or("").split([' ', ',']).filter(|v| !v.is_empty()).filter_map(|v| v.parse().ok()).collect();
    let &[x, y, w, h] = &area[..] else {
        return Err(format!("<set name=\"{name}\"> fills its drawing, so the <svg> needs a viewBox in plain numbers, like <svg viewBox=\"0 0 1080 1920\">. A camera belongs on a <g> around the set, or use pan=\"{{40*t}}\""));
    };
    if w < 1.0 || h < 1.0 {
        return Err(format!("<set name=\"{name}\"> has no room in viewBox=\"{x} {y} {w} {h}\""));
    }
    let part = |key: &str| value(attrs, key).map(|v| v.trim().parse::<f64>().ok().filter(|v| (0.0..=0.95).contains(v)).ok_or(format!("<set name=\"{name}\"> {key}=\"{v}\" is a part of the height from 0 to 0.95, like {key}=\"0.4\""))).transpose();
    let (clear, floor) = (part("clear")?.unwrap_or(0.32), part("floor")?);
    let ground = floor.unwrap_or(crate::flats::ALL.iter().find(|a| a.0 == name).map_or(0.8, |a| a.3));
    if ground < clear + 0.15 && name != "map" {
        return Err(format!("<set name=\"{name}\"> has its floor at {ground} of the height and keeps the upper {clear} clear for words: nothing fits between. Make clear smaller or floor larger, 0.15 apart at least"));
    }
    let seed = value(attrs, "seed").unwrap_or("1").trim();
    let seed: u32 = seed.parse().map_err(|_| format!("<set> seed=\"{seed}\" is a whole number, like seed=\"3\": another number lays the place out differently"))?;
    let formula = |key: &str, usual: &'static str| value(attrs, key).map_or(usual.to_string(), |v| v.trim().trim_start_matches('{').trim_end_matches('}').to_string());
    let (pan, lights) = (formula("pan", "0"), formula("lights", "1"));
    let colors = value(attrs, "colors").unwrap_or("").split_whitespace().collect();
    let body = crate::flats::draw(name, &crate::flats::Place { area: [x, y, w, h], colors, seed, clear, floor, pan: &pan, lights: &lights, key: format!("place{at}") }).map_err(|m| format!("<set name=\"{name}\"> {m}"))?;
    let kept: String = ["id", "opacity"].iter().filter_map(|k| value(attrs, k).map(|v| format!(" {k}=\"{v}\""))).collect();
    Ok(format!("<g data-place=\"{name}\"{kept}><g transform=\"translate({x} {y})\">{body}</g></g>"))
}

pub fn flat_about((name, _, note, floor): &(&str, &str, &str, f64)) -> String {
    format!("<set name=\"{name}\" colors=\"#ground #light #second #third\" clear=\"0.32\" floor=\"{floor}\"/>\n  {note}")
}

pub fn stands(text: &str) -> Option<&'static str> {
    let asked = words(text);
    let at = |w: &str| asked.iter().filter(|x| *x == w || x.strip_suffix('s') == Some(w)).count();
    crate::flats::ALL.iter().filter(|a| !["map", "wall"].contains(&a.0)).map(|a| (at(a.0) * 2 + a.1.split(' ').map(at).sum::<usize>(), a.0)).filter(|f| f.0 > 0).rev().max_by_key(|f| f.0).map(|f| f.1)
}

const LEADS: [&str; 15] = ["in", "into", "to", "through", "across", "past", "over", "inside", "at", "down", "along", "from", "reaches", "enters", "leaves"];
const SPOTS: [(&str, &str); 8] = [
    ("street", "street city town road neighbourhood village"),
    ("room", "attic home bedroom room apartment nursery"),
    ("shelf", "library shop store bookshop pantry"),
    ("desk", "office kitchen school classroom workshop"),
    ("hills", "field forest park garden meadow farm mountain wood hill countryside"),
    ("sea", "sea ocean lake harbour"),
    ("beach", "beach coast shore seaside"),
    ("sky", "sky space"),
];

fn plain(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn spot(w: &str) -> Option<(&'static str, String)> {
    let w = plain(w);
    [Some(w.as_str()), w.strip_suffix('s')].into_iter().flatten().find_map(|w| SPOTS.iter().find(|s| s.1.split(' ').any(|k| k == w)).map(|s| (s.0, w.to_string())))
}

pub fn named(w: &str) -> Option<&'static str> {
    spot(w).map(|s| s.0)
}

fn spots(all: &[&str]) -> Vec<(usize, usize, &'static str, String)> {
    let mut out = vec![];
    for i in (0..all.len()).filter(|i| LEADS.contains(&plain(all[*i]).as_str())) {
        let long = all[i + 1..].iter().take(5).position(|w| w.ends_with([',', '.', ';', ':'])).map_or(5, |n| n + 1);
        let reach: Vec<usize> = (i + 1..all.len().min(i + 1 + long)).take_while(|k| !LEADS.contains(&plain(all[*k]).as_str())).collect();
        let Some(first) = reach.iter().find(|k| spot(all[**k]).is_some()) else { continue };
        let last = reach.iter().take_while(|k| *k <= first || spot(all[**k]).is_some()).last().unwrap_or(first);
        if let Some((name, word)) = spot(all[*last]) {
            out.push((*first, *last, name, word));
        }
    }
    out
}

pub fn journey(text: &str) -> Vec<(f64, &'static str)> {
    let all: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<(f64, &'static str, String)> = vec![];
    for (at, _, name, word) in spots(&all) {
        if out.last().is_none_or(|l| l.2 != word && (l.1 != name || name == "room")) {
            out.push((at as f64 / all.len() as f64, name, word));
        }
    }
    out.truncate(3);
    if out.len() < 2 { vec![] } else { out.into_iter().map(|o| (o.0, o.1)).collect() }
}

pub fn elsewhere(text: &str) -> String {
    let all: Vec<&str> = text.split_whitespace().collect();
    let found = spots(&all);
    all.iter().enumerate().filter(|(i, _)| !found.iter().any(|f| f.2 != "shelf" && (f.0..=f.1).contains(i))).map(|(_, w)| *w).collect::<Vec<_>>().join(" ")
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>) -> String {
    let mut out = String::with_capacity(src.len() + 1024);
    let mut rest = src;
    while let Some(i) = rest.find("<set ") {
        let Some(end) = crate::parts::tag_end(&rest[i..]).map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let attrs = rest[i + 4..end].trim_end_matches('/').to_string();
        rest = &rest[end + 1..];
        rest = rest.trim_start().strip_prefix("</set>").unwrap_or(rest);
        let open = out.rfind("<world").filter(|w| !out[*w..].contains("</world"));
        let Some(open) = open else {
            if let Some(svg) = out.rfind("<svg").filter(|w| !out[*w..].contains("</svg")).filter(|_| value(&attrs, "name").is_some()) {
                match flat(&attrs, &out[svg..], out.len()) {
                    Ok(x) => out += &x,
                    Err(m) => bad.push(("<set>".to_string(), m)),
                }
                continue;
            }
            if value(&attrs, "attributename").or(value(&attrs, "attributeName")).is_none() {
                bad.push(("<set>".to_string(), "<set> is a ready place for inside a <world>: <world light=\"day\"><set name=\"meadow\"/> … </world>, or for a drawing: <svg viewBox=\"0 0 1080 1920\"><set name=\"street\"/></svg>".to_string()));
            }
            continue;
        };
        let world = format!("{}{}", &out[open..], &rest[..rest.find("</world").unwrap_or(rest.len())]);
        match made(&attrs, &world) {
            Ok(x) => out += &x,
            Err(m) => bad.push(("<set>".to_string(), m)),
        }
    }
    out + rest
}

pub fn highest(film: &str) -> f64 {
    if film.contains("<set name=\"city\"") { 10.0 } else { f64::MAX }
}

#[cfg(test)]
mod journeys {
    use super::{elsewhere, journey};

    fn way(text: &str) -> Vec<&'static str> {
        journey(text).into_iter().map(|p| p.1).collect()
    }

    #[test]
    fn a_journey_names_its_places_in_order() {
        assert_eq!(way("A violin lies in a dim attic. It travels across a little town, past roofs, to a child's bright room."), ["room", "street", "room"]);
        assert_eq!(way("A van rolls along a beach. It drives through green fields and past a farm, then down a city street."), ["beach", "hills", "street"]);
        assert!(way("A hedgehog trots through a night garden and bumps into a fence in the garden.").is_empty());
        assert!(way("The cup stands on a table, steam rises from it.").is_empty());
    }

    #[test]
    fn the_words_of_a_place_are_no_things() {
        assert_eq!(elsewhere("A bus drives across a mountain meadow. It stops."), "A bus drives across a It stops.");
        assert_eq!(elsewhere("A van stops at a shop."), "A van stops at a shop.");
    }
}
