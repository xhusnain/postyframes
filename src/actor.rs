use crate::plot::num;

const WOMEN: [&str; 8] = ["woman", "girl", "lady", "mother", "grandmother", "daughter", "sister", "waitress"];
const MEN: [&str; 8] = ["man", "boy", "gentleman", "father", "grandfather", "son", "brother", "waiter"];
const ANY: [&str; 22] = ["person", "child", "kid", "worker", "runner", "walker", "customer", "passenger", "neighbour", "neighbor", "traveller", "traveler", "commuter", "visitor", "guest", "driver", "teacher", "student", "farmer", "gardener", "somebody", "someone"];
const YOUNG: [&str; 4] = ["girl", "boy", "child", "kid"];
const DOES: [(&str, &[&str]); 13] = [
    ("hurry", &["hurries", "hurrying", "rushes", "rushing", "hastens"]),
    ("run", &["runs", "running", "races", "jogs", "sprints"]),
    ("walk", &["walks", "walking", "strolls", "wanders", "arrives", "enters", "comes", "steps", "passes"]),
    ("stand", &["stands up", "gets up"]),
    ("sit", &["sits", "sitting"]),
    ("mop", &["mops", "mopping", "wipes", "wiping", "sweats", "sweating"]),
    ("wave", &["waves", "waving", "greets"]),
    ("cheer", &["cheers", "cheering", "celebrates"]),
    ("think", &["thinks", "wonders"]),
    ("phone", &["phones", "calls"]),
    ("talk", &["talks", "speaks", "tells", "explains"]),
    ("nod", &["nods"]),
    ("hold", &["holds"]),
];
const WAYS: [&str; 3] = ["hurry", "run", "walk"];
const SEATS: [&str; 3] = ["bench", "chair", "sofa"];
pub const SMALL: [&str; 9] = ["rabbit", "hedgehog", "cat", "dog", "bird", "bee", "butterfly", "fish", "paw"];
const BIG: [&str; 20] = ["house", "shop", "van", "car", "bus", "truck", "train", "plane", "building", "tree", "mountain", "sun", "moon", "star", "cloud", "fence", "streetlamp", "trafficlight", "table", "bed"];

pub struct Actor {
    pub word: String,
    look: &'static str,
    young: bool,
    pub clauses: Vec<usize>,
    acts: Vec<(usize, &'static str)>,
    pub carries: Option<String>,
    pub seat: Option<String>,
    left: bool,
}

pub struct Shown {
    pub place: String,
    pub line: String,
    pub does: String,
    pub left: &'static str,
}

pub fn clauses(seen: &str) -> Vec<Vec<String>> {
    seen.to_lowercase().split(['.', ';']).map(|s| s.replace(" and ", ", ").replace(" then ", ", then ").split(',').map(str::to_string).collect()).collect()
}

fn words(clause: &str) -> Vec<&str> {
    clause.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect()
}

pub fn human(w: &str) -> bool {
    WOMEN.contains(&w) || MEN.contains(&w) || ANY.contains(&w)
}

pub fn man(w: &str) -> bool {
    MEN.contains(&w)
}

pub fn woman(w: &str) -> bool {
    WOMEN.contains(&w)
}

pub fn act(clause: &str) -> Option<&'static str> {
    let all = words(clause);
    let here = |v: &str| all.windows(v.split(' ').count()).position(|w| w.join(" ") == v);
    DOES.iter().filter_map(|d| d.1.iter().filter_map(|v| here(v)).min().map(|i| (i, d.0))).min_by_key(|x| x.0).map(|x| x.1)
}

pub fn read(seen: &str, find: &dyn Fn(&str) -> Option<String>) -> Option<Actor> {
    let mut out: Option<Actor> = None;
    let mut last = false;
    for (nth, (part, clause)) in clauses(seen).into_iter().flat_map(|s| s.into_iter().enumerate()).enumerate() {
        let all = words(&clause);
        let person = all.iter().enumerate().position(|(i, w)| [&WOMEN[..], &MEN, &ANY].iter().any(|l| l.contains(w)) && all.get(i + 1) != Some(&"s") && (i == 0 || !matches!(all[i - 1], "no" | "without")));
        let thing = all.iter().position(|w| find(w).is_some());
        let verb = act(&clause).and_then(|a| all.iter().position(|w| DOES.iter().any(|d| d.0 == a && d.1.iter().any(|v| v.split(' ').next() == Some(*w)))));
        let named = person.filter(|p| thing.is_none_or(|t| *p < t));
        let again = all.iter().take(3).position(|w| matches!(*w, "he" | "she" | "they")).filter(|p| thing.is_none_or(|t| *p < t));
        let bare = all.iter().find(|w| **w != "then").is_some_and(|w| thing.is_none_or(|t| t > 0) && !matches!(*w, "a" | "an" | "the" | "its" | "their" | "one" | "two" | "three" | "it" | "everything"));
        let silent = last && person.is_none() && (verb.is_some_and(|v| v <= 1 && thing.is_none_or(|t| v < t)) || part > 0 && bare);
        last = match (&out, named, again) {
            (None, Some(_), _) => true,
            (Some(a), Some(p), _) => all[p] == a.word,
            (Some(_), None, Some(_)) => true,
            _ => silent,
        };
        if !last {
            continue;
        }
        let who = out.get_or_insert_with(|| {
            let word = all[named.unwrap_or(0)];
            let look = if WOMEN.contains(&word) { "bun" } else if MEN.contains(&word) { "short" } else { "curly" };
            Actor { word: word.into(), look, young: YOUNG.contains(&word), clauses: vec![], acts: vec![], carries: None, seat: None, left: false }
        });
        who.clauses.push(nth);
        who.acts.extend(act(&clause).map(|a| (nth, a)));
        for (i, w) in all.iter().enumerate() {
            let Some(name) = find(w) else { continue };
            let before = &all[i.saturating_sub(3)..i];
            if SEATS.contains(&name.as_str()) && clause.contains(" on ") {
                who.seat = Some(name);
            } else if before.iter().any(|b| matches!(*b, "with" | "carrying" | "carries" | "holding" | "holds")) && !BIG.contains(&name.as_str()) {
                who.carries = Some(name);
            }
        }
    }
    let mut who = out.filter(|a| !a.acts.is_empty())?;
    if who.seat.is_none() && who.acts.iter().any(|a| a.1 == "sit") {
        who.seat = Some("bench".into());
    }
    if !who.acts.iter().any(|a| a.1 == "sit") {
        who.seat = None;
    }
    let mut ways = 0;
    who.acts.retain(|a| {
        ways += usize::from(WAYS.contains(&a.1));
        !WAYS.contains(&a.1) || ways == 1
    });
    if who.carries.is_some() && who.acts.len() > 1 {
        who.left = who.acts.iter().any(|a| a.1 == "mop");
        who.acts.retain(|a| a.1 != "mop");
    }
    who.acts.dedup_by_key(|a| a.1);
    Some(who)
}

pub fn quiet(seen: &str) -> String {
    let Some(who) = read(seen, &|_| None) else { return crate::pick::greets(seen) };
    clauses(seen).into_iter().flatten().enumerate().map(|(i, c)| if who.clauses.contains(&i) { words(&c).into_iter().filter(|w| !DOES.iter().any(|d| d.1.contains(w))).collect::<Vec<_>>().join(" ") } else { c }).collect::<Vec<_>>().join(", ")
}

impl Actor {
    pub fn zone(&self, w: f64, h: f64, floor: f64) -> f64 {
        let high = self.high(w, h, floor);
        (high * if self.seat.is_some() { 0.78 } else { 0.56 }).max(w * 0.24)
    }

    pub fn high(&self, w: f64, h: f64, floor: f64) -> f64 {
        (floor * if h > w { 0.7 } else { 0.94 }).min(w * 0.62) * if self.young { 0.76 } else { 1.0 }
    }

    pub fn steps(&self) -> impl Iterator<Item = usize> + '_ {
        self.acts.iter().map(|a| a.0)
    }

    pub fn before(&self, nth: usize) -> usize {
        self.acts.iter().filter(|a| a.0 < nth).count()
    }

    pub fn show(&self, (w, h, floor): (f64, f64, f64), zone: f64, slot: f64, order: &[usize], (colors, palette): (&str, &[&str]), night: bool) -> Shown {
        let high = self.high(w, h, floor);
        let unit = high / 6.86;
        let stop = (zone * if self.seat.is_some() { 0.6 } else { 0.54 }).round();
        let first = self.acts.first().map_or("", |a| a.1);
        let start = if WAYS.contains(&first) { (-high * 0.16).round() } else { stop };
        let mut does: Vec<String> = vec![];
        let mut free = 0.0_f64;
        for (i, (nth, name)) in self.acts.iter().enumerate() {
            let at = (order.iter().position(|o| o == nth).unwrap_or(i) as f64 * slot).max(free);
            let said = if i == 0 { String::new() } else { format!(" at {}s", num(at)) };
            if WAYS.contains(name) {
                let to = if i == 0 { stop } else { stop + (zone.min(high) * 0.3).round() };
                let far = (to - if i == 0 { start } else { stop }) / unit;
                let least = match *name { "run" => (far / 4.0 + 1.5) * 0.3, "hurry" => (far / 2.7 + 1.5) * 0.36, _ => (far / 2.6 + 1.5) * 0.46 };
                let long = (slot * 0.95).max(least).min((far / 2.0 + 1.5) * 0.62).max(least);
                does.push(format!("{name} {}{said} for {}s", num(to), num(long)));
                free = at + long + 0.05;
            } else {
                does.push(format!("{name}{said}"));
                free = at + if matches!(*name, "sit" | "stand") { 0.9 } else { 0.5 };
            }
        }
        let does = does.join(", ");
        let place = self.seat.as_ref().map_or(String::new(), |s| {
            let (size, x) = (high * 0.56, stop - high * 0.18);
            format!("      <thing name=\"{s}\" id=\"{s}\" x=\"{}\" y=\"{}\" size=\"{}\" colors=\"{}\"/>\n", num(x.round()), num((floor - size * 0.42).round()), num(size.round()), crate::natural::natural(s, colors, palette))
        });
        let tones: Vec<&str> = colors.split(' ').collect();
        let clothes = format!("top=\"{}\" legs=\"{}\"", tones.get(1).unwrap_or(&"#e4572e"), if night { "#8d9bb5" } else { "#2c3e4a" });
        let held = self.carries.as_ref().map(|c| {
            let size = (high * 0.3).round();
            format!("<thing name=\"{c}\" x=\"0\" y=\"{}\" size=\"{}\" colors=\"{}\"/>", num((size * 0.42).round()), num(size), crate::natural::natural(c, colors, palette))
        });
        let line = format!("      <person id=\"{0}\" look=\"{1}\" {clothes} x=\"{2}\" y=\"{3}\" size=\"{4}\" does=\"{does}\"{5}\n", self.word, self.look, num(start), num(floor + 1.0), num(high.round()), held.map_or("/>".to_string(), |h| format!(">{h}</person>")));
        Shown { place, line, does, left: if self.left { ". Left out: mop, because that hand carries something" } else { "" } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(w: &str) -> Option<String> {
        ["bus", "suitcase", "bench", "rabbit", "door", "heart", "fence"].iter().find(|n| **n == w).map(|n| n.to_string())
    }

    #[test]
    fn a_person_does_what_the_sentence_says_and_things_keep_their_own_verbs() {
        let who = read("A man hurries along a street with a suitcase and stops under a street lamp, tired. He sits down on a bench. A bus rolls in from the left and halts in front of him, its door opens, and he waves.", &find).unwrap();
        assert_eq!((who.word.as_str(), who.carries.as_deref(), who.seat.as_deref()), ("man", Some("suitcase"), Some("bench")));
        assert_eq!(who.acts.iter().map(|a| a.1).collect::<Vec<_>>(), ["hurry", "sit", "wave"]);
        let who = read("A rabbit sits alone beside a fence. A woman walks up to it, stops and waves. The rabbit hops towards her and a heart rises.", &find).unwrap();
        assert_eq!((who.word.as_str(), who.acts.iter().map(|a| a.1).collect::<Vec<_>>(), who.seat), ("woman", vec!["walk", "wave"], None));
        let who = read("A girl walks along carrying a suitcase, mopping her brow under a big sun. She sits on a bench, opens the suitcase and nods. Steam rises.", &find).unwrap();
        assert_eq!((who.acts.iter().map(|a| a.1).collect::<Vec<_>>(), who.left, who.clauses.len()), (vec!["walk", "sit", "nod"], true, 5));
        assert!(read("The waves roll in and a bus waits. A person's hand opens a door.", &find).is_none());
        assert!(!quiet("A woman stops and waves.").contains("waves") && quiet("The waves roll in.").contains("waves"));
    }
}
