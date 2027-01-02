use crate::{cause, expect, film, track};
use std::path::Path;

pub use crate::silent::times;

#[derive(Default)]
pub struct Plot {
    pub causes: Vec<(String, String)>,
    pub links: Vec<(String, String)>,
    pub moved: Vec<String>,
    pub falls: Vec<(String, String)>,
    pub deeds: Vec<(String, String)>,
    pub hero: String,
    pub title: String,
    pub under: bool,
}

pub struct Flat {
    pub style: String,
    pub things: String,
    pub hero: String,
    pub plot: Plot,
    pub stays: Option<String>,
    pub acts: Option<(String, String)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Deed {
    Fall,
    Slide,
    Go,
    Rise,
    Rock,
    Turn,
    Light,
    Steam,
}

struct Beat {
    who: String,
    deed: Deed,
    caused: bool,
    into: Option<String>,
    away: bool,
    nth: usize,
}

const DEEDS: [(Deed, &[&str]); 7] = [
    (Deed::Fall, &["drops", "drop", "falls", "fall", "lands", "land", "plops", "tumbles"]),
    (Deed::Slide, &["slides", "slide", "rolls", "roll", "arrives", "comes", "drives", "rides", "enters", "glides", "joins", "drive"]),
    (Deed::Go, &["trots", "trot", "walks", "walk", "runs", "run", "pads", "patters", "wanders", "strolls", "trundles", "scurries", "gallops", "creeps", "shuffles", "travels", "crosses"]),
    (Deed::Rise, &["rises", "rise", "grows", "grow", "springs", "pop", "pops", "appears", "sprout", "sprouts", "stands"]),
    (Deed::Rock, &["wobbles", "rings", "ring", "shakes", "jolts", "rocks", "nods", "jumps", "hops", "opens", "bounces"]),
    (Deed::Light, &["lights", "glows", "glow", "switches", "shines", "blinks"]),
    (Deed::Turn, &["spins", "spin", "turns", "turn", "rotates"]),
];

const FIGURES: [&str; 12] = ["ribbons of ", "ribbon of ", "heart of ", "star of ", "bed of ", "cloud of ", "clouds of ", "sea of ", "wave of ", "waves of ", "mountain of ", "mountains of "];

fn moves_itself(name: &str) -> bool {
    crate::things::all().iter().find(|t| t.0 == name).is_some_and(|t| t.2.contains("- leg") || t.2.contains("- wheel")) || name == "rabbit"
}

const ROOTED: [&str; 12] = ["thermometer", "tree", "fence", "bench", "building", "house", "shop", "streetlamp", "trafficlight", "mountain", "sun", "bush"];

const FORWARD: [&str; 7] = ["car", "bus", "truck", "train", "plane", "van", "bike"];

pub fn deed(word: &str) -> bool {
    DEEDS.iter().any(|d| d.1.contains(&word))
}

pub fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

pub fn caused(s: &str) -> bool {
    let s = s.trim().to_lowercase();
    ["when ", "once ", "as soon", "after ", "then ", "that ", "so "].iter().any(|k| s.starts_with(k)) || s.contains(" then ")
}

pub fn shift(v: &str, base: f64, name: &str) -> String {
    let mut out = String::new();
    let mut rest = v;
    while let Some(i) = rest.find("(t, ") {
        out += &rest[..i];
        rest = &rest[i..];
        let Some(end) = rest.find(')') else { break };
        let nums: Vec<Option<f64>> = rest[4..end].split(", ").map(|n| n.parse().ok()).collect();
        if let [Some(a), Some(b)] = nums[..] {
            let at = |x: f64| if (x - base).abs() < 0.005 { name.to_string() } else if x > base { format!("{name} + {}", num(x - base)) } else { format!("{name} - {}", num(base - x)) };
            out += &format!("(t, {}, {})", at(a), at(b));
        } else {
            out += &rest[..=end];
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

pub fn extent(name: &str) -> (f64, f64, f64, f64) {
    let film = format!("<film width=\"1000\" height=\"1000\" fps=\"10\"><style>film {{ background: #ffffff }}</style><scene duration=\"1s\" style=\"padding: 0px\"><svg viewBox=\"0 0 100 100\" style=\"position: absolute; inset: 0px\"><thing name=\"{name}\" id=\"it\" x=\"50\" y=\"50\" size=\"100\" colors=\"#111111 #222222 #333333 #444444\"/></svg></scene></film>");
    film::read(&film, Path::new("")).ok().and_then(|(f, _)| track::find(&f, "#it", 0).and_then(|w| track::screen(&f, w, 0.5))).map_or((0.0, 10.0, 100.0, 90.0), |r| (r.x0 / 10.0, r.y0 / 10.0, r.x1 / 10.0, r.y1 / 10.0))
}

pub const VIEW: &str = "viewpoint";
pub const REAL: &str = "photocam";

pub fn viewed(seen: &str, head: &str) -> String {
    marked(seen, head, false)
}

pub fn shown(seen: &str, head: &str) -> String {
    marked(seen, head, true)
}

fn marked(seen: &str, head: &str, things: bool) -> String {
    let words = |t: &str| -> Vec<(usize, String)> {
        let mut out: Vec<(usize, String)> = vec![];
        let mut open = false;
        for (i, c) in t.char_indices() {
            if !c.is_alphanumeric() {
                open = false;
                if matches!(c, '.' | ';' | ',' | ':') {
                    out.push((i, ".".into()));
                }
            } else if let (true, Some(w)) = (open, out.last_mut()) {
                w.1.extend(c.to_lowercase());
            } else {
                out.push((i, c.to_lowercase().collect()));
                open = true;
            }
        }
        out
    };
    let all = words(seen);
    let word = |i: usize| all.get(i).map_or("", |w| w.1.as_str());
    let one = |w: &str, list: &[&str]| list.contains(&w);
    let about = words(head).iter().any(|w| one(&w.1, &["camera", "cameras"])) || all.iter().any(|w| one(&w.1, &["shutter", "viewfinder", "dslr", "mirrorless", "polaroid"]));
    if about && !things {
        return seen.to_string();
    }
    let films = |i: usize| {
        let next = (i + 1..all.len()).map(word).find(|w| !w.ends_with("ly") && !one(w, &["that", "which", "then"])).unwrap_or("");
        one(next, &["circles", "circling", "orbits", "flies", "flying", "moves", "moving", "move", "movement", "follows", "following", "travels", "pans", "zooms", "tracks", "glides", "dollies", "pushes", "push", "pulls", "pull", "sweeps", "looks", "holds", "stays", "comes", "goes", "angle", "path", "shot", "view", "rises", "rise", "sinks", "lowers", "tilts", "tilt", "drifts", "hovers", "descends", "climbs", "spirals", "starts", "stops", "flight", "ride", "pan", "zoom", "orbit", "sweep", "feel"])
    };
    let thing = |i: usize| {
        let before: Vec<&str> = (0..i).rev().take(4).map(word).take_while(|w| *w != ".").collect();
        let first = before.iter().position(|w| one(w, &["a", "an", "one", "two", "three", "his", "her", "their", "my", "your", "our"]));
        let apart = before.iter().position(|w| one(w, &["the", "to", "towards", "toward", "at", "of", "past", "with", "and", "as"]));
        let counted = first.is_some_and(|f| apart.is_none_or(|a| f < a));
        let kind = before.first().is_some_and(|w| one(w, &["photo", "digital", "instant", "vintage", "retro", "old", "antique", "analog", "analogue", "toy", "pocket", "compact"]));
        let filming = before.first().is_some_and(|w| one(w, &["moving", "slow", "slowly", "gently", "smooth", "gliding", "orbiting", "circling", "flying", "roaming", "continuous", "virtual"]));
        word(i) == "cameras" || kind || one(word(i + 1), &["lens", "strap", "body", "flash", "bag", "shop"]) || counted && !films(i) && !filming
    };
    let at: Vec<usize> = (0..all.len()).filter(|i| one(word(*i), &["camera", "cameras"])).collect();
    let real = about || at.iter().any(|i| thing(*i));
    let mut out = seen.to_string();
    for i in at.into_iter().rev().filter(|i| (thing(*i) || real && !films(*i)) == things) {
        out.replace_range(all[i].0..all[i].0 + "camera".len(), if things { REAL } else { VIEW });
    }
    out
}

fn told(seen: &str, find: &dyn Fn(&str) -> Option<String>, theirs: &[usize]) -> Vec<Beat> {
    let mut out: Vec<Beat> = vec![];
    let mut last: Option<String> = None;
    let mut count = 0;
    for sentence in seen.to_lowercase().split(['.', ';']) {
        let mut due = caused(sentence);
        for clause in sentence.replace(" and ", ", ").replace(" then ", ", then ").split(',') {
            let nth = count;
            count += 1;
            if theirs.contains(&nth) {
                continue;
            }
            let all: Vec<&str> = clause.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
            due |= caused(clause);
            let cue = matches!(all.first(), Some(&("when" | "once" | "after" | "as")));
            let verb = all.iter().position(|w| DEEDS.iter().any(|d| d.1.contains(w)));
            let who = all.iter().take(verb.unwrap_or(all.len())).find_map(|w| find(w));
            if clause.contains("steam") || clause.contains("smoke") {
                if !out.iter().any(|b| b.deed == Deed::Steam) {
                    out.push(Beat { who: "steam".into(), deed: Deed::Steam, caused: due, into: None, away: false, nth });
                }
                continue;
            }
            if let Some(w) = who.clone().or(all.iter().find_map(|w| find(w)).filter(|_| last.is_none())) {
                last = Some(w);
            }
            let (Some(v), false) = (verb, cue) else { continue };
            let Some(who) = who.or(last.clone()).filter(|w| !out.iter().any(|b| b.who == *w)) else { continue };
            let deed = DEEDS.iter().find(|d| d.1.contains(&all[v])).map_or(Deed::Rise, |d| d.0);
            let deed = if deed == Deed::Turn && (clause.contains("turns on") || clause.contains("turn on")) { Deed::Light } else { deed };
            if deed == Deed::Fall && ROOTED.contains(&who.as_str()) {
                continue;
            }
            let deed = match deed {
                Deed::Slide | Deed::Go if moves_itself(&who) => Deed::Go,
                Deed::Go => Deed::Slide,
                d => d,
            };
            let into = all.iter().skip(v).skip_while(|w| !matches!(**w, "into" | "in" | "inside")).skip(1).filter_map(|w| find(w)).last().filter(|w| deed == Deed::Fall && *w != who);
            let away = all[v..].iter().any(|w| matches!(*w, "off" | "away" | "leaves" | "out"));
            out.push(Beat { who, deed, caused: due, into, away, nth });
            due = false;
        }
    }
    out
}

pub fn flat(seen: &str, (w, h): (f64, f64), long: f64, colors: &str, dark: &str, light: &str, palette: &[&str], words_over: Option<f64>, lead: Option<&str>) -> Option<Flat> {
    let text = seen.split_once(":**").map_or(seen, |b| b.1);
    let text = &["street lamp", "street light", "traffic light"].iter().fold(text.to_string(), |t, two| t.replace(two, if two.starts_with("street") { "streetlamp" } else { "trafficlight" }));
    let text = &crate::pick::joined(text);
    let text = &["flower pot", "flowerpot", "plant pot", "pot of flowers", "potted plant"].iter().fold(text.clone(), |t, pot| t.replace(pot, "plant"));
    let text = FIGURES.iter().fold(text.clone(), |t, f| t.replace(&format!(" {f}"), " ").replace(&format!(" {}{}", f[..1].to_uppercase(), &f[1..]), " "));
    let grown = text.contains("apling") && [" tree", "crown"].iter().any(|w| text.contains(w));
    let text = if grown { text.replace("aplings", "apling").replace("Sapling", "Trees").replace("sapling", "trees") } else { text };
    let text = text.as_str();
    let all = crate::pick::for_brief(text);
    let long_known: Vec<&str> = crate::things::all().iter().filter(|t| !t.1.contains('~')).map(|t| t.0).collect();
    let low = text.to_lowercase();
    let exact = low.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| long_known.iter().any(|t| [Some(w), w.strip_suffix("es"), w.strip_suffix('s')].contains(&Some(t))));
    let naming = crate::meant::naming(text);
    let find = |word: &str| {
        let bare: Vec<&str> = [Some(word), word.strip_suffix("es"), word.strip_suffix('s')].into_iter().flatten().collect();
        all.iter().find(|t| bare.contains(&t.0)).or_else(|| all.iter().filter(|t| (!exact || !long_known.contains(&t.0)) && naming.contains(word)).find(|t| t.1.split_whitespace().any(|k| k.len() > 3 && bare.contains(&k)))).map(|t| t.0.to_string())
    };
    let actor = crate::actor::read(text, &find);
    let mut beats = told(text, &|w| if w == VIEW { Some(VIEW.into()) } else { find(w) }, actor.as_ref().map_or(&[], |a| &a.clauses));
    let mut cast: Vec<String> = vec![];
    let mut before = String::new();
    for word in crate::sets::elsewhere(text).to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-') {
        let owned = ["its", "their"].contains(&std::mem::replace(&mut before, word.to_string()).as_str());
        if DEEDS.iter().any(|d| d.1.contains(&word)) {
            continue;
        }
        if let Some(n) = find(word).filter(|n| !cast.contains(n) && !(owned && n != word)) {
            cast.push(n);
        }
    }
    if let Some(a) = &actor {
        cast.retain(|c| a.carries.as_ref() != Some(c) && a.seat.as_ref() != Some(c) && !["streetlamp", "sun", "moon", "star", "cloud", "raindrop"].contains(&c.as_str()) && !(low.contains(&format!("its {c}")) && !low.contains(&format!("a {c}"))));
    }
    if cast.len() > 1 && ["on a table", "on the table", "onto the table", "onto a table"].iter().any(|k| low.contains(k)) && crate::sets::stands(&crate::actor::quiet(text)).is_some_and(|p| ["room", "desk", "shelf"].contains(&p)) {
        cast.retain(|c| c != "table");
    }
    if cast.len() > 1 && crate::sets::stands(&crate::actor::quiet(text)) == Some("street") {
        cast.retain(|c| !["lamp", "streetlamp", "house"].contains(&c.as_str()));
    }
    let order = cast.clone();
    let landed = |c: &str| ["land on a", "lands on a", "land on the", "lands on the"].iter().any(|k| low.contains(&format!("{k} {c}"))) && !["table", "shelf", "street", "road", "floor", "ground"].contains(&c);
    cast.sort_by_key(|c| !(landed(c) || beats.iter().any(|b| b.who == *c)));
    cast.sort_by_key(|c| Some(c.as_str()) != lead);
    cast.truncate(if actor.is_some() { 2 } else { 3 });
    cast.sort_by_key(|c| order.iter().position(|o| o == c));
    beats.retain(|b| b.deed == Deed::Steam || cast.contains(&b.who));
    let pair = beats.iter().find_map(|b| b.into.clone().filter(|t| cast.contains(t) && cast.contains(&b.who)).map(|t| (b.who.clone(), t)));
    let mut stays = None;
    if let Some((_, home)) = &pair {
        stays = beats.iter().any(|b| b.who == *home && b.away).then(|| home.clone());
        beats.retain(|b| b.who != *home || !matches!(b.deed, Deed::Slide | Deed::Rise | Deed::Fall));
        cast.sort_by_key(|c| c != home);
    }
    let onto = pair.is_none().then(|| beats.iter().filter(|b| b.deed == Deed::Fall && cast.contains(&b.who)).find_map(|b| cast.iter().find(|c| landed(c) && **c != b.who).map(|c| (b.who.clone(), c.clone())))).flatten();
    if let Some((_, home)) = &onto {
        cast.sort_by_key(|c| c != home);
    }
    let fallen = pair.as_ref().or(onto.as_ref()).map(|p| p.0.clone());
    cast.retain(|c| Some(c) != fallen.as_ref());
    let hero = match &actor {
        Some(a) => cast.iter().find(|c| Some(c.as_str()) == lead).or(cast.first()).unwrap_or(&a.word).clone(),
        None => cast.first()?.clone(),
    };
    if actor.is_none() && !beats.iter().any(|b| b.deed != Deed::Steam) && crate::sets::stands(&crate::actor::quiet(text)).is_none() {
        return None;
    }
    let low_and_high = cast.len() == 2 && cast.iter().any(|c| crate::actor::SMALL.contains(&c.as_str())) && cast.iter().any(|c| ROOTED.contains(&c.as_str()));
    let share: &[f64] = match cast.len() { 1 => &[0.8], 2 if low_and_high => &[0.45, 0.45], 2 => &[0.54, 0.34], _ => &[0.42, 0.26, 0.22] };
    let floor = (h * 0.87).round();
    let zone = actor.as_ref().map_or(0.0, |a| if cast.is_empty() { w * 0.94 } else { a.zone(w, h, floor) });
    let room = w - zone;
    let boxes: Vec<(f64, (f64, f64, f64, f64))> = cast.iter().zip(share).map(|(n, s)| {
        let e = extent(n);
        let most = actor.as_ref().filter(|_| crate::actor::SMALL.contains(&n.as_str())).map_or(f64::MAX, |a| a.high(w, h, floor) * 0.52 / (e.3 - e.1));
        ((room * s / (e.2 - e.0)).min(floor * if *s > 0.4 { 0.86 } else { 0.6 } / (e.3 - e.1)).min(most) * 100.0, e)
    }).collect();
    let used: f64 = boxes.iter().map(|(k, e)| k * (e.2 - e.0) / 100.0).sum();
    let gap = ((room - used) / (cast.len() + 1) as f64).min(room * 0.08);
    let mut x = zone + (room - used - gap * cast.len().saturating_sub(1) as f64) / 2.0;
    let mut cast = cast;
    let mut boxes = boxes;
    if let Some(f) = &fallen {
        let e = extent(f);
        let (size, own) = boxes[0];
        let most = (size * (own.2 - own.0) * 0.62 / (e.2 - e.0)).min(size * (own.3 - own.1) * 0.8 / (e.3 - e.1));
        cast.insert(0, f.clone());
        boxes.insert(0, (most, e));
    }
    let mut out = Flat { style: String::new(), things: format!("      <g style=\"animation: float 3s ease-in-out infinite alternate\">\n      <rect id=\"floor\" x=\"-400\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#{dark}\" opacity=\"0.16\"/>\n", floor, w + 800.0, h * 1.2), hero: hero.clone(), stays, acts: None, plot: Plot { hero: format!("#{hero}"), ..Default::default() } };
    let spread = (long * 0.62 / beats.len() as f64).clamp(0.5, 2.0);
    let mut at: Vec<(String, String)> = vec![];
    let mut clock: Vec<f64> = vec![];
    let mut order: Vec<usize> = beats.iter().map(|b| b.nth).chain(actor.iter().flat_map(|a| a.steps())).collect();
    order.sort();
    order.dedup();
    let slot = (long * 0.8 / order.len().max(1) as f64).clamp(0.9, 2.2);
    let late = actor.as_ref().zip(beats.first()).map_or(0.0, |(a, b)| a.before(b.nth) as f64 * slot);
    let mut free = 0.2 + late;
    for (i, b) in beats.iter().enumerate() {
        let before = i.checked_sub(1).map(|k| &beats[k]);
        let words = before.map_or(format!("{}s", num(0.2 + late)), |p| {
            let event = if p.deed == Deed::Fall { "lands" } else { "ends" };
            let wait = if b.caused { 0.0 } else { (spread - 0.8).max(0.2) };
            free += wait;
            if p.deed == Deed::Go {
                return format!("{}s", num(free));
            }
            let cause = format!("#{} {event}", p.who);
            out.plot.links.push((cause.clone(), format!("#{}", b.who)));
            if wait > 0.0 { format!("{cause} + {}s", num(wait)) } else { cause }
        });
        if i > 0 {
            out.plot.causes.push((words.clone(), format!("{}s", num(0.2 + late + i as f64 * spread))));
        }
        if b.deed == Deed::Fall {
            out.plot.falls.push((format!("#{}", b.who), onto.as_ref().filter(|p| p.0 == b.who).map_or("#floor".into(), |p| format!("#{}", p.1))));
        } else if b.deed != Deed::Steam && b.deed != Deed::Go {
            out.plot.moved.push(format!("#{}", b.who));
        }
        at.push((b.who.clone(), words));
        clock.push(free);
        free += match b.deed {
            Deed::Fall => 0.6,
            Deed::Rise => 0.8,
            Deed::Turn | Deed::Steam => 1.2,
            Deed::Light => 1.0,
            Deed::Go => 1.7,
            _ => 0.9,
        };
    }
    let mut steam = String::new();
    for (n, (name, (size, e))) in cast.iter().zip(&boxes).enumerate() {
        let inside = fallen.as_ref() == Some(name);
        let n = if fallen.is_some() { n.saturating_sub(1) } else { n };
        let wide = size * (e.2 - e.0) / 100.0;
        let first_x = x;
        if inside {
            x += (boxes[1].0 * (boxes[1].1.2 - boxes[1].1.0) / 100.0 - wide) / 2.0;
        }
        let floor = if inside && onto.is_some() { (floor - boxes[1].0 * (boxes[1].1.3 - boxes[1].1.1) / 100.0).round() } else { floor };
        let (cx, cy) = (x + wide / 2.0 - ((e.0 + e.2) / 2.0 - 50.0) * size / 100.0, floor - (e.3 - 50.0) * size / 100.0 + 1.0);
        let beat = beats.iter().position(|b| b.who == *name);
        let when = beat.map_or(String::new(), |k| if beats[k].deed == Deed::Fall {
            let words = &at[k].1;
            let (base, wait) = words.rsplit_once(" + ").map_or(if words.starts_with('#') { (words.as_str(), 0.0) } else { ("", words.trim_end_matches('s').parse().unwrap_or(0.0)) }, |(a, b)| (a, b.trim_end_matches('s').parse::<f64>().unwrap_or(0.0)));
            let wait = num(wait + 0.6);
            let said = if base.is_empty() { format!("{wait}s") } else { format!("{base} + {wait}s") };
            if !base.is_empty() {
                out.plot.causes.push((said.clone(), format!("{}s", num(0.8 + late + k as f64 * spread))));
            }
            let high = words_over.map(|gap| (cy - (50.0 - e.1) * size / 100.0 + gap).max(h * 0.04));
            high.map_or(format!(" lands=\"{said}\""), |d| format!(" lands=\"{}s {}\"", num(clock[k] + 0.6), num(d.round())))
        } else {
            format!(" at=\"{}\"", at[k].1)
        });
        let comes = beat.filter(|k| beats[*k].deed == Deed::Go).map(|k| format!(" goes=\"{} at {}s for 1.6s\"", num(cx), num(if k == 0 && actor.is_none() { 0.0 } else { clock[k] })));
        let when = if comes.is_some() { String::new() } else { when };
        let opens = actor.is_none() && n == 0 && beat == Some(0) && matches!(beats[0].deed, Deed::Rise | Deed::Slide);
        let when = if opens { String::new() } else { when };
        let base = format!("transform-origin: {}px {}px", num(x + wide / 2.0), floor);
        let how = match beat.map(|k| beats[k].deed) {
            Some(Deed::Fall) => String::new(),
            Some(Deed::Slide) if opens => {
                let from = -(x + wide * 0.55);
                out.style += &format!("    @keyframes come {{ from {{ transform: translateX({}px) }} to {{ transform: translateX(0px) }} }}\n", num(from));
                " style=\"animation: come 1.1s soft both\"".to_string()
            }
            Some(Deed::Rise) if opens => {
                out.style += "    @keyframes up { from { transform: scaleY(0.45) } to { transform: scaleY(1) } }\n";
                format!(" style=\"animation: up 0.9s 0.2s soft both; {base}\"")
            }
            Some(Deed::Slide) => {
                let left = n == 0 && cast.len() > 1 || actor.is_some() && FORWARD.contains(&name.as_str());
                let name = if left { "in-left" } else { "in-right" };
                if !out.style.contains(name) {
                    out.style += &format!("    @keyframes {name} {{ from {{ transform: translateX({}px) }} to {{ transform: translateX(0px) }} }}\n", if left { -w } else { w });
                }
                format!(" style=\"animation: {name} 0.9s soft both\"")
            }
            Some(Deed::Rise) => format!(" style=\"animation: grow 0.8s soft both; {base}\""),
            Some(Deed::Rock) => format!(" style=\"animation: wobble 0.9s both; {base}\""),
            Some(Deed::Turn) => " style=\"animation: spin 1.2s soft both\"".to_string(),
            Some(Deed::Light) => " style=\"animation: pulse 0.5s 2 both\"".to_string(),
            _ => String::new(),
        };
        let colors = crate::natural::natural(name, colors, palette);
        let many = beat.filter(|k| beats[*k].deed == Deed::Rise && !opens && [format!("{name}s"), format!("{name}es")].iter().any(|m| low.split(|c: char| !c.is_alphanumeric()).any(|w| w == m)));
        let from = if comes.is_some() { -wide * 0.3 } else { cx };
        let thing = match many {
            Some(k) => [(-0.5, 0.0), (0.0, 0.9), (0.5, 1.8)].iter().enumerate().map(|(j, (side, late))| {
                let (small, x) = (size * 0.86, cx + side * wide);
                let id = if j == 0 { name.clone() } else { format!("{name}{}", j + 1) };
                format!("<thing name=\"{name}\" id=\"{id}\" x=\"{}\" y=\"{}\" size=\"{}\" colors=\"{colors}\" at=\"{}s\" style=\"animation: grow 0.8s soft both; transform-origin: {}px {floor}px\"/>", num(x), num(floor - (e.3 - 50.0) * small / 100.0 + 1.0), num(small), num(clock[k] + late), num(x))
            }).collect::<Vec<_>>().join("\n      "),
            None => format!("<thing name=\"{name}\" id=\"{name}\" x=\"{}\" y=\"{}\" size=\"{}\" colors=\"{colors}\"{when}{}{how}/>", num(from), num(cy), num(*size), comes.unwrap_or_default()),
        };
        let beside = beat.filter(|k| words_over.is_some() && beats[*k].deed == Deed::Fall).map(|k| {
            let left = x + wide / 2.0 <= w / 2.0;
            let out_by = if k == 0 { 0.0 } else { wide * 0.3 };
            let from = if left { -(x + wide + out_by) } else { w - x + out_by };
            let (time, wait) = if k == 0 { (clock[0] + 0.6, 0.0) } else { (0.6, clock[k]) };
            out.style += &format!("    @keyframes beside-{name} {{ from {{ transform: translateX({}px) }} to {{ transform: translateX(0px) }} }}\n", num(from.round()));
            format!("<g style=\"animation: beside-{name} {}s {}s ease-out both\">", num(time), num(wait))
        });
        out.things += &beside.map_or(format!("      {thing}\n"), |g| format!("      {g}{thing}</g>\n"));
        if n == 0 && !inside {
            if let Some(k) = beats.iter().position(|b| b.deed == Deed::Steam) {
                let (top, mid) = (floor - size * (e.3 - e.1) / 100.0, x + wide / 2.0);
                let tall = (top * 0.7).clamp(h * 0.06, h * 0.22);
                let line = |dx: f64| format!("M{} {}c{k} -{a} -{k} -{b} 0 -{c}", num(mid + dx), num(top - h * 0.02), k = num(wide * 0.09), a = num(tall * 0.35), b = num(tall * 0.65), c = num(tall));
                steam = format!("      <path id=\"steam\" d=\"{}{}{}\" fill=\"none\" stroke=\"#{light}\" stroke-width=\"{}\" stroke-linecap=\"round\" at=\"{}\" style=\"animation: draw 1.2s both\"/>\n", line(-wide * 0.14), line(0.0), line(wide * 0.14), num(w * 0.013), at[k].1);
            }
        }
        x = if inside { first_x } else { x + wide + gap };
    }
    out.things += &steam;
    if let Some(a) = &actor {
        let shown = a.show((w, h, floor), zone, slot, &order, (colors, palette), light == "ffffff");
        out.things += &shown.place;
        out.things += &shown.line;
        if cast.is_empty() {
            out.hero = a.carries.clone().unwrap_or(out.hero);
        }
        out.acts = Some((a.word.clone(), format!("does=\"{}\"{}", shown.does, shown.left)));
    }
    out.things += "      </g>\n";
    Some(out)
}

fn drop_line(film: &str, n: usize) -> String {
    film.lines().enumerate().filter(|l| l.0 + 1 != n).map(|l| format!("{}\n", l.1)).collect()
}

pub fn faulty(text: &str, plot: &Plot, codes: &[&str]) -> bool {
    let text = settle(text.to_string(), plot, Path::new(""));
    let Ok((film, _)) = film::read(&text, Path::new("")) else { return true };
    let main = film.scenes[0].id.clone();
    crate::check::check(&film).iter().any(|p| p.place == main && codes.contains(&p.code))
}

pub fn settle(text: String, plot: &Plot, out: &Path) -> String {
    let mut text = text;
    let mut film = None;
    for turn in 0..=plot.causes.len() {
        let Ok((f, bad)) = film::read(&text, out) else { return text };
        let wrong: Vec<_> = bad.iter().filter(|p| p.code == "cause").collect();
        if wrong.is_empty() {
            film = Some(f);
            break;
        }
        let mut any = false;
        for (words, plain) in &plot.causes {
            let quoted = format!("\"{words}\"");
            if text.contains(&quoted) && (turn == plot.causes.len() || wrong.iter().any(|p| p.text.contains(words.as_str()))) {
                text = text.replace(&quoted, &format!("\"{plain}\""));
                any = true;
            }
        }
        if !any {
            return text;
        }
    }
    let Some(film) = film else { return text };
    let mut lines: Vec<String> = vec![];
    let who = |id: &str| track::find(&film, id, 0);
    let live = |words: &str| film.causes.iter().any(|c| c.words.starts_with(words));
    for (thing, ground) in &plot.falls {
        if ground.is_empty() {
            let begun = film.causes.iter().find(|c| c.words == format!("{thing} lands")).map(|c| c.film).or_else(|| crate::loft::at(&text, thing)).is_some_and(|t| t < 0.5);
            lines.push(format!("<expect what=\"{thing}\" moves=\"down {}\" to=\"{thing} lands\"/>", if begun { "1" } else { "3" }));
        } else {
            lines.push(format!("<expect what=\"{thing}\" touches=\"{ground}\" at=\"{thing} lands\"/>"));
        }
    }
    for id in plot.moved.iter().filter(|m| !plot.falls.iter().any(|f| f.0 == **m)) {
        let Some(w) = who(id) else { continue };
        let Some(g) = track::life(&film, w).goes.first().copied().filter(|g| !g.open) else { continue };
        let place = |t: f64| if w.solid() { let c = track::clouds(&film, w, t).concat(); (!c.is_empty()).then(|| track::mid(&c)).map(|m| (m[0], -m[1])) } else { track::screen(&film, w, t).map(|r| (r.center().x, r.center().y)) };
        let (Some(a), Some(b)) = (place(g.from.max(0.0)), place(g.to)) else { continue };
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let far = x.abs().max(y.abs());
        if far >= if w.solid() { 0.3 } else { film.w.min(film.h) as f64 * 0.12 } {
            let way = if x.abs() >= y.abs() { if x > 0.0 { "right" } else { "left" } } else if y > 0.0 { "down" } else { "up" };
            let much = if w.solid() { num((far * 9.0).floor() / 10.0) } else { format!("{}px", (far * 0.09).floor() * 10.0) };
            lines.push(format!("<expect what=\"{id}\" moves=\"{way} {much}\" from=\"{id} starts\" to=\"{id} ends\"/>"));
            if w.solid() {
                lines.push(format!("<expect what=\"{id}\" seen=\"60%\" from=\"{id} starts\" to=\"{id} ends\"/>"));
            }
        }
    }
    for (a, b) in plot.links.iter().filter(|l| live(&l.0)) {
        lines.push(format!("<expect what=\"{a}\" before=\"{b}\"/>"));
    }
    if let Some(w) = who(&plot.hero) {
        let at = film.scenes[w.scene()].dur * 0.5;
        let frame = vello_cpu::kurbo::Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
        if let Some(r) = track::screen(&film, w, at).map(|r| r.intersect(frame)).filter(|r| r.width() > 0.0 && r.height() > 0.0) {
            let share = (r.area() / frame.area() * 90.0).floor();
            if share >= 3.0 {
                lines.push(format!("<expect what=\"{}\" fills=\"{share}%\" at=\"{}s\"/>", plot.hero, num(at)));
            }
        }
        lines.push(format!("<expect what=\"{}\" stays=\"in frame\"/>", plot.hero));
    }
    let close = (!plot.title.is_empty()).then(|| format!("<expect what=\"{}\" still=\"1s\"/>", plot.title));
    let mark = "  </scene>";
    let put = |text: &str, at: usize, list: &[String]| format!("{}{}{}", &text[..at], list.iter().map(|l| format!("    {l}\n")).collect::<String>(), &text[at..]);
    if let (Some(i), Some(c)) = (text.rfind(mark), close) {
        text = put(&text, i, &[c]);
    }
    if let Some(i) = text.find(mark) {
        text = put(&text, i, &lines);
    }
    text
}

fn lower(line: &str, told: &str) -> Option<String> {
    let had = |key: &str| line.split(&format!("{key}=\"")).nth(1)?.split('"').next().map(str::to_string);
    if let Some(v) = had("fills") {
        let real: f64 = told.split("its box fills ").nth(1)?.split('%').next()?.parse().ok()?;
        let now = (real * 0.9).floor();
        return (now >= 3.0).then(|| line.replacen(&format!("fills=\"{v}\""), &format!("fills=\"{now}%\""), 1));
    }
    if let Some(v) = had("seen") {
        let real: f64 = told.split(": only ").nth(1)?.split('%').next()?.parse().ok()?;
        let now = (real * 0.9).floor();
        if now >= 30.0 {
            return Some(line.replacen(&format!("seen=\"{v}\""), &format!("seen=\"{now}%\""), 1));
        }
        let (from, to) = (had("from").filter(|f| f.ends_with(" starts"))?, had("to")?);
        return Some(line.replacen(&format!("from=\"{from}\" to=\"{to}\""), &format!("at=\"{to}\""), 1));
    }
    let v = had("moves")?;
    let (way, far) = v.split_once(' ')?;
    let part = told.split("it goes ").nth(1)?.split([',', ';']).next()?;
    let real: f64 = part.split(" and ").find(|p| p.contains(way))?.split(' ').next()?.parse().ok()?;
    let (now, least) = if far.ends_with("px") { (format!("{}px", (real * 0.09).floor() * 10.0), 20.0) } else { (num((real * 9.0).floor() / 10.0), 0.2) };
    (real >= least).then(|| line.replacen(&format!("moves=\"{v}\""), &format!("moves=\"{way} {now}\""), 1))
}

pub fn renew(text: String, out: &Path) -> (String, String) {
    let mut text = text;
    let mut last = None;
    let mut mended: Option<Vec<String>> = None;
    for _ in 0..14 {
        let Ok((film, bad)) = film::read(&text, out) else { break };
        let wrong = expect::answers_of(&film, &|p| mended.as_ref().is_none_or(|m| text.lines().nth(p.line.wrapping_sub(1)).is_some_and(|l| m.iter().any(|x| x == l)))).1;
        last = Some(film);
        if bad.iter().any(|b| b.error) {
            break;
        }
        let mut wrong: Vec<_> = wrong.iter().filter_map(|p| Some((p.text.rsplit("(line ").next()?.split(')').next()?.parse::<usize>().ok()?, &p.text))).collect();
        wrong.sort_by_key(|w| std::cmp::Reverse(w.0));
        wrong.dedup_by_key(|w| w.0);
        if wrong.is_empty() {
            break;
        }
        let mut lowered = vec![];
        for (n, told) in wrong {
            let line = text.lines().nth(n.wrapping_sub(1)).unwrap_or("").to_string();
            lowered.push(line.clone());
            text = match lower(&line, told) {
                Some(l) if l != line => {
                    lowered.push(l.clone());
                    text.split_inclusive('\n').enumerate().map(|(k, old)| if k + 1 == n { old.replacen(&line, &l, 1) } else { old.to_string() }).collect()
                }
                _ => drop_line(&text, n),
            };
        }
        mended = Some(lowered);
    }
    let Some(film) = last else { return (text, String::new()) };
    let mut said = String::new();
    if !film.causes.is_empty() {
        said += "Times written as causes, so a change to the first one carries the rest along:\n";
        film.causes.iter().for_each(|c| said += &format!("  {:>5} s  {} {}  when {}\n", cause::neat(c.film), c.who, c.key, c.words));
    }
    if !film.pledges.is_empty() {
        said += &format!("{} promises (<expect>) say what must stay true. `check` answers each. Change one only when the film should change.\n", film.pledges.len());
    }
    (text, said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_promise_written_twice_is_mended_twice() {
        let broken = "<expect what=\"#box\" at=\"1s\" fills=\"60%\"/>\n".repeat(2);
        let text = format!("<film width=\"400\" height=\"400\">\n<scene duration=\"2s\">\n<div id=\"box\" style=\"position:absolute; left:0px; top:0px; width:200px; height:200px; background:#f00\"></div>\n{broken}</scene>\n</film>\n");
        let (mended, _) = renew(text, Path::new(""));
        let (film, _) = film::read(&mended, Path::new("")).unwrap();
        assert!(expect::answers(&film).1.is_empty(), "{mended}");
        assert_eq!(mended.matches("fills=\"22%\"").count(), 2, "{mended}");
    }

    #[test]
    fn every_broken_promise_is_mended_however_many_there_are() {
        let broken: String = (0..20).map(|k| format!("<expect what=\"#box\" at=\"1s\" fills=\"{}%\"/>\n", 60 + k)).collect();
        let text = format!("<film width=\"400\" height=\"400\">\n<scene duration=\"2s\">\n<div id=\"box\" style=\"position:absolute; left:0px; top:0px; width:200px; height:200px; background:#f00\"></div>\n{broken}</scene>\n</film>\n");
        let (film, bad) = film::read(&text, Path::new("")).unwrap();
        assert!(bad.iter().all(|b| !b.error), "{:?}", bad.iter().map(|b| &b.text).collect::<Vec<_>>());
        assert_eq!(expect::answers(&film).1.len(), 20);
        let (mended, _) = renew(text.clone(), Path::new(""));
        let (film, _) = film::read(&mended, Path::new("")).unwrap();
        assert!(expect::answers(&film).1.is_empty(), "{mended}");
        assert_eq!(mended.matches("fills=\"22%\"").count(), 20, "{mended}");
    }
}
