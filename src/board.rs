use crate::{frame, plot, sets};
use std::fmt::Write;

const LONG: usize = 38;
const TRADES: [&str; 40] = [
    "baker", "plumber", "barista", "chef", "cook", "doctor", "nurse", "postman", "courier", "mechanic", "painter", "builder", "tailor", "barber", "hairdresser", "pilot", "singer", "dancer", "artist", "writer", "scientist", "astronaut", "fisherman", "sailor", "carpenter", "electrician",
    "cyclist", "hiker", "swimmer", "player", "shopkeeper", "seller", "cashier", "librarian", "photographer", "flatmate", "couple", "family", "parent", "dad",
];
const INSIDE: [&str; 7] = ["behind the window", "behind a window", "in through a window", "in through the window", "goes inside", "inside the house", "through the door"];

const EMPTY: [&str; 14] = ["among", "stay", "others", "tangle", "head", "hand", "row", "pair", "pile", "group", "half", "corner", "lot", "sound"];

struct Shot {
    from: f64,
    to: f64,
    place: Option<&'static str>,
    lines: Vec<String>,
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn place(s: &str, first: bool) -> Option<&'static str> {
    let low = s.to_lowercase();
    if INSIDE.iter().any(|k| low.contains(k)) && !(low.contains("out of the window") || first) {
        return Some("room");
    }
    let named = low.split_whitespace().find_map(sets::named);
    named.or_else(|| sets::stands(&low).filter(|_| first || low.starts_with("there ")))
}

fn shots(lines: &[String], main: f64) -> Vec<Shot> {
    let step = main / lines.len().max(1) as f64;
    let mut out: Vec<Shot> = vec![];
    for (i, s) in lines.iter().enumerate() {
        let here = place(s, i == 0);
        let to = ((i + 1) as f64 * step * 10.0).round() / 10.0;
        match out.last_mut() {
            Some(l) if here.is_none() || here == l.place => {
                l.to = to;
                l.lines.push(s.clone());
            }
            last => {
                let from = last.map_or(0.0, |l| l.to);
                out.push(Shot { from, to, place: here, lines: vec![s.clone()] });
            }
        }
    }
    out
}

fn spans(count: usize, main: f64, cuts: &[f64]) -> Vec<(f64, f64)> {
    let mut at: Vec<f64> = vec![0.0];
    for i in 1..count {
        let even = (i as f64 * main / count as f64 * 10.0).round() / 10.0;
        let near = cuts.iter().copied().filter(|c| (c - even).abs() <= 1.7 && *c > at[at.len() - 1] + 1.0).min_by(|a, b| (a - even).abs().total_cmp(&(b - even).abs()));
        at.push(near.unwrap_or(even));
    }
    at.push(main);
    at.windows(2).map(|p| (p[0], p[1])).collect()
}

fn people(s: &str) -> Vec<(String, String)> {
    let all = words(s);
    let mut out: Vec<(String, String)> = vec![];
    for (i, w) in all.iter().enumerate() {
        let one = crate::stage::one(w);
        if !(crate::actor::human(&one) || TRADES.contains(&one.as_str())) || out.iter().any(|o| o.0 == one) {
            continue;
        }
        let before = i.checked_sub(1).map_or("", |k| all[k].as_str());
        let after = all.get(i + 1).map_or("", String::as_str);
        if one == "player" && ["record", "music", "cd", "video", "dvd", "media"].contains(&before) || one == "couple" && after == "of" || one == "pilot" && after == "light" {
            continue;
        }
        let old = all[i.saturating_sub(2)..i].iter().any(|b| ["old", "older", "elderly"].contains(&b.as_str())) || one.starts_with("grand");
        let look = if crate::actor::woman(&one) { " look=\"bun\"" } else { "" };
        let near = &all[i + 1..all.len().min(i + 5)];
        let on = crate::people::WORN.iter().map(|k| k.0).find(|k| near.iter().any(|n| n == k)).or(match one.as_str() {
            "baker" | "chef" | "cook" => Some("chefhat"),
            "plumber" | "mechanic" | "courier" | "postman" => Some("cap"),
            "builder" => Some("helmet"),
            "farmer" | "gardener" => Some("strawhat"),
            _ => None,
        });
        let wears = on.map_or(String::new(), |k| format!(" wears=\"{k}\""));
        let apron = if ["baker", "chef", "cook", "barista", "waiter", "waitress"].contains(&one.as_str()) { " apron=\"#fffaf0\"" } else { "" };
        out.push((one, format!("{look}{}{wears}{apron}", if old { " hair=\"#dcdcdc\"" } else { "" })));
    }
    out
}

fn things(s: &str) -> Vec<(String, &'static str)> {
    let text = crate::pick::joined(s);
    let said = words(&text);
    let mut out: Vec<(usize, String, &'static str)> = vec![];
    for t in crate::pick::for_brief(&text) {
        let fits = |w: &String| {
            let bare = [Some(w.as_str()), w.strip_suffix("es"), w.strip_suffix('s')];
            bare.contains(&Some(t.0))
        };
        if let Some(i) = said.iter().position(fits) && !out.iter().any(|o| o.0 == i || o.2 == t.0) {
            out.push((i, said[i].clone(), t.0));
        }
    }
    out.sort_by_key(|o| o.0);
    out.into_iter().filter(|o| sets::named(&o.1).is_none()).map(|o| (o.1, o.2)).collect()
}

fn part<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    s.split_once(a)?.1.split_once(b).map(|p| p.0)
}

fn safe(s: &str) -> String {
    s.replace("--", "-").replace('<', "(").replace('>', ")")
}

pub fn instead(seen: &str, film: &str, said: &str) -> Option<(String, String)> {
    let text = &crate::asked::moving(seen.split_once(":**").map_or(seen, |b| b.1));
    if film.contains("<world") || film.contains("<model ") || words(text).len() < LONG {
        return None;
    }
    let lines = frame::told(text);
    if lines.len() < 2 {
        return None;
    }
    let size = |k: &str| part(film, &format!("{k}=\""), "\"")?.parse::<f64>().ok();
    let (w, h) = (size("width")?, size("height")?);
    let main: f64 = part(film.split_once("<scene ")?.1, "duration=\"", "s\"")?.parse().ok()?;
    let close: f64 = part(film.split_once("<scene id=\"close\"")?.1, "duration=\"", "s\"")?.parse().ok()?;
    let ground = part(film, "background: #", ";")?;
    let hue = part(film, "--accent: #", " ")?;
    let ink = part(film, "color: #", ";")?;
    let css = |k: &str| part(film.split_once(".word {")?.1, &format!("{k}: "), "px")?.parse::<f64>().ok();
    let under = css("top")? + css("height")?;
    let shown: Vec<&str> = film.split("<h1 ").skip(1).filter_map(|p| part(p, ">", "</h1>")).collect();
    let all = shots(&lines, main);
    let acted = film.split("<person ").skip(1).filter_map(|p| part(p, "does=\"", "\"")).any(|d| d.contains(", "));
    if all.len() == 1 && (acted || all[0].place.is_none() && people(text).is_empty()) {
        return None;
    }
    let cuts: Vec<f64> = all.iter().skip(1).map(|s| s.from).collect();
    let spans = spans(shown.len(), main, &cuts);
    let floor = (h * 0.88).round();
    let clear = (under / h + 0.03).clamp(0.05, 0.6);
    let colors = format!("#{hue} #{ink} #fff8ee #1c1c24");
    let scene = film.find("  <scene ")?;
    let end = film.find("  <scene id=\"close\"")?;
    let mut out = film[..scene].split_inclusive('\n').filter(|l| !l.contains("#stage") && !l.contains("@keyframes") && !l.trim_start().starts_with("<expect")).collect::<String>().replacen("  </style>", "    .picture { position: absolute; left: 0px; top: 0px; width: 100%; height: 100% }\n  </style>", 1);
    let (mut plan, mut lacks): (String, Vec<String>) = (String::new(), vec![]);
    for (n, s) in all.iter().enumerate() {
        let (k, long) = (n + 1, s.to - s.from);
        let set = s.place.map_or(String::new(), |p| format!("      <set name=\"{p}\" colors=\"#{ground} {} #{hue}\" clear=\"{clear:.2}\" floor=\"0.86\"/>\n", crate::grounds::glow(&format!("#{hue}"))));
        let _ = write!(out, "  <scene id=\"scene{k}\" duration=\"{long:.1}s\"{} camera=\"1.06\" style=\"padding: 0px\">\n    <svg class=\"picture\" viewBox=\"0 0 {w} {h}\">\n{set}", if n > 0 { " enter=\"cut\"" } else { "" });
        let step = long / s.lines.len() as f64;
        for (i, l) in s.lines.iter().enumerate() {
            let _ = writeln!(out, "      <let beat{}=\"ramp(t, {:.1}, {:.1})\"/> <!-- {} -->", i + 1, i as f64 * step, (i as f64 + 0.85) * step, safe(l));
        }
        let whole = s.lines.join(" ");
        let who = people(&whole);
        let you = if ["sofa", "couch", "bench"].iter().any(|k| words(&whole).iter().any(|w| w == k)) { " faces=\"you\"" } else { "" };
        let what: Vec<_> = things(&whole).into_iter().filter(|t| !who.iter().any(|w| w.1.contains(&format!("wears=\"{}\"", t.1)))).collect();
        let count = (who.len() + what.len()).max(1) as f64;
        let mut ready = vec![];
        for (i, (word, look)) in who.iter().enumerate() {
            ready.push(format!("<person id=\"{word}{k}\" x=\"{:.0}\" y=\"{floor}\" size=\"{:.0}\"{look}{you} does=\"{}\"/>", w * (i as f64 + 0.5) / count, h * 0.5, crate::actor::act(&whole).unwrap_or("stand")));
        }
        for (i, (word, name)) in what.iter().enumerate() {
            let e = plot::extent(name);
            let side = (w * 0.4 / (e.2 - e.0)).min(h * 0.34 / (e.3 - e.1)) * 100.0;
            let x = w * ((i + who.len()) as f64 + 0.5) / count;
            ready.push(format!("<thing name=\"{name}\" id=\"{word}{k}\" x=\"{x:.0}\" y=\"{:.0}\" size=\"{side:.0}\" colors=\"{}\"/>", floor - (e.3 - 50.0) * side / 100.0, crate::natural::natural(name, &colors, &[])));
        }
        let open: Vec<String> = frame::heads_of(&whole).into_iter().filter(|o| !who.iter().any(|x| x.0 == *o) && !what.iter().any(|x| crate::stage::one(&x.0) == *o || x.1 == o) && sets::named(o).is_none() && !o.ends_with("ing") && !EMPTY.contains(&o.as_str())).collect();
        if !ready.is_empty() {
            let _ = writeln!(out, "      <!-- ready lines, to copy, place and size:\n        {}\n      -->", ready.join("\n        "));
        }
        let _ = writeln!(out, "      <g id=\"picture{k}\" data-empty=\"picture{k}\"><!-- the picture of this scene: the floor is at y {floor}, words end at y {under:.0}. Take out data-empty when it is drawn --></g>\n    </svg>", );
        for (i, (from, to)) in spans.iter().enumerate().filter(|(_, x)| x.1 > s.from + 0.05 && x.0 < s.to - 0.05) {
            let (a, b) = (from - s.from, to - s.from);
            let again = if a < -0.05 { format!("-in{k}") } else { String::new() };
            let comes = if a > 0.05 { format!(" at=\"{a:.1}s\" style=\"animation: rise 0.28s soft both\"") } else { String::new() };
            let goes = if b < long - 0.05 { format!(" until=\"{b:.1}s\"") } else { String::new() };
            let _ = writeln!(out, "    <h1 id=\"words{}{again}\" class=\"word\" fit=\"2\"{comes}{goes}>{}</h1>", i + 1, shown[i]);
        }
        out += "  </scene>\n";
        let _ = writeln!(plan, "  {:>4.1}–{:.1} s  scene{k}{}: {}", s.from, s.to, s.place.map_or(String::new(), |p| format!(" (place: {p})")), safe(&whole));
        lacks.extend(open);
    }
    let last = film[end..].replace("open #stage 0.6s", "cut").replace("wipe 0.6s", "cut");
    let (a, b) = (last.find("<ending ")?, last.find("</ending>")?);
    let inner = a + last[a..].find('>')? + 1;
    out += &format!("{}\n      <!-- the last place or the main thing of the film again, large, at rest and in its best pose, not a small badge on a plain ground: <svg viewBox=\"0 0 100 100\" style=\"width: 100%\"> … </svg> -->\n    {}", &last[..inner], &last[b..]);
    lacks.sort();
    lacks.dedup();
    let first = said.split(". Stage:").next().unwrap_or("");
    let named = part(&last, "<ending name=\"", "\"").unwrap_or("");
    let none = if lacks.is_empty() { String::new() } else { format!("  No ready drawing, so draw them: {}\n", lacks.join(", ")) };
    let said = format!("{first}. A STORYBOARD: this brief tells a story, and a story wants its own pictures, so nothing is drawn for you.\n{plan}  {main:>4.1}–{:.1} s  the close: \"{named}\"\n{none}  Ready: size, colours, words and their times, a scene for each place, beat1, beat2 … (0 to 1) for each sentence. Each scene holds copy lines for the people and things the library has: place them so that they do what the sentence says, at half the picture height or more, something already happening at 0 s.\n  A drawing you need twice: put <g id=\"cup\"> in <defs>, then <use href=\"#cup\" x=\"300\" y=\"500\"/>. `postyframes things person` shows what people can do, `postyframes sets flat` the places. Wrong place or cut: change name=, or join two scenes\n", main + close);
    Some((out, said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_is_told_from_a_thing_with_the_same_name() {
        let who = |s: &str| people(s).into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert!(who("A record player turns beside a couple of cups and the pilot light.").is_empty());
        assert_eq!(who("A couple waves to the pilot and a baker."), ["couple", "pilot", "baker"]);
        assert!(people("A man with headphones walks.")[0].1.contains("wears=\"headphones\""));
    }

    #[test]
    fn a_new_place_is_a_new_scene_and_the_words_change_at_a_cut() {
        let lines = ["A woman sits in a kitchen.", "She folds a kite.", "It flies over the roofs of the town."].map(String::from);
        let all = shots(&lines, 9.0);
        assert_eq!(all.iter().map(|s| (s.from, s.to, s.place)).collect::<Vec<_>>(), [(0.0, 6.0, Some("desk")), (6.0, 9.0, Some("street"))]);
        assert_eq!(spans(2, 9.0, &[6.0]), [(0.0, 6.0), (6.0, 9.0)]);
    }
}
