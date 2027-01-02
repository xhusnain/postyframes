use crate::{
    attempt::{self, Base, Size},
    film::{Film, Kind},
    past::{self, Log},
    points, review, see,
    source::{self, Files, Patch, Source, Trace},
    style::timed,
};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub struct Work {
    undo: Vec<(Files, Files, String)>,
    redo: Vec<(Files, Files, String)>,
}

type Fail = (u16, String);

fn no<T>(text: impl Into<String>) -> Result<T, Fail> {
    Err((422, text.into()))
}

fn short(v: f64, digits: usize) -> String {
    let t = format!("{v:.digits$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.into() }
}

fn sec(v: f64) -> String {
    format!("{}s", short(v, 2))
}

fn number(src: &Source, i: usize, name: &str) -> Result<Option<f64>, String> {
    match src.attr(i, name) {
        None => Ok(None),
        Some(v) if v.trim_end_matches("ms").trim_end_matches('s').parse::<f64>().is_ok() => Ok(timed(v)),
        Some(v) => Err(v.to_string()),
    }
}

fn block(name: &str) -> bool {
    !matches!(name, "span" | "b" | "strong" | "em" | "i" | "br" | "li" | "tr" | "td" | "th" | "scene" | "film" | "small" | "mark" | "u")
}

fn simple(src: &Source, i: usize) -> Option<String> {
    let t = &src.tags[i];
    let end = src.text(t.file, t.open.start..t.end).rfind("</").map(|e| t.open.start + e).filter(|e| *e >= t.open.end)?;
    let inner = src.text(t.file, t.open.end..end);
    let flat = inner.replace("<br/>", "\n").replace("<br />", "\n").replace("<br>", "\n");
    if flat.contains('<') || flat.contains('{') || flat.trim().is_empty() {
        return None;
    }
    let lines: Vec<String> = flat.split('\n').map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    let text = if inner.contains("<br") { lines.join("\n") } else { lines.join(" ") };
    Some(source::plain(text.trim()).replace("&#123;", "{").replace("&#125;", "}"))
}

fn sound(src: &Source, i: usize) -> String {
    let t = &src.tags[i];
    let first = |k: &str| ["src", "name", "make", "voice"].iter().position(|w| *w == k).unwrap_or(9);
    let mut own: Vec<(&str, &str)> = t.attrs.iter().map(|a| (a.name.as_str(), src.text(t.file, a.value.clone()))).collect();
    own.sort_by_key(|a| first(a.0));
    let all: String = own.into_iter().map(|(k, v)| if v.is_empty() { format!(" {k}") } else { format!(" {k}=\"{v}\"") }).collect();
    format!("<{}{all}/>", t.name)
}

fn called(src: &Source, i: usize) -> String {
    let t = &src.tags[i];
    if t.name == "scene" {
        let all: Vec<usize> = (0..src.tags.len()).filter(|k| src.tags[*k].name == "scene").collect();
        return src.attr(i, "id").map_or_else(|| format!("Scene {}", all.iter().position(|k| *k == i).unwrap_or(0) + 1), |id| format!("The scene “{id}”"));
    }
    if t.name == "world" {
        return format!("The {}", solid_name(src, i));
    }
    let words = holder(&src.words(i)).map(|h| h.1).or_else(|| simple(src, i));
    words.map_or_else(|| src.title(i), |w| format!("“{}”", crate::tree::short(&w.replace('\n', " "), 40)))
}

fn solid_name(src: &Source, i: usize) -> String {
    let mut all: Vec<&str> = (0..src.tags.len()).filter(|k| src.tags[*k].name == "thing" && src.above(*k).any(|u| u == i)).filter_map(|k| src.attr(k, "name")).collect();
    all.dedup();
    if all.is_empty() || all.len() > 3 { "3D picture".into() } else { format!("3D {}", all.join(", ").replace('-', " ")) }
}

fn lives(film: &Film) -> HashMap<(usize, usize), (f64, f64)> {
    let begun = std::time::Instant::now();
    let least = 1.0 / film.fps as f64;
    let mut out: HashMap<(usize, usize), (f64, f64)> = HashMap::new();
    let mut step = (film.dur / 40.0).max(least);
    let mut times: Vec<f64> = (0..40).map(|k| (k as f64 + 0.5) * step).filter(|t| *t < film.dur).collect();
    loop {
        for t in &times {
            review::facts(film, &[*t], &mut |t, f| {
                let silent = matches!(film.scenes[f.scene].nodes[f.node].kind, Kind::Text(_)) && f.base.is_empty();
                if !silent && f.opacity > 0.02 && f.shown.area() > 1.0 && f.buried.is_none() && f.hidden.is_none_or(|h| h.1 < 0.95) {
                    let near = (t - step / 2.0, t + step / 2.0);
                    let e = out.entry((f.scene, f.node)).or_insert(near);
                    *e = (e.0.min(near.0).max(0.0), e.1.max(near.1).min(film.dur));
                }
            });
            if begun.elapsed().as_millis() > 500 {
                return out;
            }
        }
        if step <= least * 2.0 {
            return out;
        }
        out.values_mut().for_each(|e| *e = (e.0 + step / 4.0, e.1 - step / 4.0));
        step /= 2.0;
        times = (0..(film.dur / step) as usize).map(|k| (k as f64 + 0.5) * step).collect();
    }
}

fn holder(text: &str) -> Option<(String, String)> {
    let (name, v) = text.trim().strip_prefix("{{")?.strip_suffix("}}")?.split_once('|')?;
    (!v.contains("{{")).then(|| (name.trim().to_string(), v.trim().to_string()))
}

pub fn values(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for (i, _) in text.match_indices("{{") {
        let Some((inner, _)) = text[i + 2..].split_once("}}") else { continue };
        if let Some((name, v)) = inner.split_once('|') && name.trim().chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') && !v.contains('\n') && !out.iter().any(|o| o.0 == name.trim()) {
            out.push((name.trim().into(), v.trim().into()));
        }
    }
    out
}

pub fn table(path: &Path, size: Size) -> Result<(Value, Trace), String> {
    let base = Base::bare(path, size)?;
    let (src, film) = (&base.src, &base.film);
    let trace = src.trace(film, path, size);
    let lives = lives(film);
    let start_of = |s: usize| film.scenes[s].start;
    let known: Vec<(String, String)> = src.files.iter().flat_map(|f| values(&f.1)).collect();
    let mut drawn_by = std::collections::HashSet::new();
    let mut scenes = vec![];
    for (k, s) in film.scenes.iter().enumerate() {
        let tag = trace.of(film, (k, 0), None).and_then(|t| std::iter::once(t).chain(src.above(t)).find(|x| src.tags[*x].name == "scene"));
        let raw = tag.and_then(|t| src.attr(t, "duration"));
        scenes.push(json!({"tag": tag, "id": s.id, "from": s.start, "to": s.start + s.dur, "tied": raw.filter(|r| timed(r).is_none() || r.contains("beat") || r.contains("bar")), "line": tag.map(|t| src.spot(t))}));
    }
    let mut items = vec![];
    for i in 0..src.tags.len() {
        let t = &src.tags[i];
        let drawn = src.within(i, "svg");
        let node = if drawn { src.above(i).filter(|k| src.tags[*k].name == "svg").last().and_then(|k| trace.node(k).first().copied()) } else { trace.node(i).first().copied() };
        let Some((s, n)) = node else { continue };
        if !block(&t.name) || src.within(i, "world") || src.above(i).any(|u| simple(src, u).is_some() && src.tags[u].name != "scene") {
            continue;
        }
        trace.node(i).into_iter().for_each(|k| { drawn_by.insert(k); });
        let part = &film.scenes[s].nodes[n];
        let own_time = src.attr(i, "at").is_some() || src.attr(i, "until").is_some();
        let held = holder(&src.words(i)).filter(|h| known.iter().any(|k| k.0 == h.0));
        let words = held.as_ref().map(|h| h.1.clone()).or_else(|| simple(src, i));
        let top = src.tags[i].up.is_some_and(|u| src.tags[u].name == "scene");
        let media = matches!(t.name.as_str(), "img" | "video" | "svg" | "world" | "lottie");
        if drawn && !(own_time || t.name == "text" || src.attr(i, "id").is_some() && t.name == "g") || !drawn && !(own_time || top || media || words.is_some() || matches!(part.kind, Kind::Text(_))) {
            continue;
        }
        let kind = match t.name.as_str() {
            _ if words.is_some() => "words",
            "img" => "picture",
            "video" => "video",
            "world" => "3D",
            "svg" | "lottie" => "drawing",
            _ if drawn => "drawing",
            _ if matches!(part.kind, Kind::Text(_)) => "words",
            _ => "box",
        };
        let zero = start_of(s);
        let seen = lives.get(&(s, n)).copied().unwrap_or((zero, zero + film.scenes[s].dur));
        let (at, until) = (number(src, i, "at"), number(src, i, "until"));
        let from = match &at { Ok(Some(a)) => zero + a, _ => seen.0 };
        let to = match &until { Ok(Some(u)) => zero + u, Ok(None) if drawn => zero + film.scenes[s].dur, _ => seen.1 };
        let name = match (&words, src.attr(i, "id"), src.attr(i, "src")) {
            (Some(w), _, _) => w.replace('\n', " "),
            _ if kind == "words" => match &part.kind {
                Kind::Text(x) if src.words(i).contains("{{") => x.words.split_whitespace().collect::<Vec<_>>().join(" "),
                _ => src.words(i),
            },
            _ if t.name == "world" && src.attr(i, "id").is_none() => solid_name(src, i),
            (_, Some(id), _) => format!("#{id}"),
            (_, _, Some(f)) => f.rsplit('/').next().unwrap_or(f).to_string(),
            _ => src.attr(i, "class").map_or(format!("{kind} on {}", src.spot(i)), |c| c.split_whitespace().next().unwrap_or("").to_string()),
        };
        let mut v = json!({"tag": i, "scene": s, "kind": kind, "name": crate::tree::short(&name, 60), "from": from, "to": to.max(from + 0.05).min(film.dur), "at": at.clone().ok().flatten(), "until": until.clone().ok().flatten(), "tied": at.err().or(until.err()), "line": src.spot(i), "deep": src.above(i).take_while(|u| src.tags[*u].name != "scene").count(), "words": words, "value": held.map(|h| h.0), "cut": src.attr(i, "cut").is_some_and(|c| c.split_whitespace().any(|w| w == "at"))});
        if let Kind::Text(x) = &part.kind && kind == "words" {
            v["size"] = json!(x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max).round());
            v["color"] = json!(see::hex(std::array::from_fn(|c| part.style.color.components[c] as f64)));
        } else if kind == "words" {
            v["color"] = json!(src.origin(i, "fill").map(|o| src.value(&o).to_string()).filter(|c| c.starts_with('#') && c.len() == 7).unwrap_or("#000000".into()));
        }
        let list = points::read(src, i);
        if !list.is_empty() {
            v["points"] = json!(list.iter().map(|p| p.at).collect::<Vec<_>>());
        }
        if t.name == "video" {
            v["volume"] = json!(src.attr(i, "volume").and_then(|x| crate::desk::volume(x).ok()).map(|v| v.0).unwrap_or(0.0));
        }
        items.push(v);
    }
    for (s, scene) in film.scenes.iter().enumerate() {
        let mut many = 0;
        for (n, node) in scene.nodes.iter().enumerate() {
            let (kind, text) = match &node.kind {
                Kind::Text(x) => ("words", x.words.split_whitespace().collect::<Vec<_>>().join(" ")),
                Kind::Image(..) => ("picture", String::new()),
                Kind::Clip(_) => ("video", String::new()),
                Kind::Drawing(_) | Kind::Lottie(_) => ("drawing", String::new()),
                Kind::Box => continue,
            };
            let given = std::iter::once(n).chain(node.parents.iter().copied()).any(|k| drawn_by.contains(&(s, k)));
            let Some(life) = lives.get(&(s, n)).filter(|_| !given && many < 60) else { continue };
            many += 1;
            let value = known.iter().find(|k| k.1.chars().count() > 1 && k.1.split_whitespace().collect::<Vec<_>>().join(" ") == text).map(|k| k.0.clone());
            let name = if text.is_empty() { match node.label.split(" \"").next().unwrap_or(kind).trim_matches(['<', '>', '.', '#']) { "svg" => kind.to_string(), n => n.to_string() } } else { text.clone() };
            items.push(json!({"tag": null, "key": node.key, "scene": s, "kind": kind, "name": crate::tree::short(&name, 60), "from": life.0, "to": life.1, "loose": true, "words": value.is_some().then_some(text), "value": value, "line": "made by a rule in the film"}));
        }
    }
    let mut used = vec![false; film.cues.len()];
    let mut sounds = vec![];
    for i in 0..src.tags.len() {
        let t = &src.tags[i];
        if !matches!(t.name.as_str(), "audio" | "sound" | "voice") {
            continue;
        }
        let scene = src.above(i).find(|u| src.tags[*u].name == "scene");
        let s = scenes.iter().position(|x| scene.is_some() && x["tag"].as_u64() == scene.map(|u| u as u64));
        let text = sound(src, i);
        let speech = t.name == "voice";
        let cue = (0..film.cues.len()).find(|k| !used[*k] && if speech { film.cues[*k].speech && s.is_some_and(|s| (film.scenes[s].start - 0.01..film.scenes[s].start + film.scenes[s].dur).contains(&film.cues[*k].start)) } else { film.cues[*k].from.text == text });
        let Some(k) = cue else { continue };
        used[k] = true;
        let c = &film.cues[k];
        let tied = if speech { Some("the voice".to_string()) } else { number(src, i, "start").err().or(number(src, i, "at").err()) };
        let name = src.attr(i, "src").or(src.attr(i, "name")).or(src.attr(i, "make")).map_or("voice".to_string(), |f| f.rsplit('/').next().unwrap_or(f).to_string());
        let name = if speech { simple(src, i).unwrap_or(name) } else { name };
        sounds.push(json!({"tag": i, "scene": s, "kind": if speech { "voice" } else if t.name == "audio" { "music" } else { "sound" }, "name": crate::tree::short(&name, 60), "from": c.start, "to": c.end.min(film.dur).max(c.start + 0.05), "tied": tied, "volume": (!speech).then_some(src.attr(i, "volume").and_then(|x| crate::desk::volume(x).ok()).map(|v| v.0).unwrap_or(if t.name == "audio" { 0.35 } else { 0.5 })), "words": if speech { simple(src, i) } else { None }, "line": src.spot(i)}));
    }
    let known: Vec<Value> = known.into_iter().map(|(k, v)| json!({"name": k, "value": v})).collect();
    Ok((json!({"of": attempt::sum(&src.files), "scenes": scenes, "items": items, "sounds": sounds, "values": known, "colors": points::colours(src).iter().map(|c| json!({"color": c.0, "times": c.1})).collect::<Vec<_>>(), "markers": points::markers(&src.files[0].1).iter().map(|m| json!({"at": m.0, "name": m.1})).collect::<Vec<_>>()}), trace))
}

struct Now {
    files: Files,
    src: Source,
}

impl Now {
    fn put(&mut self, patches: Vec<Patch>) {
        self.files = self.src.with(&patches);
        self.src = Source::read(self.files.clone());
    }

    fn attr(&mut self, i: usize, name: &str, value: Option<&str>) {
        if value.is_some() || self.src.attr(i, name).is_some() {
            let p = self.src.put_attr(i, name, value);
            self.put(vec![p]);
            if value.is_none() && matches!(name, "at" | "until") && let Some(c) = self.src.attr(i, "cut") {
                let left = c.split_whitespace().filter(|w| *w != name).collect::<Vec<_>>().join(" ");
                let p = self.src.put_attr(i, "cut", (!left.is_empty()).then_some(left.as_str()));
                self.put(vec![p]);
            }
        }
    }
}

fn finite(v: &Value, k: &str) -> Result<f64, Fail> {
    v[k].as_f64().filter(|x| x.is_finite() && x.abs() < 1e5).ok_or((400, format!("{k} is missing or not a number")))
}

fn inside(src: &Source, i: usize) -> Vec<usize> {
    (0..src.tags.len()).filter(|k| *k == i || src.above(*k).any(|u| u == i)).collect()
}

fn tied(who: &str, v: &str) -> Fail {
    (422, format!("{who} follows \"{v}\", so it moves by itself when that changes. Type a time on the right if it should stay at one second"))
}

fn slide(now: &mut Now, i: usize, d: f64, long: f64) -> Result<f64, Fail> {
    let heard = matches!(now.src.tags[i].name.as_str(), "audio" | "sound");
    let who = called(&now.src, i);
    let key = if heard && now.src.attr(i, "at").is_none() { "start" } else { "at" };
    let at = number(&now.src, i, key).map_err(|v| tied(&who, &v))?.unwrap_or(0.0);
    let last = number(&now.src, i, "until").map_err(|v| tied(&who, &v))?;
    let d = d.max(-at).min((long - 0.1 - at).max(0.0)).min(last.map_or(f64::MAX, |u| (long - u).max(0.0)));
    let all = if heard { vec![i] } else { inside(&now.src, i) };
    for k in all {
        let name = now.src.tags[k].name.clone();
        for key in ["at", "until", "start"] {
            let clip = matches!(name.as_str(), "video" | "audio" | "sound" | "lottie" | "img");
            if key == "start" && !clip {
                continue;
            }
            let was = number(&now.src, k, key);
            let new = match (was, key) {
                (Ok(Some(v)), _) => v + d,
                (Ok(None), "at") if k == i && !heard => d,
                (Ok(None), "start") if k == i && (heard && now.src.attr(k, "at").is_none() || name == "video") => d,
                _ => continue,
            };
            now.attr(k, key, Some(&sec(new.max(0.0))));
        }
    }
    Ok(d)
}

fn trim(now: &mut Now, i: usize, d: f64, long: f64) -> Result<(), Fail> {
    let name = now.src.tags[i].name.clone();
    let who = called(&now.src, i);
    let heard = matches!(name.as_str(), "audio" | "sound");
    let key = if heard { "start" } else { "at" };
    let at = number(&now.src, i, key).map_err(|v| tied(&who, &v))?.unwrap_or(0.0);
    let end = number(&now.src, i, "until").map_err(|v| tied(&who, &v))?.unwrap_or(long);
    let to = (at + d).clamp(0.0, (end - 0.1).max(0.0));
    let d = to - at;
    if matches!(name.as_str(), "video" | "audio") && now.src.attr(i, "keep").is_none() && now.src.attr(i, "drop").is_none() {
        let skip = number(&now.src, i, "skip").map_err(|v| tied(&who, &v))?.unwrap_or(0.0);
        let pace = match now.src.attr(i, "speed").map(|s| s.trim().parse::<f64>()) {
            None => 1.0,
            Some(Ok(v)) => v,
            Some(Err(_)) => return no(format!("the speed of {who} changes on the way, so its beginning can't be cut here. Ask your agent")),
        };
        if skip + d * pace < 0.0 {
            return no("the clip has nothing earlier to show");
        }
        now.attr(i, "skip", Some(&sec(skip + d * pace)));
        if name == "video" {
            now.attr(i, "start", Some(&sec(to)));
        }
    }
    now.attr(i, key, Some(&sec(to)));
    Ok(())
}

fn set(base: &Base, now: &mut Now, i: usize, name: &str, value: &str) -> Result<(), Fail> {
    let (patches, _) = attempt::one(base, &now.src, &format!("#tag:{i} {name} {value}")).map_err(|m| (422, m.replace(&format!("#tag:{i}"), &called(&now.src, i))))?;
    now.put(patches);
    Ok(())
}

fn colour(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn escaped(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('{', "&#123;").replace('}', "&#125;")
}

fn made(base: &Base, v: &Value, now: &mut Now) -> Result<String, Fail> {
    let film = &base.film;
    let what = v["do"].as_str().unwrap_or("");
    if what == "value" {
        let (name, to) = (v["name"].as_str().unwrap_or(""), v["to"].as_str().unwrap_or("").trim().replace('"', "”"));
        if to.is_empty() || to.contains(['<', '>', '{', '}', '|', '\\', '`', '\n']) {
            return no("a value is one line of plain words, a number or a colour");
        }
        let mut done = false;
        for f in &mut now.files {
            let mut out = String::new();
            let mut rest = f.1.as_str();
            while let Some(k) = rest.find("{{") {
                let Some(e) = rest[k..].find("}}") else { break };
                let inner = &rest[k + 2..k + e];
                out += &rest[..k];
                match inner.split_once('|') {
                    Some((n, _)) if n.trim() == name => {
                        out += &format!("{{{{{name} | {to}}}}}");
                        done = true;
                    }
                    _ => out += &rest[k..k + e + 2],
                }
                rest = &rest[k + e + 2..];
            }
            f.1 = out + rest;
        }
        return if done { Ok(if colour(&to) { format!("{} is now {to}", name.replace('_', " ")) } else { format!("the words are now “{}”", crate::tree::short(&to, 60)) }) } else { no(format!("there is no value called {name}")) };
    }
    if what == "recolor" {
        let (from, to) = (v["from"].as_str().unwrap_or(""), v["to"].as_str().unwrap_or(""));
        if !colour(from) || !colour(to) {
            return Err((400, "a colour is written like #ff8800".into()));
        }
        let all = points::recolour(&base.src, from, to);
        let many = all.len();
        now.put(all);
        return if many > 0 { Ok(format!("{from} is {to} now, in {many} place{}", if many > 1 { "s" } else { "" })) } else { no(format!("{from} is not in the film")) };
    }
    if what == "marker" {
        let text = &base.src.files[0].1;
        let at = finite(v, "at")?.clamp(0.0, film.dur);
        let old = points::markers(text).into_iter().find(|m| (m.0 - at).abs() < 0.006);
        let name = v["to"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
        let span = match &old {
            Some(m) => m.2.clone(),
            None => text.rfind("</film>").map(|e| e..e).ok_or((422, "the film has no end".to_string()))?,
        };
        let note = format!("<note at=\"{}\">Marker: {}</note>", sec(at), escaped(&crate::tree::short(&name, 80)));
        let text = if name.is_empty() { String::new() } else if old.is_some() { note } else { format!("  {note}\n") };
        now.put(vec![Patch { file: 0, at: span, text }]);
        return Ok(if name.is_empty() { format!("the marker at {} s is gone", short(at, 2)) } else { format!("marker at {} s: {name}", short(at, 2)) });
    }
    let i = v["tag"].as_u64().map(|t| t as usize).filter(|t| *t < base.src.tags.len()).ok_or((400, "this thing is not in the film any more".to_string()))?;
    let who = called(&base.src, i);
    let tag = base.src.tags[i].clone();
    let scene = if tag.name == "scene" { Some(i) } else { base.src.above(i).find(|u| base.src.tags[*u].name == "scene") };
    let order: Vec<usize> = (0..base.src.tags.len()).filter(|k| base.src.tags[*k].name == "scene" && base.src.attr(*k, "src").is_none()).collect();
    let at = scene.and_then(|s| order.iter().position(|k| *k == s));
    let long = match at { Some(k) => film.scenes.get(k).map_or(film.dur, |s| s.dur), None => film.dur };
    match what {
        "slide" => {
            let d = slide(now, i, finite(v, "by")?, long)?;
            Ok(format!("{who} comes {} s {}", short(d.abs(), 2), if d < 0.0 { "earlier" } else { "later" }))
        }
        "from" => {
            trim(now, i, finite(v, "by")?, long)?;
            let by = finite(v, "by")?;
            Ok(format!("{who} begins {} s {}", short(by.abs(), 2), if by < 0.0 { "earlier" } else { "later" }))
        }
        "to" => {
            let to = finite(v, "to")?;
            let first = number(&now.src, i, if tag.name == "audio" { "start" } else { "at" }).ok().flatten().unwrap_or(0.0);
            let to = to.max(first + 0.1);
            if tag.name == "sound" || tag.name == "voice" {
                return no("this sound ends by itself");
            }
            now.attr(i, "until", (to < long - 0.005).then(|| sec(to)).as_deref());
            Ok(format!("{who} ends at {} s", short(to, 2)))
        }
        "time" => {
            let key = v["key"].as_str().filter(|k| ["at", "until", "start"].contains(k)).ok_or((400, "which time?".to_string()))?;
            let to = if v["to"].is_null() { None } else { Some(finite(v, "to")?.clamp(0.0, long)) };
            now.attr(i, key, to.map(sec).as_deref());
            if key == "at" && tag.name == "video" && base.src.attr(i, "start").is_some() {
                now.attr(i, "start", Some(&sec(to.unwrap_or(0.0))));
            }
            let word = if key == "until" { "ends" } else { "starts" };
            Ok(to.map_or_else(|| format!("{who} {word} with the scene"), |t| format!("{who} {word} at {} s", short(t, 2))))
        }
        "long" if tag.name == "scene" => {
            let to = finite(v, "to")?.clamp(0.2, 3600.0);
            if v["force"] != true && let Some(raw) = base.src.attr(i, "duration").filter(|r| r.trim_end_matches('s').parse::<f64>().is_err()) {
                return Err(tied(&who, raw));
            }
            now.attr(i, "duration", Some(&sec(to)));
            Ok(format!("{who} is {} s long", short(to, 2)))
        }
        "order" if tag.name == "scene" => {
            let to = finite(v, "to")? as usize;
            let all: Vec<usize> = order.iter().copied().filter(|k| base.src.tags[*k].file == tag.file).collect();
            let from = all.iter().position(|k| *k == i).ok_or((422, "this scene stands in a file of its own. Change the order in the film file".to_string()))?;
            let to = to.min(all.len() - 1);
            let text = &base.src.files[tag.file].1;
            let span = |k: usize| base.src.tags[k].open.start..base.src.tags[k].end;
            let mut parts: Vec<String> = all.iter().map(|k| text[span(*k)].to_string()).collect();
            let one = parts.remove(from);
            parts.insert(to, one);
            now.put(all.iter().zip(parts).map(|(k, text)| Patch { file: tag.file, at: span(*k), text }).collect());
            Ok(format!("{who} is now scene {}", to + 1))
        }
        "move" => {
            let (dx, dy) = (finite(v, "x")?, finite(v, "y")?);
            if base.src.solid(i) {
                return no("a 3D picture can't be moved by hand, its camera decides what is where. Write a note for your agent");
            }
            base.trace.get_or_init(|| base.src.trace(film, &base.path, base.size));
            set(base, now, i, "move", &format!("{} {}", short(dx, 1), short(dy, 1)))?;
            Ok(format!("{who} moved {}", points::shift(dx, dy)))
        }
        "size" => {
            let k = finite(v, "by")?.clamp(0.05, 20.0);
            let trace = base.trace.get_or_init(|| base.src.trace(film, &base.path, base.size));
            let drawn = base.src.within(i, "svg");
            let node = trace.node(i).first().and_then(|(s, n)| film.scenes[*s].nodes.get(*n));
            if drawn && tag.name != "text" {
                return no("a part of a drawing keeps its size here. Choose the whole drawing, or ask your agent");
            }
            if drawn {
                let was = base.src.origin(i, "font-size").and_then(|o| base.src.value(&o).trim_end_matches("px").parse::<f64>().ok()).unwrap_or(16.0);
                set(base, now, i, "font-size", &short(was * k, 1))?;
                return Ok(format!("{who} is {} large", short(was * k, 1)));
            }
            if base.src.solid(i) {
                return no("a 3D scene keeps its size here. Ask your agent, or change its camera");
            }
            if let Some(Kind::Text(x)) = node.map(|n| &n.kind) {
                let px = x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * k;
                now.attr(i, "fit", None);
                set(base, now, i, "font-size", &format!("{}px", short(px.max(4.0), 0)))?;
                return Ok(format!("{who} is {} px large", short(px, 0)));
            }
            let was = base.src.origin(i, "scale").and_then(|o| base.src.value(&o).parse::<f64>().ok()).unwrap_or(1.0);
            let p = now.src.put(i, "scale", &short(was * k, 3));
            now.put(vec![p]);
            Ok(format!("{who} is {} times its size", short(was * k, 2)))
        }
        "words" => {
            let to = v["to"].as_str().unwrap_or("").trim();
            if to.is_empty() {
                return no("the words are empty. To take the thing away, remove it");
            }
            if simple(&base.src, i).is_none() {
                return no("these words hold other parts, so they can't be typed here. Write a note for your agent");
            }
            let end = base.src.text(tag.file, tag.open.start..tag.end).rfind("</").map_or(tag.open.end, |e| tag.open.start + e);
            now.put(vec![Patch { file: tag.file, at: tag.open.end..end, text: escaped(to).replace('\n', "<br/>") }]);
            Ok(format!("the words are now “{}”", crate::tree::short(&to.replace('\n', " "), 60)))
        }
        "color" => {
            let to = v["to"].as_str().filter(|c| colour(c)).ok_or((400, "a colour is written like #ff8800".to_string()))?;
            set(base, now, i, if base.src.within(i, "svg") { "fill" } else { "color" }, to)?;
            Ok(format!("{who} is {to}"))
        }
        "volume" => {
            let to = finite(v, "to")?.clamp(0.0, 2.0);
            if !matches!(tag.name.as_str(), "video" | "audio" | "sound") {
                return no("this has no sound");
            }
            let bent = base.src.attr(i, "volume").and_then(|v| crate::desk::volume(v).ok()).filter(|v| !v.1.is_empty());
            let text = bent.and_then(|v| crate::desk::scaled(base.src.attr(i, "volume")?, to / v.0.max(1e-6))).unwrap_or(short(to, 2));
            now.attr(i, "volume", Some(&text));
            Ok(format!("{who}: volume {}", short(to, 2)))
        }
        "remove" => {
            if tag.name == "scene" && order.len() < 2 {
                return no("this is the only scene, so it stays");
            }
            if tag.name == "film" {
                return no("the film itself stays");
            }
            let text = &base.src.files[tag.file].1;
            let from = text[..tag.open.start].trim_end_matches([' ', '\t']).len();
            let from = if text[..from].ends_with('\n') { from - 1 } else { tag.open.start };
            now.put(vec![Patch { file: tag.file, at: from..tag.end.max(tag.open.end), text: String::new() }]);
            Ok(format!("{who} is gone"))
        }
        "point" => {
            if scene.is_none() || tag.name == "scene" || base.src.within(i, "svg") || base.src.solid(i) {
                return no("key points work on words, pictures, clips and boxes. For this one, write a note for your agent");
            }
            let t = finite(v, "at")?.max(0.0);
            let id = match base.src.attr(i, "id") {
                Some(id) => id.to_string(),
                None => {
                    let id = points::free(&base.src, "part");
                    now.attr(i, "id", Some(&id));
                    id
                }
            };
            let mut list = points::read(&now.src, i);
            let near = list.iter().position(|p| (p.at - t).abs() < 0.02);
            if v["gone"] == true {
                let Some(k) = near else { return no("there is no key point at this second") };
                list.remove(k);
                let patches = points::write(&now.src, i, &id, &list);
                now.put(patches);
                return Ok(format!("{who}: the key point at {} s is gone", short(t, 2)));
            }
            let size = base.src.origin(i, "scale").and_then(|o| base.src.value(&o).parse::<f64>().ok()).unwrap_or(1.0);
            let was = points::at(&list, t).unwrap_or(points::Point { at: t, x: 0.0, y: 0.0, size });
            let add = |k: &str| v[k].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0);
            let by = v["by"].as_f64().filter(|x| x.is_finite()).unwrap_or(1.0).clamp(0.05, 20.0);
            let p = points::Point { at: (near.map_or(t, |k| list[k].at) * 100.0).round() / 100.0, x: was.x + add("x"), y: was.y + add("y"), size: (was.size * by).clamp(0.01, 50.0) };
            match near {
                Some(k) => list[k] = p,
                None => list.push(p),
            }
            list.sort_by(|a, b| a.at.total_cmp(&b.at));
            let patches = points::write(&now.src, i, &id, &list);
            now.put(patches);
            Ok(format!("{who}: key point at {} s, {}{}", short(p.at, 2), points::shift(p.x, p.y), if (p.size - 1.0).abs() > 0.004 { format!(", {} times its size", short(p.size, 2)) } else { String::new() }))
        }
        "split" => {
            if matches!(tag.name.as_str(), "scene" | "film" | "sound" | "voice") || base.src.within(i, "svg") || base.src.within(i, "world") {
                return no(if tag.name == "scene" { "a scene is cut by its length: drag its end, then add what comes next" } else { "this can't be cut here. Cut clips, music, words, pictures and boxes" });
            }
            if !points::read(&base.src, i).is_empty() {
                return no(format!("{who} has key points, and a cut would start its way again. Take the key points out first"));
            }
            let t = finite(v, "at")?;
            let heard = tag.name == "audio";
            let key = if heard { "start" } else { "at" };
            let from = number(&base.src, i, key).map_err(|v| tied(&who, &v))?.unwrap_or(0.0);
            let end = number(&base.src, i, "until").map_err(|v| tied(&who, &v))?.unwrap_or(if heard { film.dur } else { long });
            if t < from + 0.1 || t > end - 0.1 {
                return no(format!("put the line inside {who} first, at least a tenth of a second from its ends"));
            }
            let text = &base.src.files[tag.file].1;
            let stop = tag.end.max(tag.open.end);
            let lead: String = text[..tag.open.start].chars().rev().take_while(|c| matches!(c, ' ' | '\t')).collect::<Vec<_>>().into_iter().rev().collect();
            let (mut twin, mut more) = (text[tag.open.start..stop].to_string(), vec![]);
            for k in (i..base.src.tags.len()).take_while(|k| base.src.tags[*k].file == tag.file && base.src.tags[*k].open.start < stop) {
                if let Some(id) = base.src.attr(k, "id") {
                    let next = points::free(&base.src, id);
                    twin = twin.replacen(&format!("id=\"{id}\""), &format!("id=\"{next}\""), 1);
                    more.extend(points::shared(&base.src, id, &next));
                }
            }
            more.push(Patch { file: tag.file, at: stop..stop, text: format!("\n{lead}{twin}") });
            now.put(more);
            let all: Vec<usize> = (0..now.src.tags.len()).filter(|k| now.src.tags[*k].file == tag.file).collect();
            let mine = now.src.tags[i].end.max(now.src.tags[i].open.end);
            let j = all.into_iter().find(|k| now.src.tags[*k].open.start >= mine).ok_or((500, "the second piece is lost".to_string()))?;
            trim(now, j, t - from, if heard { film.dur } else { long })?;
            for gone in ["motion", "split", "stagger", "count-from"] {
                now.attr(j, gone, None);
            }
            if now.src.origin(j, "animation").is_some() {
                let still = now.src.put_inline(j, "animation", "none");
                now.put(vec![still]);
            }
            now.attr(i, "until", Some(&sec(t)));
            if !heard && tag.name != "video" {
                let was = base.src.attr(i, "cut").unwrap_or("").to_string();
                let has = |w: &str| was.split_whitespace().any(|x| x == w);
                now.attr(j, "cut", Some(if has("until") { "at until" } else { "at" }));
                now.attr(i, "cut", Some(if has("at") { "at until" } else { "until" }));
            }
            let zero = at.filter(|_| !heard).and_then(|k| film.scenes.get(k)).map_or(0.0, |s| s.start);
            Ok(format!("{who} is cut in two at {} s", short(zero + t, 2)))
        }
        "add" if tag.name == "scene" => {
            let text = v["to"].as_str().unwrap_or("").trim();
            if text.is_empty() {
                return no("type the words first");
            }
            let mut n = 1;
            while base.src.files.iter().any(|f| f.1.contains(&format!("\"words-{n}\""))) {
                n += 1;
            }
            let (w, h) = (film.w as f64, film.h as f64);
            let px = (w.min(h) * 0.085).round();
            let t = finite(v, "at")?.clamp(0.0, (long - 0.3).max(0.0));
            let end = base.src.text(tag.file, tag.open.start..tag.end).rfind("</").map(|e| tag.open.start + e).filter(|e| *e >= tag.open.end).ok_or((422, "this scene stands in a file of its own. Open that file".to_string()))?;
            let when = if t > 0.02 { format!(" at=\"{}\"", sec(t)) } else { String::new() };
            let new = format!("  <p id=\"words-{n}\"{when} style=\"position: absolute; left: {}px; top: {}px; width: {}px; margin: 0px; text-align: center; font-size: {px}px; font-weight: 700\">{}</p>\n  ", (w * 0.08).round(), (h * 0.45).round(), (w * 0.84).round(), escaped(text).replace('\n', "<br/>"));
            now.put(vec![Patch { file: tag.file, at: end..end, text: new }]);
            Ok(format!("new words at {} s", short(t, 2)))
        }
        _ => Err((400, "this change is not known".into())),
    }
}

fn keep(path: &Path, size: Size, now: &Files, next: &Files, label: &str) -> Result<(), Fail> {
    attempt::build(next, path, size).map_err(|m| (422, format!("not changed, the film could no longer be read: {m}")))?;
    let mut log = Log::open(path);
    let text = past::text(path).map_err(|m| (500, m))?;
    if log.keep(path, &text, "before a change") == 0 {
        return Err((500, "not changed: the version before it can't be kept, so there would be no way back".into()));
    }
    attempt::write(path, now, next).map_err(|m| (500, m))?;
    if let Ok(t) = past::text(path) {
        log.keep(path, &t, &attempt::applied(&format!("in the editor, {label}")));
    }
    log.close(path);
    Ok(())
}

pub fn change(path: &Path, size: Size, v: &Value, work: &mut Work) -> Result<Value, Fail> {
    let files = source::gather(path).map_err(|m| (500, m))?;
    let what = v["do"].as_str().unwrap_or("");
    if matches!(what, "undo" | "redo") {
        let (from, to) = if what == "undo" { (&mut work.undo, &mut work.redo) } else { (&mut work.redo, &mut work.undo) };
        let Some((old, new, label)) = from.pop() else { return no(format!("nothing to {what}")) };
        let (a, b) = if what == "undo" { (&old, &new) } else { (&new, &old) };
        let next = if files == *b { a.clone() } else { attempt::undo(&files, a, b).ok_or((409, "the film was changed at the same place since then, so this step can't be taken back here".to_string()))? };
        keep(path, size, &files, &next, &format!("{what} of {label}"))?;
        to.push((old, new, label.clone()));
        return Ok(json!({"said": if what == "undo" { format!("Taken back: {label}") } else { format!("Again: {label}") }, "undo": work.undo.len(), "redo": work.redo.len()}));
    }
    if v["of"].as_str() != Some(&attempt::sum(&files)) {
        return Err((409, "The film was changed in the meantime, so it is read again. Do that once more".into()));
    }
    let base = Base::bare(path, size).map_err(|m| (422, m))?;
    let mut now = Now { files: files.clone(), src: Source::read(files.clone()) };
    let label = made(&base, v, &mut now)?;
    if now.files == files {
        return Ok(json!({"said": "", "undo": work.undo.len(), "redo": work.redo.len()}));
    }
    keep(path, size, &files, &now.files, &label)?;
    work.undo.push((files, now.files, label.clone()));
    if work.undo.len() > 200 {
        work.undo.remove(0);
    }
    work.redo.clear();
    Ok(json!({"said": label, "undo": work.undo.len(), "redo": work.redo.len()}))
}
