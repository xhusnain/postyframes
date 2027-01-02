use crate::film::Film;
use crate::plot::{Plot, num};
use crate::track;
use std::path::Path;

const TRADES: [&str; 46] = ["baker", "cook", "chef", "barista", "postman", "courier", "messenger", "rider", "cyclist", "keeper", "fisherman", "fisher", "sailor", "captain", "builder", "carpenter", "painter", "artist", "potter", "climber", "hiker", "mechanic", "nurse", "doctor", "librarian", "shopkeeper", "astronaut", "explorer", "camper", "tailor", "florist", "beekeeper", "photographer", "musician", "pianist", "skater", "player", "scientist", "engineer", "clerk", "owner", "designer", "writer", "reader", "dancer", "figure"];
const SEATS: [&str; 6] = ["bicycle", "chair", "armchair", "stool", "bench", "sofa"];
const GO: [&str; 20] = ["walks", "walk", "strolls", "wanders", "arrives", "enters", "comes", "goes", "runs", "hurries", "rushes", "jogs", "approaches", "steps", "passes", "returns", "crosses", "walking", "running", "marches"];
const UP: [&str; 9] = ["climbs", "climb", "jumps", "hops", "leaps", "stands", "balances", "mounts", "gets"];
const SIT: [&str; 7] = ["sits", "sit", "sitting", "seated", "rests", "relaxes", "settles"];
const RIDE: [&str; 6] = ["rides", "ride", "riding", "cycles", "pedals", "cycling"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Deed {
    Go,
    Up,
    Sit,
    Ride,
}

#[derive(Debug)]
struct Beat {
    deed: Deed,
    to: Option<String>,
    at: f64,
}

struct Part {
    beats: Vec<Beat>,
    word: String,
    left: Vec<String>,
}

type Bounds = ([f64; 3], [f64; 3]);

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

pub fn human(w: &str) -> bool {
    crate::actor::human(w) || TRADES.contains(&w)
}

fn span(said: &str) -> Option<(f64, f64, usize)> {
    let head = said.split_once(':')?.0;
    let n: Vec<f64> = head.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|v| v.trim_matches('.').parse().ok()).collect();
    let plain = head.chars().all(|c| c.is_ascii_digit() || " .-–—".contains(c)) || head.to_lowercase().split(|c: char| !c.is_alphabetic()).all(|w| ["", "to", "s", "sec", "seconds", "second", "from"].contains(&w));
    (plain && n.len() == 2 && n[1] > n[0]).then(|| (n[0], n[1], head.len() + 1))
}

fn sentences(seen: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let all: Vec<char> = seen.chars().collect();
    for (i, c) in all.iter().enumerate() {
        let ends = matches!(c, ';' | '\n' | '!') || *c == '.' && all.get(i + 1).is_none_or(|n| n.is_whitespace());
        if ends { out.push(String::new()) } else { out.last_mut().unwrap().push(*c) }
    }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn read(seen: &str, long: f64, cast: &[(String, Vec<String>)]) -> Option<Part> {
    let all = sentences(seen);
    let mut part = Part { beats: vec![], word: String::new(), left: vec![] };
    let mut now = (0.0, long);
    let mut last: Option<String> = None;
    let untimed = !all.iter().any(|s| span(s).is_some());
    for (i, said) in all.iter().enumerate() {
        let body = match span(said) {
            Some((a, b, cut)) => {
                now = (a, b);
                &said[cut..]
            }
            None => said.as_str(),
        };
        if untimed {
            now = (long * i as f64 / all.len() as f64, long * (i + 1) as f64 / all.len() as f64);
        }
        let clauses: Vec<Vec<String>> = body.replace(" and ", ", ").replace(" then ", ", ").split(',').map(words).filter(|c| !c.is_empty()).collect();
        let mut on = false;
        for (k, c) in clauses.iter().enumerate() {
            let verb = c.iter().enumerate().find_map(|(j, w)| {
                let w = w.as_str();
                let noun = j > 0 && matches!(c[j - 1].as_str(), "the" | "a" | "an" | "two" | "three" | "four" | "five" | "of" | "its" | "their" | "his" | "her");
                let deed = if RIDE.contains(&w) { Deed::Ride } else if SIT.contains(&w) { Deed::Sit } else if UP.contains(&w) { Deed::Up } else if GO.contains(&w) { Deed::Go } else { return None };
                (!noun).then_some((j, deed))
            });
            let named = c.iter().position(|w| if part.word.is_empty() { human(w) } else { *w == part.word }).filter(|j| c.get(j + 1).is_none_or(|n| n != "s") && (*j == 0 || !matches!(c[j - 1].as_str(), "no" | "without" | "every" | "for")));
            let again = !part.word.is_empty() && c.iter().take(2).any(|w| matches!(w.as_str(), "he" | "she" | "they"));
            on = named.is_some_and(|j| verb.is_none_or(|v| j < v.0)) || again || on && verb.is_some_and(|v| v.0 <= 1);
            let met = c.iter().enumerate().filter(|(j, _)| verb.is_none_or(|v| *j > v.0)).find_map(|(_, w)| cast.iter().find(|t| t.1.iter().any(|n| n == w || w.strip_suffix('s') == Some(n))).map(|t| t.0.clone()));
            if on {
                if part.word.is_empty() {
                    part.word = c[named.unwrap_or(0)].clone();
                }
                let seat = |id: &String| cast.iter().any(|t| t.0 == *id && SEATS.contains(&t.1[0].as_str()));
                match verb {
                    None => part.left.push(c.join(" ")),
                    Some((j, deed)) => {
                        let to = met.clone().or_else(|| last.clone().filter(|l| c[j..].iter().any(|w| w == "it") || c[j..].iter().any(|w| matches!(w.as_str(), "on" | "off" | "down")) && seat(l)));
                        let deed = match deed {
                            Deed::Up if to.as_ref().is_some_and(&seat) && !c.iter().any(|w| w == "stands") => Deed::Sit,
                            Deed::Sit | Deed::Ride if !to.as_ref().is_some_and(&seat) => Deed::Go,
                            d => d,
                        };
                        let at = now.0 + (now.1 - now.0) * k as f64 / clauses.len() as f64;
                        if deed == Deed::Up && to.is_none() {
                            part.left.push(c.join(" "));
                        } else if part.beats.last().is_none_or(|b: &Beat| b.to != to || deed != Deed::Go && b.deed == Deed::Go) {
                            part.beats.push(Beat { deed, to, at });
                        }
                        if c.iter().any(|w| matches!(w.as_str(), "steps" | "stairs" | "ladder")) && met.is_none() && deed != Deed::Up {
                            part.left.push(c.join(" "));
                        }
                    }
                }
            }
            last = c.iter().rev().find_map(|w| cast.iter().find(|t| t.1.contains(w)).map(|t| t.0.clone())).or(last);
        }
    }
    let sits = |b: &Beat| matches!(b.deed, Deed::Sit | Deed::Ride);
    for i in (1..part.beats.len()).rev() {
        let (a, b) = (&part.beats[i - 1], &part.beats[i]);
        if a.deed == Deed::Go && (sits(b) || b.deed == Deed::Up) && (a.to.is_none() || a.to == b.to) {
            part.beats[i].at = a.at;
            part.beats.remove(i - 1);
        }
    }
    (!part.word.is_empty()).then_some(part)
}

fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_once(&format!(" {key}=\""))?.1.split('"').next()
}

fn bounds(film: &Film, id: &str, t: f64) -> Option<Bounds> {
    let c = track::clouds(film, track::find(film, &format!("#{id}"), 0)?, t).concat();
    (!c.is_empty()).then(|| track::bounds(&c))
}

fn room(boxes: &[Bounds], from: [f64; 3], to: [f64; 3]) -> f64 {
    (0..=16).flat_map(|i| {
        let k = i as f64 / 16.0;
        let p = [0, 2].map(|c| from[c] + (to[c] - from[c]) * k);
        boxes.iter().map(move |b| {
            let (x, z) = ((b.0[0] - p[0]).max(p[0] - b.1[0]), (b.0[2] - p[1]).max(p[1] - b.1[2]));
            if x > 0.0 && z > 0.0 { x.hypot(z) } else { x.max(z) }
        })
    }).fold(f64::MAX, f64::min)
}

fn later(text: &str, film: &Film, id: &str, least: f64) -> Option<String> {
    let go = track::life(film, track::find(film, &format!("#{id}"), 0)?).goes.first().copied().filter(|g| !g.open && g.from < least)?;
    let pos = value(text.lines().find(|l| value(l, "id") == Some(id))?, "pos")?;
    let held = text.lines().find(|l| l.trim_start().starts_with("<let "))?;
    let name = held.split_whitespace().filter_map(|w| w.split_once("=\"")).map(|w| w.0).find(|n| pos.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == *n))?;
    let was = value(held, name)?;
    let (head, rest) = was.split_once("(t, ")?;
    let (times, tail) = rest.split_once(')')?;
    let by = least - times.split(", ").next()?.parse().unwrap_or(go.from);
    let goal = times.split(", ").nth(1).and_then(|v| v.parse::<f64>().ok()).filter(|b| *b > least + 2.0);
    if goal.is_none() && go.to + by > film.scenes[0].dur * 0.75 {
        return None;
    }
    let moved: Vec<String> = times.split(", ").enumerate().map(|(i, v)| if let Some(b) = goal.filter(|_| i == 1) { Some(num(b)) } else { match v.rsplit_once(" + ") {
        Some((a, b)) => b.parse::<f64>().ok().map(|b| format!("{a} + {}", num(b + by))),
        None => v.parse::<f64>().ok().map(|v| num(v + by)),
    } }).collect::<Option<_>>()?;
    Some(text.replacen(held, &held.replacen(&format!(" {name}=\"{was}\""), &format!(" {name}=\"{head}(t, {}){tail}\"", moved.join(", ")), 1), 1))
}

struct Place {
    id: String,
    pos: String,
    from: usize,
    to: usize,
}

fn kept(text: &str) -> Option<Place> {
    text.match_indices(" data-empty=\"").find_map(|(i, k)| {
        let id = text[i + k.len()..].split('"').next()?.to_string();
        if !human(id.rsplit('-').next()?) {
            return None;
        }
        let from = text[..i].rfind(&format!("    <group id=\"{id}\""))?;
        let to = i + text[i..].find("</group></group>\n")? + "</group></group>\n".len();
        let pos = value(text[from..].lines().next()?, "pos")?.to_string();
        Some(Place { id, pos, from, to })
    })
}

fn bare(text: &str, place: &Place) -> String {
    let cut = format!("{}{}", &text[..place.from], &text[place.to..]);
    let note = cut.find(&format!("  <note for=\"#{}\">", place.id));
    match note.and_then(|i| cut[i..].find("</note>\n").map(|j| (i, i + j + 8))) {
        Some((i, j)) => format!("{}{}", &cut[..i], &cut[j..]),
        None => cut,
    }
}

fn hands(seen: &str, word: &str, cast: &[(String, Vec<String>)]) -> (Option<String>, bool) {
    let (mut on, mut held, mut waves) = (false, None, false);
    for c in sentences(seen).iter().flat_map(|s| s.replace(" and ", ", ").split(',').map(words).collect::<Vec<_>>()) {
        let v = c.iter().position(|w| matches!(w.as_str(), "holds" | "holding" | "carries" | "carrying" | "waves" | "waving" | "lifts" | "shows"));
        let who = c.iter().position(|w| w == word || matches!(w.as_str(), "he" | "she" | "they"));
        on = who.is_some_and(|i| v.is_none_or(|v| i < v)) || on && v.is_some_and(|v| v <= 1);
        let Some(v) = v.filter(|_| on) else { continue };
        if c[v].starts_with("wav") {
            waves = true;
        } else if held.is_none() {
            let end = (v + 1..c.len()).find(|i| matches!(c[*i].as_str(), "over" | "above" | "in" | "near" | "beside" | "next" | "to" | "on")).unwrap_or(c.len());
            held = c[v + 1..end].iter().find_map(|w| cast.iter().find(|t| t.1.contains(w)).map(|t| t.0.clone()));
        }
    }
    (held, waves)
}

pub fn enter(text: String, seen: &str, plot: &mut Plot, out: &Path) -> (String, String) {
    let same = |text: String, said: String| (text, said);
    if !text.contains("<world") || text.contains("<person") || text.contains("does=\"") {
        return same(text, String::new());
    }
    let solids = crate::things::solids();
    let cast: Vec<(String, Vec<String>)> = text.lines().filter(|l| l.trim_start().starts_with("<thing ")).filter_map(|l| {
        let (name, id) = (value(l, "name")?, value(l, "id")?);
        let also = if name == "bicycle" { vec!["bike".to_string()] } else if name == "gift" && seen.to_lowercase().contains("gift box") { vec!["box".to_string()] } else { vec![] };
        let parts = name.split('-').next_back().filter(|p| *p != name).map(str::to_string);
        solids.iter().any(|s| s.name == name).then(|| (id.to_string(), [name.to_string()].into_iter().chain(also).chain(parts).collect()))
    }).collect();
    let Ok((film, _)) = crate::film::read(&text, out) else { return same(text, String::new()) };
    let Some(part) = read(seen, film.scenes[0].dur, &cast) else { return same(text, String::new()) };
    let spot = kept(&text);
    let word = spot.as_ref().map_or(part.word.clone(), |p| p.id.clone());
    let lacks = format!("  The brief shows a {word}, and the draft has none: <person id=\"{word}\" goes=\"-2 0 1, #thing at 1s, sit #chair at 3s\"/> in the <world> walks, climbs and sits (`postyframes things person`)\n");
    if part.beats.is_empty() && spot.is_none() {
        return same(text, lacks);
    }
    let hero = plot.hero.trim_start_matches('#').to_string();
    let own = spot.as_ref().is_some_and(|p| p.id == hero);
    let named = |sits: bool| part.beats.iter().filter(|b| !sits || matches!(b.deed, Deed::Sit | Deed::Ride)).find_map(|b| b.to.clone());
    let first = named(false).unwrap_or(hero.clone());
    let scale = named(true).unwrap_or(first.clone());
    let Some(box_) = bounds(&film, &first, 0.0).or_else(|| bounds(&film, &hero, 0.0)).or_else(|| {
        let at: Vec<f64> = spot.as_ref()?.pos.split(' ').filter_map(|v| v.parse().ok()).collect();
        let [x, y, z] = *at.first_chunk::<3>()?;
        Some(([x - 0.4, y, z - 0.3], [x + 0.4, y + 2.3, z + 0.3]))
    }) else { return same(text, lacks) };
    let measure = bounds(&film, &scale, 0.0).unwrap_or(box_);
    let kind = cast.iter().find(|c| c.0 == scale).map_or("", |c| c.1[0].as_str());
    let high = measure.1[1] - measure.0[1];
    let tall = match kind {
        "bicycle" => high * 1.68,
        "chair" => high * 1.75,
        "armchair" | "bench" | "sofa" => high * 1.9,
        "stool" => high * 2.3,
        "table" | "desk" => high * 2.2,
        "car" | "van" => high * 1.1,
        "house" | "shop" | "building" | "tree" | "lighthouse" | "tower" => high * 0.45,
        _ if scale == word => 2.3,
        _ => high.clamp(1.1, 2.2),
    }.clamp(0.7, 2.6);
    let (text, film) = match part.beats.iter().enumerate().find(|(_, b)| matches!(b.deed, Deed::Sit | Deed::Ride)) {
        Some((i, b)) if b.deed == Deed::Sit => {
            let need = 0.4 + (tall / 1.75).sqrt() * (2.9 + 1.5 * i as f64);
            b.to.as_ref().and_then(|id| later(&text, &film, id, need)).and_then(|t| crate::film::read(&t, out).ok().map(|f| (t, f.0))).unwrap_or((text, film))
        }
        _ => (text, film),
    };
    let moves = |id: &str| track::find(&film, &format!("#{id}"), 0).and_then(|w| track::life(&film, w).goes.first().copied()).filter(|g| !g.open).map(|g| g.from);
    let others = |but: &str, t: f64| -> Vec<Bounds> { cast.iter().filter(|c| c.0 != but).filter_map(|c| bounds(&film, &c.0, t)).collect() };
    let wordy = text.contains("clear=\"left");
    let beside = |id: &str, t: f64, side: f64| {
        let b = bounds(&film, id, t).unwrap_or(box_);
        [(b.0[0] + b.1[0]) / 2.0 + side * ((b.1[0] - b.0[0]) / 2.0 + tall * 0.32), 0.0, b.1[2].max(0.0) + tall * 0.12]
    };
    let start = |id: &str| {
        let b = bounds(&film, id, 0.0).unwrap_or(box_);
        let to = [(b.0[0] + b.1[0]) / 2.0, 0.0, b.1[2] + tall * 0.3];
        let side = if wordy { 1.0 } else { -1.0 };
        let front = [[0.5, 1.5], [-0.5, 1.5]].map(|[x, z]| [to[0] + x * side * tall, 0.0, to[2] + z * tall]);
        let tries: Vec<[f64; 3]> = [1.4, 1.1].into_iter().flat_map(|far| [side, -side].into_iter().flat_map(move |s| [0.1, 0.5, 1.0].map(|z| [to[0] + s * far * tall, 0.0, to[2] + z * tall]))).chain(front).collect();
        let near = others(id, 0.0);
        tries.iter().copied().rev().map(|p| (room(&near, p, to).min(tall * 0.16), p)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or(tries[0], |x| x.1)
    };
    let place = |p: [f64; 3]| format!("{} {} {}", num(p[0]), num(p[1]), num(p[2]));
    let pace = (tall / 1.75).sqrt();
    let mut goes: Vec<String> = vec![];
    let mut did: Vec<String> = vec![];
    let mut left = part.left.clone();
    let mut busy = 0.0_f64;
    let mut sat: Option<String> = None;
    for b in &part.beats {
        if own && b.to.is_none() && b.deed != Deed::Go {
            continue;
        }
        let id = b.to.clone().unwrap_or(hero.clone());
        if sat.as_ref() == Some(&id) {
            continue;
        }
        let need = pace * match b.deed { Deed::Sit | Deed::Ride => 2.9, _ => 1.5 };
        let sits = matches!(b.deed, Deed::Sit | Deed::Ride);
        let gone = moves(&id).filter(|_| sits);
        let at = if goes.is_empty() && b.at < film.scenes[0].dur * 0.4 { 0.3 } else { b.at.max(busy).max(0.3) };
        let at = gone.map_or(at, |g| at.min(g - need - 0.1));
        if b.deed == Deed::Up {
            let inside = bounds(&film, &id, at + need).is_none_or(|a| {
                let mid = [(a.0[0] + a.1[0]) / 2.0, (a.0[2] + a.1[2]) / 2.0];
                others(&id, at + need).iter().any(|o| o.1[1] > a.1[1] + 0.05 && mid[0] > o.0[0] - tall * 0.15 && mid[0] < o.1[0] + tall * 0.15 && mid[1] > o.0[2] - tall * 0.15 && mid[1] < o.1[2] + tall * 0.15)
            });
            if inside {
                left.push(format!("gets onto #{id}"));
                continue;
            }
        }
        if sits && (goes.is_empty() && b.deed == Deed::Ride || at < busy.max(0.1)) {
            if goes.len() > 1 {
                continue;
            }
            goes = vec![format!("sit #{id}")];
            did.push(format!("sits on #{id} from the start"));
            sat = Some(id);
            continue;
        }
        if goes.is_empty() {
            goes.push(place(start(&id)));
        }
        let to = match b.deed {
            Deed::Go if id == word => spot.as_ref().map_or(String::new(), |p| p.pos.clone()),
            Deed::Go => {
                let side = if goes[0].split(' ').next().and_then(|x| x.parse::<f64>().ok()).is_some_and(|x| x > bounds(&film, &id, at).map_or(0.0, |b| (b.0[0] + b.1[0]) / 2.0)) { 1.0 } else { -1.0 };
                place(beside(&id, at + need, side))
            }
            Deed::Up => format!("#{id}"),
            _ => format!("sit #{id}"),
        };
        goes.push(format!("{to} at {}s", num(at)));
        did.push(match b.deed {
            Deed::Go if id == word => format!("walks in at {} s", num(at)),
            Deed::Go => format!("walks to #{id} at {} s", num(at)),
            Deed::Up => format!("gets onto #{id} at {} s", num(at)),
            _ => format!("sits down on #{id} at {} s", num(at)),
        });
        sat = sits.then_some(id);
        busy = at + need;
    }
    if goes.is_empty() && spot.is_none() {
        return same(text, lacks);
    }
    let (held, waves) = hands(seen, &part.word, &cast);
    let mut text = text;
    let mut arms = String::new();
    let stands = goes.is_empty();
    let pos: Vec<f64> = spot.as_ref().map_or(vec![], |p| p.pos.split(' ').filter_map(|v| v.parse().ok()).collect());
    if let Some([x, y, z]) = pos.first_chunk::<3>().copied().filter(|_| stands) {
        if let Some((id, b)) = held.as_ref().and_then(|id| Some((id, bounds(&film, id, 0.0)?))) {
            let line = text.lines().find(|l| value(l, "id") == Some(id)).unwrap_or("").to_string();
            let long = (0..3).map(|c| b.1[c] - b.0[c]).fold(0.0, f64::max);
            let k = (tall * 0.34 / long).min(1.0);
            let old = value(&line, "scale").map_or(Some(1.0), |v| v.parse::<f64>().ok());
            if let (Some(old), Some(was), true) = (old, value(&line, "pos"), moves(id).is_none() && !line.contains("lands=")) {
                let side = if (b.0[0] + b.1[0]) / 2.0 < x { -1.0 } else { 1.0 };
                let low = b.0[1].max(0.0);
                let new = line.replacen(&format!(" pos=\"{was}\""), &format!(" pos=\"{} {} {}\"", num(x + side * tall * 0.2), num(y + tall * 0.36 - low * k), num(z + tall * 0.24)), 1).replace(&format!(" scale=\"{}\"", num(old)), "");
                text = text.replacen(&line, &new.replacen("/>", &format!(" scale=\"{}\"/>", num(old * k)), 1), 1);
                arms += &format!(" {}=\"#{id}\"", if side < 0.0 { "right-hand" } else { "left-hand" });
                did.push(format!("holds #{id}"));
            }
        }
        if waves {
            let (hand, side) = if arms.contains("left-hand") { ("right-hand", -1.0) } else { ("left-hand", 1.0) };
            arms += &format!(" {hand}=\"{{{} + {}*sin(t*7)}} {} {}\"", num(x + side * tall * 0.27), num(tall * 0.05), num(y + tall * 0.82), num(z + tall * 0.08));
            did.push("waves".into());
        }
    } else {
        left.extend(held.iter().map(|h| format!("holds #{h}")).chain(waves.then(|| "waves".to_string())));
    }
    left = left.into_iter().map(|l| l.strip_prefix("moves ").map_or(l.clone(), str::to_string)).filter(|l| {
        let has = |k: &[&str]| l.split(' ').any(|w| k.contains(&w));
        !(stands && has(&["stands", "waits"]) || did.iter().any(|d| d.starts_with("holds")) && has(&["holds", "holding"]) || did.iter().any(|d| d == "waves") && has(&["waves", "waving"]))
    }).collect();
    if stands && did.is_empty() {
        did.push("stands there".into());
    }
    if let Some(p) = spot.as_ref() {
        text = kept(&text).map_or(text.clone(), |now| bare(&text, &Place { id: p.id.clone(), ..now }));
    }
    let text = text;
    let look = if crate::actor::woman(&part.word) { " look=\"bun\"" } else { "" };
    let way = if stands { format!("pos=\"{}\"", spot.as_ref().map_or("0 0 0", |p| &p.pos)) } else { format!("goes=\"{}\"", goes.join(", ")) };
    let line = format!("    <person id=\"{word}\" {way}{arms} size=\"{}\" face=\"smile\"{look}/>\n", num(tall));
    let Some(i) = text.find("    <shot ") else { return same(text, lacks) };
    let mut made = format!("{}{line}{}", &text[..i], &text[i..]);
    let shots = text.lines().filter(|l| l.trim_start().starts_with("<shot ")).count();
    for (k, l) in text.lines().filter(|l| l.trim_start().starts_with("<shot ")).enumerate() {
        if let Some(on) = value(l, "on") {
            if on.split_whitespace().any(|o| o == word) {
                continue;
            }
            let close = sat.as_ref().filter(|s| k + 1 < shots && on.split_whitespace().any(|o| o == s.as_str()));
            let high = value(l, "height").and_then(|h| h.parse::<f64>().ok()).filter(|h| *h > 16.0);
            let level = high.map_or(l.to_string(), |h| l.replacen(&format!(" height=\"{}\"", num(h)), " height=\"13\"", 1));
            made = made.replacen(l, &level.replacen(&format!(" on=\"{on}\""), &format!(" on=\"{} {word}\"", close.map_or(on, |s| s)), 1), 1);
        }
    }
    match crate::film::read(&made, out) {
        Ok((_, bad)) if !bad.iter().any(|p| p.error && p.code != "cause") => {
            if !stands {
                plot.moved.push(format!("#{word}"));
            }
            let left = if left.is_empty() { String::new() } else { format!(". Not in the draft yet: {}", left.iter().map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(", ")) };
            (made, format!("  The {word} is a <person>: {}{left}. `postyframes things person` has clothes, faces and what hands do\n", did.join(", ")))
        }
        _ => same(text, lacks),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(seen: &str) -> Option<(String, Vec<(Deed, Option<String>, f64)>)> {
        let cast: Vec<(String, Vec<String>)> = [("bicycle", vec!["bicycle", "bike"]), ("chair", vec!["chair"]), ("table", vec!["table"])].into_iter().map(|(i, n)| (i.to_string(), n.into_iter().map(str::to_string).collect())).collect();
        read(seen, 8.0, &cast).map(|p| (p.word, p.beats.into_iter().map(|b| (b.deed, b.to, b.at)).collect()))
    }

    #[test]
    fn who_does_what_on_which_thing_is_read_from_the_brief() {
        let some = |s: &str| Some(s.to_string());
        let (who, beats) = told("0 to 4 s: A baker walks to a red bicycle.\n4 to 8 s: The baker sits down on the bike and rides off.").unwrap();
        assert_eq!((who.as_str(), beats), ("baker", vec![(Deed::Sit, some("bicycle"), 0.0)]));
        let (who, beats) = told("A lamp glows. A woman comes in and sits on the chair.").unwrap();
        assert_eq!((who.as_str(), beats), ("woman", vec![(Deed::Sit, some("chair"), 4.0)]));
        let (_, beats) = told("The bicycle waits on a ledge. The small figure hops on and rings the bell.").unwrap();
        assert_eq!(beats, vec![(Deed::Sit, some("bicycle"), 4.0)]);
        assert!(told("A cup slides in and stops beside the table.").is_none());
        assert!(told("The steps of the house are lit, a shoe for every runner.").is_none());
    }
}
