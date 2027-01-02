use crate::meant::{COUNTS, phrase};
use std::fmt::Write;

const NONE: [&str; 93] = [
    "camera", "light", "beam", "day", "night", "water", "word", "name", "screen", "frame", "picture", "scene", "colour", "color", "end", "ending", "top", "bottom", "side", "ground", "sky", "close", "one", "middle", "background",
    "title", "line", "text", "logo", "letter", "headline", "time", "way", "edge", "air", "front", "back", "left", "right", "center", "centre", "moment", "second", "shadow", "film", "view", "shape", "form", "movement", "glow", "brand", "viewer",
    "off", "another", "evening", "morning", "snap", "shake", "meet", "swing", "turn", "pace", "floor", "table", "desk", "shelf", "app", "world", "advert", "video", "clip", "question", "price", "address", "brief", "viewer", "double", "whole", "little", "gap", "darkness", "silence", "distance", "first", "last", "next", "rest", "other", "place", "thing", "start", "beginning", "bit",
];
pub const PEOPLE: [&str; 20] = ["person", "people", "man", "men", "woman", "women", "girl", "boy", "child", "children", "figure", "character", "climber", "runner", "walker", "worker", "customer", "friend", "friends", "human"];

fn folk(w: &str) -> bool {
    PEOPLE.contains(&w) || crate::walkon::human(w)
}
const MOST: usize = 6;

pub struct Thing {
    pub word: String,
    pub said: String,
    pub drawn: Option<String>,
    pub line: Option<String>,
}

const LOOKS: [&str; 30] = [
    "pale", "fat", "thin", "fresh", "golden", "shiny", "fluffy", "chunky", "plain", "quiet", "calm", "bright", "dim", "dusty", "empty", "full", "loose", "gentle", "heavy", "lonely", "clean", "dirty", "crisp", "fine", "single", "simple", "sleepy", "smooth", "rough", "proud",
];

fn singular(w: &str) -> String {
    crate::stage::one(w)
}

fn unquoted(s: &str) -> String {
    s.split(['"', '“', '”']).step_by(2).collect::<Vec<_>>().join(" , ")
}

fn heads(sentence: &str) -> Vec<String> {
    let sentence = unquoted(sentence);
    let words: Vec<&str> = sentence.split_whitespace().collect();
    let low = |i: usize| words.get(i).map_or(String::new(), |w| w.to_lowercase());
    let all: Vec<&str> = words.iter().enumerate().filter(|(i, _)| {
        let w = low(*i);
        let leads = (1..4).take_while(|k| *k <= *i).find(|k| COUNTS.contains(&low(i - k).as_str())).is_some_and(|k| (1..k).all(|j| !low(i - j).ends_with([',', '.'])));
        !(leads && (LOOKS.contains(&w.as_str()) || w.len() > 4 && w.ends_with("ed") || w.len() > 6 && w.ends_with("ing")) && low(i + 1).chars().all(char::is_alphanumeric) && !low(i + 1).is_empty() && !COUNTS.contains(&low(i + 1).as_str()))
    }).map(|w| *w.1).collect();
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    (0..all.len()).filter(|i| COUNTS.contains(&bare(all[*i]).as_str())).filter_map(|i| {
        let first = bare(all[i]);
        let mut said = phrase(&all[i..].join(" ")).or_else(|| all.get(i + 1).map(|w| bare(w)).filter(|w| w == "drop").map(|w| vec![w]))?;
        if first == "the" && all.get(i + 1).is_some_and(|w| COUNTS.contains(&bare(w).as_str())) {
            return None;
        }
        if let Some(k) = said.iter().position(|w| ["made", "called", "that", "who", "which", "full"].contains(&w.as_str())) {
            said.truncate(k);
        }
        let many = ["two", "three", "four", "five", "six", "ten", "many", "several", "some"].contains(&first.as_str());
        if many && let Some(k) = said.iter().position(|w| w.ends_with('s') || PEOPLE.contains(&w.as_str())) {
            said.truncate(k + 1);
        }
        if said.len() > 1 && said.last().is_some_and(|w| w == "screen") {
            said.pop();
        }
        let last = said.last()?.clone();
        let verb = !many && said.len() == 1 && last.ends_with('s') && !last.ends_with("ss") && ["one", "each", "every", "another"].contains(&first.as_str());
        let verb = verb || first == "the" && last.ends_with('s') && crate::plot::deed(&last);
        let word = singular(&last);
        let counted = COUNTS.contains(&said[0].as_str()) && !last.ends_with('s');
        (!verb && !counted && word.len() > 2 && word.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !NONE.contains(&word.as_str())).then_some(word)
    }).collect()
}

pub fn heads_of(text: &str) -> Vec<String> {
    told(text).iter().flat_map(|s| heads(s)).collect()
}

pub fn told(seen: &str) -> Vec<String> {
    seen.trim_start_matches(['-', ' ']).split_inclusive(['.', '!', '?']).map(str::trim).filter(|s| s.len() > 3 && !crate::brief::commission(s) && !["make ", "create ", "please "].iter().any(|w| s.to_lowercase().starts_with(w))).map(str::to_string).collect()
}

fn tags(film: &str) -> Vec<(&str, &str)> {
    film.match_indices("<thing ").filter_map(|(i, _)| {
        let tag = film[i..].split('>').next()?;
        let take = |k: &str| tag.split(&format!(" {k}=\"")).nth(1)?.split('"').next();
        Some((take("name")?, take("id").unwrap_or("")))
    }).collect()
}

fn library(word: &str, film: &str) -> Option<String> {
    let fits = |name: &str| name == word || name.split('-').next_back() == Some(word);
    tags(film).into_iter().find(|(name, id)| {
        fits(name) || fits(id.trim_end_matches(|c: char| c.is_ascii_digit())) || crate::things::all().iter().any(|t| t.0 == *name && t.1.split(' ').any(|a| a == word)) || crate::things::solids().iter().any(|s| s.name == *name && s.also.split(' ').any(|a| a == word))
    }).map(|t| t.0.to_string())
}

fn built(word: &str, film: &str) -> Option<String> {
    film.lines().find(|l| l.contains(&format!("<group id=\"{word}\"")) && l.matches("<group").count() == l.matches("</group>").count() && !l.contains("data-stand-in")).map(str::to_string)
}

pub fn things(seen: &str, film: &str) -> Vec<Thing> {
    let mut out: Vec<Thing> = vec![];
    for s in told(seen) {
        for word in heads(&s) {
            if !out.iter().any(|t| t.word == word) {
                let line = built(&word, film);
                out.push(Thing { drawn: library(&word, film).or(line.as_ref().map(|_| word.clone())), line, word, said: s.clone() });
            }
        }
    }
    out
}

const PLACES: [&str; 30] = ["street", "city", "town", "road", "neighbourhood", "pavement", "room", "bedroom", "apartment", "library", "shop", "store", "bookshop", "kitchen", "office", "school", "field", "forest", "park", "garden", "meadow", "farm", "beach", "sea", "ocean", "lake", "sky", "studio", "village", "hill"];

fn wanted(film: &str, title: &str, all: &[Thing]) -> bool {
    if crate::meant::found() {
        return false;
    }
    let named = title.split_once('(').and_then(|t| t.1.split([')', ' ']).rfind(|w| !w.is_empty())).map(|w| singular(&w.to_lowercase()));
    if named.is_some_and(|w| library(&w, film).is_some() || built(&w, film).is_some()) {
        return false;
    }
    let own = ["lockers", "gears"].iter().any(|k| film.contains(&format!("<group id=\"{k}\""))) || film.contains("<thing name=\"camera\"") || film.contains("<model ") || film.contains("<person ") || film.contains("<world") && !film.contains("<thing ") && !film.contains("data-stand-in") && !film.contains("data-empty=\"main-thing\"") && all.iter().all(|t| t.line.is_none());
    let place = |t: &&Thing| crate::sets::stands(&t.word).is_some();
    if !film.contains("<world") && all.iter().any(|t| place(&t)) && all.iter().find(|t| !place(t)).is_some_and(|t| t.drawn.is_some()) {
        return false;
    }
    let there = |t: &Thing| t.drawn.is_some() || film.contains(&format!(" id=\"{}", t.word)) || film.contains(&format!("data-stand-in=\"{}", t.word));
    let drawn = all.iter().filter(|t| there(t) || !film.contains("<world") && folk(&t.word)).count();
    !own && all.len() > 1 && !there(&all[0]) && drawn * 2 < all.len()
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<(usize, usize, &'a str)> {
    let from = s.find(a)?;
    let from = from + s[from..].find('>')? + 1;
    let to = from + s[from..].find(b)?;
    Some((from, to, &s[from..to]))
}

fn number(s: &str, key: &str) -> Option<f64> {
    s.split(&format!("{key}=\"")).nth(1)?.split(['"', 's']).next()?.parse().ok()
}

fn plain(s: &str) -> String {
    s.replace("--", "-").replace('<', "(").replace('>', ")")
}

fn comes(seen: &str, main: f64, t: &Thing) -> f64 {
    let all = told(seen);
    all.iter().position(|s| *s == t.said).unwrap_or(0) as f64 * main / all.len().max(1) as f64
}

fn beats(seen: &str, main: f64, pad: &str) -> (String, usize) {
    let all = told(seen);
    let step = main / all.len().max(1) as f64;
    let mut out = String::new();
    for (i, s) in all.iter().enumerate() {
        let (from, to) = (i as f64 * step, (i as f64 + 0.85) * step);
        let _ = writeln!(out, "{pad}<let beat{}=\"ramp(t, {from:.1}, {to:.1})\"/> <!-- {} -->", i + 1, plain(s));
    }
    (out, all.len())
}

const HIGH: [&str; 9] = ["sun", "moon", "star", "cloud", "bird", "bee", "butterfly", "plane", "balloon"];
const FOOD: [&str; 22] = ["egg", "plate", "bowl", "cup", "mug", "dinner", "breakfast", "lunch", "soup", "sauce", "bread", "loaf", "cake", "pan", "pot", "cheese", "coffee", "tea", "salt", "spoon", "fork", "jar"];

fn css(film: &str, rule: &str, key: &str) -> Option<f64> {
    film.split(&format!("{rule} {{")).nth(1)?.split('}').next()?.split(&format!("{key}: ")).nth(1)?.split("px").next()?.parse().ok()
}

fn flat(film: &str, seen: &str, all: &[Thing]) -> Option<String> {
    let (from, to, _) = between(film, "<svg id=\"stage\"", "</svg>")?;
    let size: Vec<f64> = film[..from].rsplit("viewBox=\"").next()?.split('"').next()?.split(' ').filter_map(|v| v.parse().ok()).collect();
    let [_, _, w, h] = size[..] else { return None };
    let full = number(film, "height")?;
    let main = number(film.split("<scene ").nth(1)?, "duration")?;
    let ink = film.split("color: #").nth(1)?.split([' ', ';', '}']).next()?;
    let ground = film.split("background: #").nth(1)?.split([' ', ';', '}']).next()?;
    let hue = film.split("--accent: ").nth(1).and_then(|s| s.split([' ', ';', '}']).next()).unwrap_or("#888888");
    let colors = format!("{hue} #{ink} #fff8ee #1c1c24");
    let (stage, words) = (css(film, "#stage", "top")?, css(film, ".word", "top")? + css(film, ".word", "height")?);
    let floor = (h * 0.88).round();
    let line = (stage + floor) / full;
    let clear = if words / full < line { words / full + 0.03 } else { 0.03 };
    let person = |t: &&Thing| t.drawn.is_none() && folk(&t.word);
    let known = |t: &&Thing| t.drawn.is_some() || person(t);
    let high = |t: &&Thing| t.drawn.as_ref().is_some_and(|n| HIGH.contains(&n.as_str()));
    let pair = ["two people", "two friends", "two children", "two men", "two women"].iter().any(|p| seen.to_lowercase().contains(p));
    let stand: Vec<(&Thing, bool)> = all.iter().filter(|t| known(t) && !high(t)).flat_map(|t| if person(&t) && pair { vec![(t, false), (t, true)] } else { vec![(t, false)] }).collect();
    let open: Vec<&Thing> = all.iter().filter(|t| !known(t)).collect();
    let free = if open.is_empty() { 0.0 } else { 1.3 };
    let cell = w * 0.94 / (stand.len() as f64 + free).max(1.0);
    let gap = if stand.len() == 1 { 0 } else { 1 };
    let (mut s, _) = beats(seen, main, "      ");
    for (i, (t, again)) in stand.iter().enumerate() {
        let x = w * 0.03 + cell * (i as f64 + 0.5 + if i >= gap { free } else { 0.0 });
        let comes = if i == 0 || *again { 0.0 } else { comes(seen, main, t) };
        let enters = if comes < 0.3 { String::new() } else { format!(" style=\"animation: grow 0.7s {comes:.1}s soft both; transform-origin: {x:.0}px {floor:.0}px\"") };
        if let Some(name) = &t.drawn {
            let e = crate::plot::extent(name);
            let side = (cell * 0.88 / (e.2 - e.0)).min(floor * 0.8 / (e.3 - e.1)) * 100.0;
            let settles = comes < 0.3 && !open.is_empty() && !stand.iter().any(|t| person(&t.0));
            if settles {
                let _ = writeln!(s, "      <let settles{i}=\"1.3 - 0.3*ramp(t, -0.2, 1.3)\"/>\n      <g transform=\"translate({x:.0} {floor:.0}) scale({{settles{i}}}) translate({:.0} {:.0})\">", -x, -floor);
            }
            let _ = writeln!(s, "      <thing name=\"{name}\" id=\"{}\" x=\"{:.0}\" y=\"{:.0}\" size=\"{side:.0}\" colors=\"{}\"{enters}/>", t.word, x - ((e.0 + e.2) / 2.0 - 50.0) * side / 100.0, floor - (e.3 - 50.0) * side / 100.0 + 1.0, crate::natural::natural(name, &colors, &[]));
            if settles {
                s += "      </g>\n";
            }
        } else {
            let tall = (floor * 0.86).min(cell * 1.9);
            let from = -tall * 0.06;
            let long = (((x - from) / (tall / 6.86) / 2.6 + 1.5) * 0.46).clamp(1.0, 2.6).max(((x - from) / (tall / 6.86) / 2.6 + 1.5) * 0.46);
            let who = |id: &str, x: f64| format!("<person id=\"{id}\" x=\"{from:.0}\" y=\"{floor:.0}\" size=\"{tall:.0}\" does=\"walk {x:.0} for {long:.1}s\"/>");
            let _ = if *again { writeln!(s, "      <g transform=\"translate({w:.0} 0) scale(-1 1)\">{}</g>", who(&format!("{}2", t.word), w - x)) } else { writeln!(s, "      {}", who(&t.word, x)) };
        }
    }
    let place = crate::sets::stands(seen).unwrap_or(if all.iter().any(|t| FOOD.contains(&t.word.as_str())) { "desk" } else { "wall" });
    let left = (w * 0.03 + cell * if stand.len() > 1 { 1.0 } else { 0.0 }).round();
    let (bw, bh) = (if stand.is_empty() { w * 0.94 } else { cell * free }, floor * 0.92);
    if stand.is_empty() {
        let _ = writeln!(s, "      <ellipse id=\"light\" cx=\"{:.0}\" cy=\"{floor:.0}\" rx=\"{{{:.0} + {:.0}*sin(t*1.4)}}\" ry=\"{:.0}\" fill=\"{}\" opacity=\"0.3\"/>", w / 2.0, w * 0.34, w * 0.03, h * 0.05, crate::grounds::glow(hue));
    }
    let own_sun = ["hills", "sea", "beach"].contains(&place);
    for (i, t) in all.iter().filter(high).filter(|t| !(own_sun && t.word == "sun")).enumerate() {
        let side = (w * 0.2).min(floor * 0.34);
        let x = if open.is_empty() { w * (0.72 - 0.3 * i as f64).max(0.12) } else { left + bw * (0.5 + 0.3 * i as f64).min(0.9) };
        let _ = writeln!(s, "      <thing name=\"{}\" id=\"{}\" x=\"{x:.0}\" y=\"{:.0}\" size=\"{side:.0}\" colors=\"{}\" style=\"animation: float 3s ease-in-out infinite alternate\"/>", t.drawn.as_deref().unwrap_or(""), t.word, side * 0.56, crate::natural::natural(t.drawn.as_deref().unwrap_or(""), &colors, &[]));
    }
    for t in &open {
        let _ = writeln!(s, "      <g id=\"{0}\" data-empty=\"{0}\" transform=\"translate({left:.0} {1:.0})\"><!-- {0}: free for it is 0 0 {bw:.0} {bh:.0}, the floor is at y {bh:.0}, its sentence begins at {2:.1}s. Draw it here and take out data-empty --></g>", t.word, floor - bh, comes(seen, main, t));
    }
    let lights = if crate::flats::ALL.iter().any(|a| a.0 == place && a.2.contains("lights=")) { format!(" lights=\"{{ramp(t, 0, {:.1})}}\"", main * 0.8) } else { String::new() };
    let set = |lights: &str| format!("<set name=\"{place}\" colors=\"#{ground} {} {hue}\" clear=\"{clear:.2}\" floor=\"{:.2}\"{lights}/>", crate::grounds::glow(hue), line - 0.02);
    let mut out = format!("{}\n{s}    {}", &film[..from], &film[to..]);
    if let Some((a, b, _)) = between(&out, "<svg id=\"grounds\"", "</svg>") {
        let a = out[..a].rfind("<svg")?;
        out.replace_range(out[..a].rfind('\n')?..b + 6, "");
    }
    if let Some((a, b, inner)) = between(&out, "<ending ", "</ending>") {
        if !stand.iter().any(|t| t.0.drawn.as_ref().is_some_and(|n| inner.contains(&format!("name=\"{n}\"")))) {
            let hero = stand.iter().find_map(|t| Some((t.0.drawn.as_ref()?, &t.0.word)));
            let shown = hero.map_or(String::new(), |(n, id)| format!("\n      <svg viewBox=\"0 0 100 100\" style=\"width: 100%\" join=\"#{id}\"><thing name=\"{n}\" x=\"50\" y=\"50\" size=\"100\" colors=\"{}\"/></svg>\n    ", crate::natural::natural(n, &colors, &[])));
            out.replace_range(a..b, &shown);
        }
    }
    let at = out.find("    <svg id=\"stage\"")?;
    out.insert_str(at, &format!("    <svg id=\"place\" decorative viewBox=\"0 0 {w} {full}\" style=\"position: absolute; left: 0px; top: 0px; width: {w}px; height: {full}px\">\n      <let near=\"1.16 - 0.16*ramp(t, 0, 2.4)\"/>\n      <g transform=\"translate({{-{:.0}*(near - 1)}} {{-{:.0}*(near - 1)}}) scale({{near}})\">{}</g>\n    </svg>\n", w / 2.0, line * full, set(&lights)));
    let close = out.find("<scene id=\"close\"")?;
    let close = close + out[close..].find('>')? + 1;
    let still = if lights.is_empty() { "" } else { " lights=\"1\"" };
    out.insert_str(close, &format!("\n    <svg decorative viewBox=\"0 0 {w} {full}\" style=\"position: absolute; left: 0px; top: 0px; width: {w}px; height: {full}px\">\n      {}\n      <rect width=\"{w}\" height=\"{full}\" fill=\"#{ground}\" opacity=\"{{0.78*ramp(t, 0, 0.7)}}\"/>\n    </svg>", set(still)));
    let out = out.replace("open #stage 0.6s", "cut").replace("wipe 0.6s", "cut");
    Some(if out.contains(" alive=") { out } else { out.replacen(" fps=\"30\"", " fps=\"30\" alive=\"yes\"", 1) }.replacen("<scene id=\"main\"", "<scene id=\"main\" camera=\"1.06\"", 1))
}

fn solid(film: &str, seen: &str, all: &[Thing]) -> Option<String> {
    let (from, to, inner) = between(film, "<world", "</world>")?;
    let dur = number(film.split("<scene ").nth(1)?, "duration")?;
    let main = dur - (dur * 0.24).clamp(2.4, 3.4);
    let ground = film.split("background: #").nth(1)?.split([' ', ';', '}']).next()?;
    let person = |t: &Thing| t.drawn.is_none() && t.line.is_none() && folk(&t.word);
    let asked = crate::sets::seen(seen);
    let indoors = all.iter().any(person) && asked.as_ref().is_some_and(|set| AT_TABLE.contains(&set.name));
    let set = asked.filter(|_| !indoors);
    let place = set.as_ref().and_then(|_| inner.lines().find(|l| l.contains("<set ")).map(str::to_string));
    let ground_is = set.filter(|_| place.is_some()).and_then(|set| all.iter().find(|t| t.drawn.is_none() && set.place.contains(&t.word.as_str())).map(|t| t.word.clone()));
    let (mut s, _) = beats(seen, main, "    ");
    let bare = if indoors { room(film, ground) } else { format!("    <mesh id=\"ground\" shape=\"plane\" size=\"40 1 40\" color=\"#{ground}\"/>") };
    let _ = writeln!(s, "{}", place.unwrap_or(bare));
    let (spots, shrunk) = stand(seen, all, ground_is.as_deref());
    let taken: String = all.iter().filter_map(|t| t.line.as_deref()).collect();
    for (name, value) in times_of(&taken, film) {
        let _ = writeln!(s, "    <let {name}=\"{value}\"/>");
    }
    for ((t, spot), k) in all.iter().zip(&spots).zip(&shrunk).filter(|((t, _), _)| Some(&t.word) != ground_is.as_ref()) {
        let [x, y, z] = spot.at;
        let at = format!("{x:.2} {} {}", crate::plot::num(y), crate::plot::num(z));
        if let Some(line) = &t.line {
            let _ = match stands_at(line).filter(|at| (at - x).abs() > 0.05 || y != 0.0 || z != 0.0).filter(|_| !line.contains('\n')) {
                Some(own) => writeln!(s, "    <group pos=\"{:.2} {} {}\">{}</group>", x - own, crate::plot::num(y), crate::plot::num(z), line.trim_start()),
                None => writeln!(s, "{line}"),
            };
        } else if let Some(name) = &t.drawn {
            let scale = if *k < 1.0 { format!(" scale=\"{k:.2}\"") } else { String::new() };
            let _ = writeln!(s, "    <thing name=\"{name}\" id=\"{}\" pos=\"{at}\"{scale}/>", t.word);
        } else if folk(&t.word) {
            let nth = all.iter().filter(|o| o.drawn.is_none() && o.line.is_none() && folk(&o.word)).position(|o| o.word == t.word).unwrap_or(0);
            let own = format!("{}{}", if crate::actor::woman(&t.word) { " look=\"bun\"" } else { "" }, ["", " top=\"#2f7f86\" skin=\"2\"", " top=\"#e8b04a\" skin=\"5\""][nth.min(2)]);
            let _ = writeln!(s, "    <person id=\"{}\" pos=\"{at}\" face=\"smile\"{own}/> <!-- say where its hands and feet go: right-hand=\"#thing\" left-foot=\"0.3 0.5 0\" -->", t.word);
        } else {
            let _ = writeln!(s, "    <group id=\"{0}\" data-empty=\"{0}\" pos=\"{at}\"> <!-- {0}: build it here, standing on y 0, then take out data-empty and the glass box -->\n      <mesh shape=\"box\" size=\"{1} {2} {3}\" pos=\"0 {4} 0\" color=\"#9aa4b2\" opacity=\"0.35\"/>\n    </group>", t.word, crate::plot::num(spot.size[0]), crate::plot::num(spot.size[1]), crate::plot::num(spot.size[2]), crate::plot::num(spot.size[1] / 2.0));
        }
    }
    let ids = all.iter().filter(|t| Some(&t.word) != ground_is.as_ref()).map(|t| t.word.as_str()).collect::<Vec<_>>();
    let clear = under_words(film).unwrap_or("top".into());
    let _ = write!(s, "    <shot on=\"{}\" move=\"approach\" by=\"24\" angle=\"-16\" height=\"12\" clear=\"{clear}\" fill=\"0.95\"/>\n    <shot at=\"{:.1}s\" time=\"1.3\" on=\"{}\" move=\"orbit\" by=\"-24\" angle=\"18\" height=\"14\" clear=\"{clear}\" fill=\"0.8\"/>\n    <shot at=\"{main:.1}s\" time=\"1.3\" on=\"{}\" move=\"rise\" by=\"18\" angle=\"0\" height=\"14\" clear=\"{clear}\" fill=\"0.95\"/>\n  ", ids.join(" "), main / 2.0, ids.first()?, ids.join(" "));
    Some(format!("{}\n{s}{}", &film[..from], &film[to..]))
}

const AT_TABLE: [&str; 3] = ["kitchen", "desk", "cafe-table"];

fn room(film: &str, ground: &str) -> String {
    let hex = |key: &str| film.split(key).nth(1).and_then(|s| s.split([' ', ';', '}']).next()).filter(|c| c.len() == 6);
    let wall = crate::stage::blend(ground, hex("--accent: #").unwrap_or(ground), 0.12);
    let skirting = crate::stage::blend(&wall, hex("color: #").unwrap_or(ground), 0.25);
    format!("    <mesh id=\"ground\" shape=\"plane\" size=\"24 1 18\" color=\"#d8b688\" surface=\"planks\" shine=\"0.35\"/>\n    <mesh id=\"wall\" shape=\"box\" size=\"24 10 0.2\" pos=\"0 5 -2.5\" color=\"#{wall}\"/>\n    <mesh id=\"skirting\" shape=\"box\" size=\"24 0.22 0.06\" pos=\"0 0.11 -2.38\" color=\"#{skirting}\"/>")
}

fn under_words(film: &str) -> Option<String> {
    let (wide, high) = (number(film, "width")?, number(film, "height")?);
    let word = |key: &str| css(film, ".word", key);
    let column = word("width")? < wide * 0.7;
    let share = if column { (word("left")? + word("width")?) / wide } else { (word("top")? + word("height")?) / high };
    Some(format!("{} {:.0}%", if column { "left" } else { "top" }, (share * 100.0 + 2.0).min(50.0)))
}

fn stand(seen: &str, all: &[Thing], ground_is: Option<&str>) -> (Vec<crate::stands::Spot>, Vec<f64>) {
    let solids = crate::things::solids();
    let size = |t: &Thing| match t.drawn.as_ref().and_then(|n| solids.iter().find(|s| s.name == *n)) {
        Some(s) => crate::stage::measured(s),
        None if folk(&t.word) => [0.7, 1.75, 0.5],
        None if ground_is == Some(t.word.as_str()) => [2.6, 0.0, 0.9],
        None if t.word == "counter" => [2.6, 1.0, 0.9],
        None => [1.2, 1.4, 1.2],
    };
    let named = |said: &[String], i: usize| -> Vec<usize> { all.iter().position(|t| t.word == singular(&said[i])).into_iter().collect() };
    let ties = crate::stands::told(seen, &named);
    let row: Vec<usize> = (0..all.len()).filter(|i| ties.iter().all(|t| t.who != *i)).collect();
    let small = |i: usize, t: &Thing| t.drawn.is_none() && !folk(&t.word) && ties.iter().any(|tie| tie.who == i && matches!(tie.how, crate::stands::Where::On));
    let mut spots: Vec<crate::stands::Spot> = all.iter().enumerate().map(|(i, t)| crate::stands::Spot { at: [0.0; 3], size: if small(i, t) { [0.7, 0.55, 0.6] } else { size(t) } }).collect();
    let people = all.iter().any(|t| t.drawn.is_none() && t.line.is_none() && folk(&t.word));
    let on_something = |i: usize| std::iter::successors(ties.iter().find(|tie| tie.who == i), |tie| (tie.how == crate::stands::Where::Beside).then(|| ties.iter().find(|next| next.who == tie.to)).flatten()).take(all.len()).find(|tie| tie.how == crate::stands::Where::On).map(|tie| tie.to);
    let shrunk: Vec<f64> = all.iter().enumerate().map(|(i, t)| {
        let real = t.drawn.as_deref().and_then(crate::objects::closer).map(|o| o.long() as f64);
        let fits = people && t.drawn.is_some() && t.line.is_none() && (on_something(i).is_some() || real.is_some_and(|r| r < 0.5));
        if fits { (real.unwrap_or(0.3).clamp(0.2, 0.45) / spots[i].size.iter().fold(0.0, |a: f64, b| a.max(*b))).min(1.0) } else { 1.0 }
    }).collect();
    for (spot, k) in spots.iter_mut().zip(&shrunk) {
        spot.size = spot.size.map(|v| v * k);
    }
    for (n, i) in row.iter().enumerate() {
        spots[*i].at[0] = (n as f64 - (row.len() - 1) as f64 / 2.0) * if ties.is_empty() { 1.5 } else { 2.2 };
    }
    crate::stands::put(&mut spots, &ties, None);
    for i in (0..all.len()).filter(|_| people) {
        if let Some(under) = on_something(i) {
            for c in [0, 2] {
                let room = ((spots[under].size[c] - spots[i].size[c]) / 2.0).max(0.0);
                spots[i].at[c] = spots[i].at[c].clamp(spots[under].at[c] - room, spots[under].at[c] + room);
            }
        }
    }
    (spots, shrunk)
}

fn stands_at(line: &str) -> Option<f64> {
    let first = line.trim_start().strip_prefix("<group ")?.split('>').next()?.split(" pos=\"").nth(1)?;
    first.trim_start_matches('{').split([' ', '}', '"']).next()?.parse().ok()
}

fn times_of(taken: &str, film: &str) -> Vec<(String, String)> {
    let all: Vec<(String, String)> = film.split("<let ").skip(1).flat_map(|t| {
        let mut bits = t.split("/>").next().unwrap_or("").split('"');
        std::iter::from_fn(move || Some((bits.next()?.trim().strip_suffix('=')?.to_string(), bits.next()?.to_string()))).collect::<Vec<_>>()
    }).collect();
    let uses = |text: &str, name: &str| text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == name);
    let mut kept: Vec<bool> = all.iter().map(|l| uses(taken, &l.0)).collect();
    for i in (0..all.len()).rev().filter(|i| *i > 0) {
        if kept[i] {
            (0..i).for_each(|k| kept[k] |= uses(&all[i].1, &all[k].0));
        }
    }
    all.into_iter().zip(kept).filter(|(l, k)| *k && !l.0.starts_with("beat")).map(|(l, _)| l).collect()
}

pub fn instead(title: &str, seen: &str, film: &str, said: &str) -> Option<(String, String)> {
    let mut all = things(seen, film);
    if !film.contains("<world") {
        all.retain(|t| t.drawn.is_some() || !crate::flats::ALL.iter().any(|f| f.0 == t.word || f.1.split(' ').any(|w| w == t.word && PLACES.contains(&w))));
    }
    if !wanted(film, title, &all) {
        return None;
    }
    let world = film.contains("<world");
    if let Some(set) = crate::sets::seen(seen).filter(|_| world && all.len() > 2) {
        all.retain(|t| t.word == "hill" || t.word == "counter" || !set.place.contains(&t.word.as_str()));
    }
    all.truncate(MOST);
    let out = if world { solid(film, seen, &all)? } else { flat(film, seen, &all)? };
    let out: String = out.split_inclusive('\n').filter(|l| {
        let l = l.trim_start();
        !(l.starts_with("<expect ") && !l.contains("#name")) && !(l.starts_with("<note ") && (l.contains("Stand-in.") || l.contains(">Empty place. Meant as:")))
    }).collect();
    let ready: Vec<&str> = all.iter().filter(|t| t.drawn.is_some()).map(|t| t.word.as_str()).collect();
    let open: Vec<&str> = all.iter().filter(|t| t.drawn.is_none() && !folk(&t.word) && out.contains(&format!("data-empty=\"{}\"", t.word))).map(|t| t.word.as_str()).collect();
    let count = beats(seen, 1.0, "").1;
    let first = said.lines().next().unwrap_or("").split(". ").next().unwrap_or("").split(", 3D world").next().unwrap_or("").to_string();
    let plan: String = said.split_inclusive('\n').filter(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit()) && l.contains('–')).collect();
    let text = if world {
        format!("{first}. A FRAME, not a draft: the library lacks the main thing of this brief, so nothing stands in for it.\n  Ready: size, words and their times, the close, light, camera, the place of each thing and beat1 to beat{count}, one for each sentence of the brief.\n  To draw yourself, each in its own marked <group>: {}\n{}{plan}", open.join(", "), if ready.is_empty() { String::new() } else { format!("  From the library, already in: {}\n", ready.join(", ")) })
    } else {
        format!("{first}. A START, the library lacks the main thing of this brief, and nothing stands in for it. All that is there can stay.\n  Ready: a place with light that moves, size, words and their times, the close, and beat1 to beat{count}, one for each sentence of the brief.\n  To draw yourself, each in its own marked <g> with its free room, floor and time: {}\n{}{plan}", open.join(", "), if ready.is_empty() { String::new() } else { format!("  From the library, already in: {}\n", ready.join(", ")) })
    };
    Some((out, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_that_is_taken_over_brings_the_times_it_moves_by() {
        let film = "<let bump=\"1.2\" come_in=\"ramp(t, bump, 2)\" come_in2=\"ramp(t, 3, 4)\"/>";
        let names = |taken: &str| times_of(taken, film).into_iter().map(|l| l.0).collect::<Vec<_>>().join(" ");
        assert_eq!(names("pos=\"{2 + 2.8*(1 - come_in)} 0 0\""), "bump come_in");
        assert_eq!(names("pos=\"{come_in2} 0 0\""), "come_in2");
        assert_eq!(names("pos=\"0 0 0\""), "");
    }

    #[test]
    fn a_thing_that_is_taken_over_is_read_for_where_it_stands() {
        assert_eq!(stands_at("    <group id=\"lantern\" pos=\"{2.41 + 2.8*(1 - come_in)} 0.62 0.35\" turn=\"0 0 0\"><mesh pos=\"9 0 0\"/></group>"), Some(2.41));
        assert_eq!(stands_at("<group id=\"jar\" pos=\"-1.5 0 0\">"), Some(-1.5));
        assert_eq!(stands_at("<group id=\"jar\"><mesh pos=\"9 0 0\"/></group>"), None);
        assert_eq!(stands_at("<group pos=\"{come_in} 0 0\">"), None);
    }

    #[test]
    fn the_things_of_a_brief_are_named_in_their_order() {
        for (seen, want) in [
            ("A trouser knee fills the screen and a tear rips across it. A needle dives in and out, and its red thread pulls the two edges together.", "knee tear needle thread"),
            ("A plain green hill with a small wooden door. The camera goes through the door into darkness, where a little boat with one lantern glides on still black water. As the lantern passes, crystals on the walls and roof wake one after another.", "hill door boat lantern wall"),
            ("A pale fried egg sits on a plate, looking dull. A bottle with a bird on its label tips over it and one fat drop stretches, hangs and falls.", "egg plate bottle bird label drop"),
            ("Two people stand on two cliffs with a wide gap between them. One says \"hola\" and the word drops into place as a single plank.", "people cliff plank"),
            ("A small figure made of soft round shapes climbs hand over hand. It goes again and slaps the top hold. The camera climbs with it.", "figure hold"),
        ] {
            assert_eq!(things(seen, "").iter().map(|t| t.word.as_str()).collect::<Vec<_>>().join(" "), want, "{seen}");
        }
    }
}
