use crate::film::Film;
use crate::plot::{Plot, num};
use crate::track;
use std::path::Path;

const TRADES: [&str; 56] = ["baker", "cook", "chef", "barista", "postman", "courier", "messenger", "rider", "cyclist", "keeper", "fisherman", "fisher", "sailor", "captain", "builder", "carpenter", "painter", "artist", "potter", "climber", "hiker", "mechanic", "nurse", "doctor", "librarian", "shopkeeper", "astronaut", "explorer", "camper", "tailor", "florist", "beekeeper", "photographer", "musician", "pianist", "skater", "player", "scientist", "engineer", "clerk", "owner", "designer", "writer", "reader", "dancer", "figure", "mover", "goalkeeper", "firefighter", "diver", "gymnast", "acrobat", "repairer", "clockmaker", "glassblower", "helper"];
const SEATS: [&str; 6] = ["bicycle", "chair", "armchair", "stool", "bench", "sofa"];
const GO: [&str; 20] = ["walks", "walk", "strolls", "wanders", "arrives", "enters", "comes", "goes", "runs", "hurries", "rushes", "jogs", "approaches", "steps", "passes", "returns", "crosses", "walking", "running", "marches"];
const UP: [&str; 9] = ["climbs", "climb", "jumps", "hops", "leaps", "stands", "balances", "mounts", "gets"];
const SIT: [&str; 7] = ["sits", "sit", "sitting", "seated", "rests", "relaxes", "settles"];
const RIDE: [&str; 6] = ["rides", "ride", "riding", "cycles", "pedals", "cycling"];

const ACTS: [(&str, &str); 22] = [("dives", "dive"), ("dive", "dive"), ("lunges", "dive"), ("plunges", "dive"), ("falls", "fall"), ("slips", "fall"), ("tumbles", "fall"), ("topples", "fall"), ("trips", "fall"), ("collapses", "fall"), ("lies", "lie"), ("lie", "lie"), ("lying", "lie"), ("kneels", "kneel"), ("kneel", "kneel"), ("kneeling", "kneel"), ("crouches", "kneel"), ("squats", "kneel"), ("ducks", "kneel"), ("hangs", "hang"), ("hang", "hang"), ("dangles", "hang")];
const CATCH: [&str; 4] = ["catches", "catch", "grabs", "saves"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Deed {
    Act(&'static str),
    Go,
    Up,
    Sit,
    Ride,
    By(Where),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Where {
    Behind,
    Front,
    Beside,
}

#[derive(Debug)]
struct Beat {
    deed: Deed,
    to: Option<String>,
    at: f64,
    still: bool,
    caught: bool,
}

#[derive(Clone, Debug)]
struct Who {
    word: String,
    nth: Option<usize>,
    id: String,
    alone: bool,
}

const NTH: [&str; 3] = ["first", "second", "third"];

impl Who {
    fn named(&self, c: &[String], j: usize) -> bool {
        let w = c[j].as_str();
        let before = j.checked_sub(1).map_or("", |k| c[k].as_str());
        let barred = matches!(before, "no" | "without" | "every" | "for") || c.get(j + 1).is_some_and(|n| n == "s");
        match self.nth {
            None => w == self.word && !barred,
            Some(n) => w.strip_suffix('s') == Some(&self.word) || w == self.word && NTH.iter().position(|o| *o == before).is_none_or(|k| k == n) || NTH[n.min(2)] == w && c.get(j + 1).is_some_and(|v| v.ends_with('s') && v.strip_suffix('s') != Some(&self.word)) || before == "the" && w == "other" && n == 1,
        }
    }

    fn meant(&self, w: &str, last: bool) -> bool {
        let (she, he) = (crate::actor::woman(&self.word), crate::actor::man(&self.word));
        match w {
            "she" => self.alone || she || !he && last,
            "he" => self.alone || he || !she && last,
            "they" => self.alone || self.nth.is_some() || last,
            _ => false,
        }
    }
}

fn people(seen: &str) -> Vec<Who> {
    let mut out: Vec<Who> = vec![];
    for c in sentences(seen).iter().map(|s| words(s)) {
        for (j, w) in c.iter().enumerate() {
            let before = j.checked_sub(1).map_or("", |k| c[k].as_str());
            if matches!(before, "no" | "without" | "every" | "for") || c.get(j + 1).is_some_and(|n| n == "s") {
                continue;
            }
            let many = match before { "two" | "both" => 2, "three" => 3, _ => 0 };
            if let Some(one) = w.strip_suffix('s').filter(|o| many > 0 && human(o)) {
                if !out.iter().any(|p| p.word == one) {
                    out.extend((0..many).map(|n| Who { word: one.to_string(), nth: Some(n), id: if n == 0 { one.to_string() } else { format!("{one}{}", n + 1) }, alone: false }));
                }
            } else if human(w) && !out.iter().any(|p| p.word == *w) {
                out.push(Who { word: w.clone(), nth: None, id: w.clone(), alone: false });
            }
        }
    }
    out.truncate(3);
    let alone = out.len() == 1;
    out.iter_mut().for_each(|p| p.alone = alone);
    out
}

struct Part {
    beats: Vec<Beat>,
    left: Vec<String>,
}

type Bounds = ([f64; 3], [f64; 3]);

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

pub fn goes_on(all: &[String]) -> bool {
    all.iter().find(|w| *w != "then").is_some_and(|w| ACTS.iter().any(|a| a.0 == w && a.1 != "hang"))
}

pub fn itself(all: &[String], things: &[usize]) -> bool {
    let Some(v) = all.iter().position(|w| ACTS.iter().any(|a| a.0 == w && a.1 != "hang")) else { return false };
    all[..v].iter().rposition(|w| matches!(w.as_str(), "he" | "she" | "they") || human(w)).is_some_and(|who| !things.iter().any(|t| (who..v).contains(t)))
}

fn lands_later(text: &str, id: &str, least: f64) -> Option<String> {
    let line = text.lines().find(|l| value(l, "id") == Some(id) && l.contains(" lands=\""))?;
    let was = value(line, "lands")?;
    let (at, rest) = was.split_once('s')?;
    (at.parse::<f64>().ok()? < least).then(|| text.replacen(line, &line.replacen(&format!("lands=\"{was}\""), &format!("lands=\"{}s{rest}\"", num(least)), 1), 1))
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

fn read(seen: &str, long: f64, cast: &[(String, Vec<String>)], who: &Who) -> Part {
    let all = sentences(seen);
    let mut part = Part { beats: vec![], left: vec![] };
    let mut now = (0.0, long);
    let mut last: Option<String> = None;
    let mut ours = false;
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
                let deed = if RIDE.contains(&w) { Deed::Ride } else if SIT.contains(&w) { Deed::Sit } else if UP.contains(&w) { Deed::Up } else if GO.contains(&w) { Deed::Go } else if let Some(a) = ACTS.iter().find(|a| a.0 == w).filter(|_| !c.get(j + 1).is_some_and(|n| matches!(n.as_str(), "asleep" | "silent" | "in" | "apart" | "behind"))) { Deed::Act(a.1) } else { return None };
                (!noun).then_some((j, deed))
            });
            let named = (0..c.len()).find(|j| who.named(c, *j));
            let again = c.iter().take(2).any(|w| who.meant(w, ours));
            let was = on;
            on = named.is_some_and(|j| verb.is_none_or(|v| j < v.0)) || again || on && named.is_none() && verb.is_some_and(|v| v.0 <= 1);
            if let Some(j) = (0..c.len()).rev().find(|j| who.named(c, *j) || human(&c[*j])) {
                ours = who.named(c, j);
            }
            let met = c.iter().enumerate().filter(|(j, _)| verb.is_none_or(|v| *j > v.0)).find_map(|(_, w)| cast.iter().find(|t| t.1.iter().any(|n| n == w || w.strip_suffix('s') == Some(n))).map(|t| t.0.clone()));
            let caught = c.iter().any(|w| CATCH.contains(&w.as_str())).then(|| met.clone()).flatten();
            on |= was && named.is_none() && caught.is_some();
            if on {
                let seat = |id: &String| cast.iter().any(|t| t.0 == *id && SEATS.contains(&t.1[0].as_str()));
                match verb {
                    None if caught.is_some() && part.beats.last().is_some_and(|b| b.deed == Deed::Act("dive") && (b.to.is_none() || b.to == caught)) => { let b = part.beats.last_mut().unwrap(); (b.to, b.caught) = (caught, true) }
                    None => part.left.push(c.join(" ")),
                    Some((j, deed)) => {
                        let to = met.clone().or_else(|| last.clone().filter(|l| c[j..].iter().any(|w| w == "it") || c[j..].iter().any(|w| matches!(w.as_str(), "on" | "off" | "down")) && seat(l)));
                        let has = |w: &str| c[j..].iter().any(|o| o == w);
                        let rel = if has("behind") { Some(Where::Behind) } else if has("front") { Some(Where::Front) } else if ["next", "beside", "near", "by"].iter().any(|w| has(w)) { Some(Where::Beside) } else { None };
                        let to = to.or_else(|| last.clone().filter(|_| rel.is_some() && has("it")));
                        let stays = matches!(c[j].as_str(), "stands" | "waits");
                        let still = part.beats.is_empty() && deed == Deed::Sit && !has("down");
                        let deed = match deed {
                            Deed::Up if stays && rel.is_some() && to.is_some() => Deed::By(rel.unwrap()),
                            Deed::Up if to.is_none() && c[j].starts_with("climb") => Deed::Go,
                            Deed::Up if to.as_ref().is_some_and(&seat) && !c.iter().any(|w| w == "stands") => Deed::Sit,
                            Deed::Sit if still && !to.as_ref().is_some_and(&seat) => Deed::By(Where::Beside),
                            Deed::Sit | Deed::Ride if !to.as_ref().is_some_and(&seat) => Deed::Go,
                            d => d,
                        };
                        let at = now.0 + (now.1 - now.0) * k as f64 / clauses.len() as f64;
                        if matches!(deed, Deed::Up | Deed::Act("hang")) && to.is_none() {
                            part.left.push(c.join(" "));
                        } else if part.beats.last().is_none_or(|b: &Beat| b.to != to || deed != Deed::Go && b.deed == Deed::Go) {
                            part.beats.push(Beat { deed, to, at, still: still && deed == Deed::Sit, caught: false });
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
    part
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

fn on_the_floor(pos: &str) -> String {
    let own = |w: &str| ["lift", "set_down", "tip", "pour"].iter().any(|k| w.trim_end_matches(|c: char| c.is_ascii_digit()) == *k);
    if !pos.split(|c: char| !c.is_alphanumeric() && c != '_').any(own) {
        return pos.to_string();
    }
    let mut out = String::new();
    for (k, part) in pos.split('{').enumerate() {
        out += if k == 0 { part } else { "0" };
        out += if k == 0 { "" } else { part.split_once('}').map_or("", |p| p.1) };
    }
    out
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

fn hands(seen: &str, whom: &Who, cast: &[(String, Vec<String>)]) -> (Option<String>, bool) {
    let (mut on, mut ours, mut held, mut waves) = (false, false, None, false);
    for c in sentences(seen).iter().flat_map(|s| s.replace(" and ", ", ").split(',').map(words).collect::<Vec<_>>()) {
        let v = c.iter().position(|w| matches!(w.as_str(), "holds" | "holding" | "carries" | "carrying" | "waves" | "waving" | "lifts" | "shows"));
        let named = (0..c.len()).find(|j| whom.named(&c, *j)).or_else(|| c.iter().position(|w| whom.meant(w, ours)));
        let other = (0..v.unwrap_or(c.len())).any(|j| human(&c[j]) && !whom.named(&c, j));
        on = named.is_some_and(|i| v.is_none_or(|v| i < v)) || on && !other && v.is_some_and(|v| v <= 1);
        if let Some(j) = (0..c.len()).rev().find(|j| whom.named(&c, *j) || human(&c[*j])) {
            ours = whom.named(&c, j);
        }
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
    if !text.contains("<world") || text.contains("<person") || text.contains("does=\"") {
        return (text, String::new());
    }
    let (mut text, mut said, mut there) = (text, String::new(), vec![]);
    for who in people(seen) {
        let (now, line) = one(text, seen, plot, out, who, &mut there);
        text = now;
        said += &line;
    }
    (text, said)
}

struct There {
    id: String,
    seat: Option<String>,
    way: Option<([f64; 3], [f64; 3])>,
    tall: f64,
}

fn point(said: &str) -> Option<([f64; 3], f64)> {
    let (p, at) = said.split_once(" at ").map_or((said, 0.0), |(p, a)| (p, a.trim_end_matches('s').parse().unwrap_or(0.0)));
    let v: Vec<f64> = p.split(' ').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    Some((*v.first_chunk::<3>()?, at))
}

fn one(text: String, seen: &str, plot: &mut Plot, out: &Path, who: Who, there: &mut Vec<There>) -> (String, String) {
    let same = |text: String, said: String| (text, said);
    let count = there.len();
    let solids = crate::things::solids();
    let cast: Vec<(String, Vec<String>)> = text.lines().filter(|l| l.trim_start().starts_with("<thing ")).filter_map(|l| {
        let (name, id) = (value(l, "name")?, value(l, "id")?);
        let also = if name == "bicycle" { vec!["bike".to_string()] } else if name == "gift" && seen.to_lowercase().contains("gift box") { vec!["box".to_string()] } else { vec![] };
        let parts = name.split('-').next_back().filter(|p| *p != name).map(str::to_string);
        solids.iter().any(|s| s.name == name).then(|| (id.to_string(), [name.to_string()].into_iter().chain(also).chain(parts).collect()))
    }).collect();
    let Ok((film, _)) = crate::film::read(&text, out) else { return same(text, String::new()) };
    let free = |id: &str| !there.iter().any(|p| p.seat.as_deref() == Some(id));
    let cast: Vec<(String, Vec<String>)> = cast.iter().filter(|c| free(&c.0)).chain(cast.iter().filter(|c| !free(&c.0))).cloned().collect();
    let part = read(seen, film.scenes[0].dur, &cast, &who);
    let spot = kept(&text).filter(|p| p.id.rsplit('-').next() == Some(&who.word) && (who.nth.unwrap_or(0) == 0)).map(|p| Place { pos: on_the_floor(&p.pos), ..p });
    let word = spot.as_ref().map_or(who.id.clone(), |p| p.id.clone());
    let lacks = format!("  The brief shows a {word}, and the draft has none: <person id=\"{word}\" goes=\"-2 0 1, #thing at 1s, sit #chair at 3s\"/> in the <world> walks, climbs and sits (`postyframes things person`)\n");
    let (held, waves) = hands(seen, &who, &cast);
    if part.beats.is_empty() && spot.is_none() && !(waves || held.is_some()) {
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
    let mate = there.last().filter(|_| who.nth.is_some_and(|n| n > 0)).and_then(|p| Some((p.way?, p.tall)));
    let tall = mate.map_or(tall, |m| m.1);
    let (text, film) = match part.beats.iter().enumerate().find(|(_, b)| matches!(b.deed, Deed::Sit | Deed::Ride)) {
        Some((i, b)) if b.deed == Deed::Sit => {
            let need = 0.4 + (tall / 1.75).sqrt() * (2.9 + 1.5 * i as f64);
            b.to.as_ref().and_then(|id| later(&text, &film, id, need)).and_then(|t| crate::film::read(&t, out).ok().map(|f| (t, f.0))).unwrap_or((text, film))
        }
        _ => match part.beats.iter().find(|b| b.caught).and_then(|b| lands_later(&text, b.to.as_ref()?, (film.scenes[0].dur * 0.3).max(1.8))) {
            Some(t) => crate::film::read(&t, out).map(|f| (t, f.0)).unwrap_or((text, film)),
            None => (text, film),
        },
    };
    let moves = |id: &str| track::find(&film, &format!("#{id}"), 0).and_then(|w| track::life(&film, w).goes.first().copied()).filter(|g| !g.open).map(|g| g.from);
    let others = |but: &str, t: f64| -> Vec<Bounds> { cast.iter().map(|c| &c.0).chain(there.iter().map(|p| &p.id)).filter(|c| *c != but).filter_map(|c| bounds(&film, c, t)).collect() };
    let wordy = text.contains("clear=\"left");
    let beside = |id: &str, t: f64, side: f64| {
        let b = bounds(&film, id, t).unwrap_or(box_);
        [(b.0[0] + b.1[0]) / 2.0 + side * ((b.1[0] - b.0[0]) / 2.0 + tall * 0.32), 0.0, b.1[2].max(0.0) + tall * 0.12]
    };
    let dry = |id: &str, [x, y, z]: [f64; 3]| {
        let wet = cast.iter().any(|c| c.0 == id && ["sailboat", "boat", "ferry", "canoe", "kayak"].contains(&c.1[0].as_str())) && bounds(&film, id, 0.0).is_some_and(|b| b.1[2] < 0.0);
        [x, y, if wet { z.max(0.9) } else { z }]
    };
    let start = |id: &str| {
        let b = bounds(&film, id, 0.0).unwrap_or(box_);
        let to = [(b.0[0] + b.1[0]) / 2.0, 0.0, b.1[2] + tall * 0.3];
        let side = if wordy { 1.0 } else { -1.0 };
        let front = [[0.5, 1.5], [-0.5, 1.5]].map(|[x, z]| [to[0] + x * side * tall, 0.0, to[2] + z * tall]);
        let tries: Vec<[f64; 3]> = (if cast.is_empty() { [3.0, 2.4] } else { [1.4, 1.1] }).into_iter().flat_map(|far| [side, -side].into_iter().flat_map(move |s| [0.1, 0.5, 1.0].map(|z| [to[0] + s * far * tall, 0.0, to[2] + z * tall]))).chain(front).collect();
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
    let mut fixed: Option<[f64; 3]> = None;
    for b in &part.beats {
        if own && b.to.is_none() && !matches!(b.deed, Deed::Go | Deed::Act(_)) {
            continue;
        }
        let id = b.to.clone().unwrap_or(hero.clone());
        if sat.as_ref() == Some(&id) {
            continue;
        }
        if let Deed::By(how) = b.deed {
            if let Some(a) = bounds(&film, &id, b.at).filter(|_| goes.is_empty()) {
                let mid = (a.0[0] + a.1[0]) / 2.0;
                let level = spot.as_ref().and_then(|p| p.pos.split(' ').nth(1)?.parse().ok()).unwrap_or(a.0[1].max(0.0));
                let spots: Vec<[f64; 3]> = match how {
                    Where::Behind => vec![[mid, level, a.0[2] - tall * 0.22]],
                    Where::Front => vec![[mid - tall * 0.2, level, a.1[2] + tall * 0.25], [mid + tall * 0.2, level, a.1[2] + tall * 0.25]],
                    Where::Beside => vec![[a.1[0] + tall * 0.3, level, a.1[2]], [a.0[0] - tall * 0.3, level, a.1[2]]],
                };
                let near = others(&id, b.at);
                fixed = spots.iter().map(|p| dry(&id, *p)).collect::<Vec<_>>().iter().copied().rev().max_by(|p, q| room(&near, *p, *p).min(tall * 0.2).total_cmp(&room(&near, *q, *q).min(tall * 0.2)));
                did.push(format!("stands {} #{id}", match how { Where::Behind => "behind", Where::Front => "in front of", Where::Beside => "beside" }));
            }
            continue;
        }
        let need = pace * match b.deed { Deed::Sit | Deed::Ride => 2.9, Deed::Act("dive" | "lie" | "kneel") => 2.2, _ => 1.5 };
        let sits = matches!(b.deed, Deed::Sit | Deed::Ride);
        let gone = moves(&id).filter(|_| sits || b.caught);
        let at = if goes.is_empty() && (b.at < film.scenes[0].dur * 0.4 && !b.caught || matches!(b.deed, Deed::Act("kneel" | "lie" | "hang"))) { 0.3 } else { b.at.max(busy).max(0.3) };
        let at = gone.map_or(at, |g| if b.caught { g } else { at.min(g - need - 0.1) });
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
        if sits && (goes.is_empty() && (b.still || b.deed == Deed::Ride) || at < busy.max(0.1)) {
            if goes.len() > 1 {
                continue;
            }
            goes = vec![format!("sit #{id}")];
            did.push(format!("sits on #{id} from the start"));
            sat = Some(id);
            continue;
        }
        let along = mate.filter(|_| b.deed == Deed::Go && b.to.is_none() && goes.is_empty());
        if let Some(((from, to), _)) = along {
            let back = (from[0] - to[0]).signum() * tall * 0.62;
            goes.push(place([from[0] + back, from[1], from[2]]));
            goes.push(format!("{} at {}s", place([to[0] + back, to[1], to[2]]), num(at + 0.4)));
            did.push(format!("walks along at {} s", num(at + 0.4)));
            busy = at + need;
            continue;
        }
        if goes.is_empty() {
            let sides = bounds(&film, &id, at).filter(|_| b.caught).map(|v| [v.1[0] + tall * 0.9, v.0[0] - tall * 0.9].map(|x| dry(&id, [x, 0.0, (v.0[2] + v.1[2]) / 2.0 + tall * 0.15])));
            let near = others(&id, 0.0);
            goes.push(place(sides.map_or_else(|| dry(&id, start(&id)), |[p, q]| if room(&near, q, q) > room(&near, p, p).min(tall * 0.25) { q } else { p })));
        }
        let stood = goes.last().and_then(|g| point(g)).map(|p| p.0);
        let to = match b.deed {
            Deed::Act(a) => {
                let side = stood.map_or(1.0, |p| if p[0] > (box_.0[0] + box_.1[0]) / 2.0 { -1.0 } else { 1.0 });
                let here = stood.unwrap_or_else(|| dry(&id, beside(&id, at, -side)));
                let bed = b.to.as_ref().and_then(|t| cast.iter().find(|c| c.0 == *t)).is_some_and(|c| matches!(c.1[0].as_str(), "bed" | "sofa" | "bench" | "mattress"));
                match a {
                    "dive" if b.caught => format!("catch #{id}"),
                    "dive" | "hang" | "kneel" if b.to.is_some() => format!("{a} #{id}"),
                    "lie" if bed => format!("lie #{id}"),
                    "dive" => format!("dive {}", place([here[0] + side * tall * 1.5, here[1], here[2]])),
                    "fall" => format!("fall {}", place([here[0] - side * tall * 0.4, here[1], here[2]])),
                    _ => format!("{a} {}", place(here)),
                }
            }
            Deed::Go if id == word => spot.as_ref().map_or(String::new(), |p| p.pos.clone()),
            Deed::Go => {
                let side = if goes[0].split(' ').next().and_then(|x| x.parse::<f64>().ok()).is_some_and(|x| x > bounds(&film, &id, at).map_or(0.0, |b| (b.0[0] + b.1[0]) / 2.0)) { 1.0 } else { -1.0 };
                place(dry(&id, beside(&id, at + need, side)))
            }
            Deed::Up => format!("#{id}"),
            _ => format!("sit #{id}"),
        };
        goes.push(format!("{to} at {}s", num(at)));
        did.push(match b.deed {
            Deed::Go if id == word => format!("walks in at {} s", num(at)),
            Deed::Go => format!("walks to #{id} at {} s", num(at)),
            Deed::Up => format!("gets onto #{id} at {} s", num(at)),
            Deed::Act(a) => format!("{} at {} s", match a { "dive" if b.caught => "catches it", "dive" => "dives", "fall" => "falls", "lie" => "lies down", "kneel" => "kneels", _ => "hangs" }, num(at)),
            _ => format!("sits down on #{id} at {} s", num(at)),
        });
        sat = sits.then_some(id);
        busy = at + need;
        let up = if b.caught { at + pace * 3.2 } else { f64::MAX };
        if let Some(p) = stood.filter(|_| up + 1.5 < film.scenes[0].dur) {
            goes.push(format!("{} {} {} at {}s", num(p[0]), num(p[1]), num(p[2] + tall * 0.3), num(up)));
            busy = up + need;
        }
    }
    if goes.is_empty() && spot.is_none() && fixed.is_none() {
        let busy = |id: &String| moves(id).is_some() || text.lines().any(|l| value(l, "id") == Some(id) && l.contains("lands="));
        if !waves && held.as_ref().is_none_or(busy) {
            return same(text, lacks);
        }
        fixed = Some(beside(&first, 0.0, if count % 2 == 0 { 1.0 } else { -1.0 }));
    }
    let mut text = text;
    let mut arms = String::new();
    let stands = goes.is_empty();
    let pos: Vec<f64> = fixed.map(|p| p.to_vec()).unwrap_or_else(|| spot.as_ref().map_or(vec![], |p| p.pos.split(' ').filter_map(|v| v.parse().ok()).collect()));
    let wave = |hand: &str, side: f64, [x, y, z]: [f64; 3]| format!(" {hand}=\"{{{} + {}*sin(t*7)}} {} {}\"", num(x + side * tall * 0.27), num(tall * 0.05), num(y + tall * 0.82), num(z + tall * 0.08));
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
            arms += &wave(hand, side, [x, y, z]);
            did.push("waves".into());
        }
    } else if let Some(a) = sat.as_ref().filter(|_| waves && goes.len() == 1 && did[0].ends_with("start")).and_then(|id| bounds(&film, id, 0.0)).filter(|_| held.is_none()) {
        arms += &wave("left-hand", 1.0, [(a.0[0] + a.1[0]) / 2.0, a.0[1] - tall * 0.26 + (a.1[1] - a.0[1]) * 0.5, (a.0[2] + a.1[2]) / 2.0]);
        did.push("waves".into());
    } else if let Some((p, at)) = goes.last().filter(|g| waves && held.is_none() && sat.is_none() && !g.contains('#')).and_then(|g| point(g)) {
        arms += &format!(" left-hand=\"rest,{} at {}s\"", wave("left-hand", 1.0, p).split('"').nth(1).map(|w| format!(" {w}")).unwrap_or_default(), num((at + pace * 2.4).max(film.scenes[0].dur * 0.5)));
        did.push("waves".into());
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
    let look = if crate::actor::woman(&who.word) { " look=\"bun\"" } else { "" };
    let look = format!("{look}{}", ["", " top=\"#2f7f86\" skin=\"2\"", " top=\"#e8b04a\" skin=\"5\""][count.min(2)]);
    let way = if stands { format!("pos=\"{}\"", fixed.map(place).or_else(|| spot.as_ref().map(|p| p.pos.clone())).unwrap_or("0 0 0".into())) } else { format!("goes=\"{}\"", goes.join(", ")) };
    let line = format!("    <person id=\"{word}\" {way}{arms} size=\"{}\" face=\"smile\"{look}/>\n", num(tall));
    let Some(i) = text.find("    <shot ") else { return same(text, lacks) };
    let mut made = format!("{}{line}{}", &text[..i], &text[i..]);
    let shots = text.lines().filter(|l| l.trim_start().starts_with("<shot ")).count();
    for (k, l) in text.lines().filter(|l| l.trim_start().starts_with("<shot ")).enumerate() {
        if let Some(on) = value(l, "on") {
            let from = value(l, "at").and_then(|a| a.trim_end_matches('s').parse::<f64>().ok()).unwrap_or(0.0);
            let acts = part.beats.iter().any(|b| b.at >= from && b.at < from + film.scenes[0].dur / shots as f64);
            if on.split_whitespace().any(|o| o == word) || count > 0 && mate.is_none() && k + 1 < shots && !acts {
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
            let way = goes.first().and_then(|g| point(g)).zip(goes.last().and_then(|g| point(g))).map(|(a, b)| (a.0, b.0));
            there.push(There { id: word.clone(), seat: sat.clone(), way, tall });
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
        people(seen).first().map(|w| (w.word.clone(), read(seen, 8.0, &cast, w).beats.into_iter().map(|b| (b.deed, b.to, b.at)).collect()))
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
        let all = people("A woman rides a bicycle past the table. A man sits on a chair and waves as she passes.");
        assert_eq!(all.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["woman", "man"]);
        let all = people("Two hikers climb a hill. The first hiker reaches the top, and the second waves.");
        assert_eq!(all.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["hiker", "hiker2"]);
        let waves = |n: usize| hands("Two hikers climb a hill. The first hiker reaches the top, and the second waves.", &all[n], &[]).1;
        assert!(!waves(0) && waves(1));
    }
}
