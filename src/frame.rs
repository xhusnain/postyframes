use crate::meant::{COUNTS, phrase};
use std::fmt::Write;

const NONE: [&str; 93] = [
    "camera", "light", "beam", "day", "night", "water", "word", "name", "screen", "frame", "picture", "scene", "colour", "color", "end", "ending", "top", "bottom", "side", "ground", "sky", "close", "one", "middle", "background",
    "title", "line", "text", "logo", "letter", "headline", "time", "way", "edge", "air", "front", "back", "left", "right", "center", "centre", "moment", "second", "shadow", "film", "view", "shape", "form", "movement", "glow", "brand", "viewer",
    "off", "another", "evening", "morning", "snap", "shake", "meet", "swing", "turn", "pace", "floor", "table", "desk", "shelf", "app", "world", "advert", "video", "clip", "question", "price", "address", "brief", "viewer", "double", "whole", "little", "gap", "darkness", "silence", "distance", "first", "last", "next", "rest", "other", "place", "thing", "start", "beginning", "bit",
];
const PEOPLE: [&str; 20] = ["person", "people", "man", "men", "woman", "women", "girl", "boy", "child", "children", "figure", "character", "climber", "runner", "walker", "worker", "customer", "friend", "friends", "human"];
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
        let word = singular(&last);
        let counted = COUNTS.contains(&said[0].as_str()) && !last.ends_with('s');
        (!verb && !counted && word.len() > 2 && word.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !NONE.contains(&word.as_str())).then_some(word)
    }).collect()
}

fn told(seen: &str) -> Vec<String> {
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

fn wanted(film: &str, title: &str, all: &[Thing]) -> bool {
    let named = title.split_once('(').and_then(|t| t.1.split([')', ' ']).rfind(|w| !w.is_empty())).map(|w| singular(&w.to_lowercase()));
    if named.is_some_and(|w| library(&w, film).is_some() || built(&w, film).is_some()) {
        return false;
    }
    let own = film.contains("<thing name=\"camera\"") || film.contains("<model ") || film.contains("<person ") || film.contains("<world") && !film.contains("<thing ") && !film.contains("data-stand-in") && all.iter().all(|t| t.line.is_none());
    let place = |t: &&Thing| crate::sets::stands(&t.word).is_some();
    if !film.contains("<world") && all.iter().any(|t| place(&t)) && all.iter().find(|t| !place(t)).is_some_and(|t| t.drawn.is_some()) {
        return false;
    }
    let there = |t: &Thing| t.drawn.is_some() || film.contains(&format!(" id=\"{}", t.word)) || film.contains(&format!("data-stand-in=\"{}", t.word));
    let drawn = all.iter().filter(|t| there(t)).count();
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

fn flat(film: &str, seen: &str, all: &[Thing]) -> Option<String> {
    let (from, to, _) = between(film, "<svg id=\"stage\"", "</svg>")?;
    let size: Vec<f64> = film[..from].rsplit("viewBox=\"").next()?.split('"').next()?.split(' ').filter_map(|v| v.parse().ok()).collect();
    let [_, _, w, h] = size[..] else { return None };
    let main = number(film.split("<scene ").nth(1)?, "duration")?;
    let ink = film.split("color: #").nth(1)?.split([' ', ';', '}']).next()?;
    let hue = film.split("--accent: ").nth(1).and_then(|s| s.split([' ', ';', '}']).next()).unwrap_or("#888888");
    let cols = ((all.len() as f64 * w / h).sqrt().ceil() as usize).clamp(1, all.len());
    let rows = all.len().div_ceil(cols);
    let (cw, ch) = (w / cols as f64, h / rows as f64);
    let (mut s, _) = beats(seen, main, "      ");
    for (i, t) in all.iter().enumerate() {
        let (x, y) = (cw * (i % cols) as f64, ch * (i / cols) as f64);
        let side = cw.min(ch) * 0.84;
        if let Some(name) = &t.drawn {
            let _ = writeln!(s, "      <thing name=\"{name}\" id=\"{}\" x=\"{:.0}\" y=\"{:.0}\" size=\"{side:.0}\" colors=\"{hue} #{ink} #fff8ee #1c1c24\"/>", t.word, x + cw / 2.0, y + ch / 2.0);
        } else if PEOPLE.contains(&t.word.as_str()) {
            let _ = writeln!(s, "      <person id=\"{}\" x=\"{:.0}\" y=\"{:.0}\" size=\"{:.0}\" does=\"stand\"/>", t.word, x + cw / 2.0, y + ch * 0.94, ch * 0.84);
        } else {
            let (bw, bh) = (cw * 0.84, ch * 0.84);
            let _ = writeln!(s, "      <g id=\"{0}\" data-empty=\"{0}\" transform=\"translate({1:.0} {2:.0})\" style=\"animation: fade 0.5s {3:.1}s both\"> <!-- {0}: draw it here, in 0 0 {bw:.0} {bh:.0}, then take out data-empty and the dashes -->\n        <rect width=\"{bw:.0}\" height=\"{bh:.0}\" rx=\"24\" fill=\"none\" stroke=\"#{ink}\" stroke-width=\"4\" stroke-dasharray=\"18 14\" opacity=\"0.5\"/>\n      </g>", t.word, x + cw * 0.08, y + ch * 0.08, comes(seen, main, t));
        }
    }
    let mut out = format!("{}\n{s}    {}", &film[..from], &film[to..]);
    if let Some((a, b, _)) = between(&out, "<svg id=\"grounds\"", "</svg>") {
        let a = out[..a].rfind("<svg")?;
        out.replace_range(out[..a].rfind('\n')?..b + 6, "");
    }
    if let Some((a, b, _)) = between(&out, "<ending ", "</ending>") {
        out.replace_range(a..b, "");
    }
    let out = out.replace("open #stage 0.6s", "cut").replace("wipe 0.6s", "cut");
    Some(if out.contains(" alive=") { out } else { out.replacen(" fps=\"30\"", " fps=\"30\" alive=\"yes\"", 1) }.replacen("<scene id=\"main\"", "<scene id=\"main\" camera=\"1.06\"", 1))
}

fn solid(film: &str, seen: &str, all: &[Thing]) -> Option<String> {
    let (from, to, inner) = between(film, "<world", "</world>")?;
    let dur = number(film.split("<scene ").nth(1)?, "duration")?;
    let main = dur - (dur * 0.24).clamp(2.4, 3.4);
    let ground = film.split("background: #").nth(1)?.split([' ', ';', '}']).next()?;
    let place = crate::sets::seen(seen).and_then(|_| inner.lines().find(|l| l.contains("<set ")).map(str::to_string));
    let (mut s, _) = beats(seen, main, "    ");
    let _ = writeln!(s, "{}", place.unwrap_or(format!("    <mesh id=\"ground\" shape=\"plane\" size=\"40 1 40\" color=\"#{ground}\"/>")));
    let wide = (all.len() as f64 - 1.0) / 2.0;
    for (i, t) in all.iter().enumerate() {
        let x = (i as f64 - wide) * 1.5;
        if let Some(line) = &t.line {
            let _ = writeln!(s, "{line}");
        } else if let Some(name) = &t.drawn {
            let _ = writeln!(s, "    <thing name=\"{name}\" id=\"{}\" pos=\"{x:.2} 0 0\"/>", t.word);
        } else if PEOPLE.contains(&t.word.as_str()) {
            let _ = writeln!(s, "    <person id=\"{}\" pos=\"{x:.2} 0 0\"/> <!-- say where its hands and feet go: right-hand=\"#thing\" left-foot=\"0.3 0.5 0\" -->", t.word);
        } else {
            let _ = writeln!(s, "    <group id=\"{0}\" data-empty=\"{0}\" pos=\"{x:.2} 0 0\"> <!-- {0}: build it here, standing on y 0, then take out data-empty and the glass box -->\n      <mesh shape=\"box\" size=\"1.2 1.4 1.2\" pos=\"0 0.7 0\" color=\"#9aa4b2\" opacity=\"0.35\"/>\n    </group>", t.word);
        }
    }
    let ids = all.iter().map(|t| t.word.as_str()).collect::<Vec<_>>();
    let _ = write!(s, "    <shot on=\"{}\" move=\"approach\" by=\"24\" angle=\"-16\" height=\"12\" clear=\"top\" fill=\"0.95\"/>\n    <shot at=\"{:.1}s\" time=\"1.3\" on=\"{}\" move=\"orbit\" by=\"-24\" angle=\"18\" height=\"14\" clear=\"top\" fill=\"0.8\"/>\n    <shot at=\"{main:.1}s\" time=\"1.3\" on=\"{}\" move=\"rise\" by=\"18\" angle=\"0\" height=\"14\" clear=\"top\" fill=\"0.95\"/>\n  ", ids.join(" "), main / 2.0, ids[0], ids.join(" "));
    Some(format!("{}\n{s}{}", &film[..from], &film[to..]))
}

pub fn instead(title: &str, seen: &str, film: &str, said: &str) -> Option<(String, String)> {
    let mut all = things(seen, film);
    if !wanted(film, title, &all) {
        return None;
    }
    all.truncate(MOST);
    let world = film.contains("<world");
    let out = if world { solid(film, seen, &all)? } else { flat(film, seen, &all)? };
    let out: String = out.split_inclusive('\n').filter(|l| {
        let l = l.trim_start();
        !(l.starts_with("<expect ") && !l.contains("#name")) && !(l.starts_with("<note ") && l.contains("Stand-in."))
    }).collect();
    let ready: Vec<&str> = all.iter().filter(|t| t.drawn.is_some()).map(|t| t.word.as_str()).collect();
    let open: Vec<&str> = all.iter().filter(|t| t.drawn.is_none() && !PEOPLE.contains(&t.word.as_str())).map(|t| t.word.as_str()).collect();
    let count = beats(seen, 1.0, "").1;
    let first = said.lines().next().unwrap_or("").split(". ").next().unwrap_or("").split(", 3D world").next().unwrap_or("").to_string();
    let plan: String = said.split_inclusive('\n').filter(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit()) && l.contains('–')).collect();
    let text = format!("{first}. A FRAME, not a draft: the library lacks the main thing of this brief, so nothing stands in for it.\n  Ready: size, words and their times, the close, {}the place of each thing and beat1 to beat{count}, one for each sentence of the brief.\n  To draw yourself, each in its own marked <{}>: {}\n{}{plan}", if world { "light, camera, " } else { "" }, if world { "group" } else { "g" }, open.join(", "), if ready.is_empty() { String::new() } else { format!("  From the library, already in: {}\n", ready.join(", ")) });
    Some((out, text))
}

#[cfg(test)]
mod tests {
    use super::*;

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
