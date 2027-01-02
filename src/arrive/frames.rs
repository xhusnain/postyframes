use super::{
    Home, Report,
    page::{self, El, Node},
};
use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
};

struct Sound {
    src: String,
    at: f64,
    until: f64,
    skip: f64,
    volume: f64,
    speed: f64,
    fades: (f64, f64),
}

struct Room {
    home: Home,
    report: Report,
    css: String,
    sounds: Vec<Sound>,
    timelines: Vec<(String, f64, f64)>,
    pre: BTreeSet<String>,
    fonts: Vec<(String, String)>,
    values: serde_json::Map<String, serde_json::Value>,
    total: f64,
    videos: usize,
    clips: usize,
    scenes: usize,
    seen: Vec<String>,
}

const SHIM: &str = r#"(() => {
const pfLines = TIMELINES, clips = [...document.querySelectorAll("[data-pf-from]")];
eachFrame((t) => {
for (const [id, from, skip] of pfLines) window.__timelines[id]?.seek(Math.max(0, t - from + skip));
for (const e of document.querySelectorAll("[style]")) {
const path = e.style.clipPath;
if (path && path.includes("round ")) {
const even = path.replace(/round\s+([\d.]+)px\s+([\d.]+)px\s+([\d.]+)px\s+([\d.]+)px/, (_, ...r) => `round ${Math.max(...r.slice(0, 4).map(Number))}px`);
if (even !== path) e.style.clipPath = even;
}
}
for (const e of document.querySelectorAll("[style]")) {
const all = e.style.cssText;
if (!/\dch\b/.test(all)) continue;
const cs = getComputedStyle(e), family = String(cs.fontFamily).replace(/var\((--[\w-]+)[^)]*\)/g, (_, n) => n + cs.getPropertyValue(n));
const wide = /mono|code|courier|consol|menlo/i.test(family) ? 0.6 : 0.5;
for (const d of all.split(";")) {
const i = d.indexOf(":"), v = d.slice(i + 1).trim();
if (i > 0 && /\dch\b/.test(v)) e.style.setProperty(d.slice(0, i).trim(), v.replace(/(-?[\d.]+)ch\b/g, (_, n) => `${+(n * wide).toFixed(3)}em`));
}
}
for (const e of clips) e.classList.toggle("pf-off", t < e.getAttribute("data-pf-from") - 1e-6 || t >= e.getAttribute("data-pf-to") - 1e-6);
});
})();"#;

fn short(t: f64) -> String {
    let s = format!("{t:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn number(e: &El, name: &str) -> Option<f64> {
    e.get(name).and_then(|v| v.trim().trim_end_matches('s').parse::<f64>().ok()).filter(|v| v.is_finite())
}

fn pieces(css: &str, mut f: impl FnMut(&str, Option<&str>)) {
    let b = css.as_bytes();
    let (mut from, mut open, mut depth, mut i) = (0, 0, 0, 0);
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let end = css[i + 2..].find("*/").map_or(b.len(), |k| i + k + 4);
                if depth == 0 && css[from..i].trim().is_empty() {
                    from = end;
                }
                i = end;
                continue;
            }
            q @ (b'"' | b'\'') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'{' => {
                if depth == 0 {
                    open = i;
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    f(css[from..open].trim(), Some(&css[open + 1..i]));
                    from = i + 1;
                }
            }
            b';' if depth == 0 => {
                f(css[from..i].trim(), None);
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
}

fn list(selectors: &str) -> Vec<&str> {
    let (mut out, mut depth, mut from) = (vec![], 0, 0);
    for (i, c) in selectors.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(selectors[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(selectors[from..].trim());
    out
}

fn declared(body: &str, name: &str) -> Option<String> {
    body.split(';').rev().find_map(|d| d.split_once(':').filter(|x| x.0.trim().eq_ignore_ascii_case(name)).map(|x| x.1.trim().to_string()))
}

fn urls(text: &str, mut f: impl FnMut(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(i) = rest.find("url(") {
        let Some(end) = rest[i + 4..].find(')') else { break };
        let inner = rest[i + 4..i + 4 + end].trim().trim_matches(['"', '\'']);
        out += &rest[..i];
        match f(inner) {
            Some(new) => out += &format!("url(\"{new}\")"),
            None => out += &rest[i..i + 5 + end],
        }
        rest = &rest[i + 5 + end..];
    }
    out + rest
}

pub(super) fn renamed(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_string();
    }
    let (low, want) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    let (mut out, mut done, mut at) = (String::new(), 0, 0);
    while let Some(k) = low[at..].find(&want).map(|k| at + k) {
        let end = k + want.len();
        at = end;
        let quoted = k > 0 && matches!(text.as_bytes()[k - 1], b'"' | b'\'') && text.as_bytes().get(end) == Some(&text.as_bytes()[k - 1]);
        let (a, b) = if quoted { (k - 1, end + 1) } else { (k, end) };
        let before = text[..a].trim_end();
        let after = text[b..].trim_start();
        let line = before.rfind(['{', ';', '\n', '"']).map_or(before, |i| &before[i + 1..]);
        let named = line.contains("font") && (before.ends_with([':', ',']) || line.contains("px ") || before.ends_with("px"));
        if named && (after.is_empty() || after.starts_with([',', ';', '}', '!', '"', '<'])) {
            out += &text[done..a];
            out += to;
            done = b;
        }
    }
    out + &text[done..]
}

pub(super) fn without(film: &str, line: usize, name: &str) -> Option<String> {
    let first = match line.checked_sub(2) {
        Some(n) => film.match_indices('\n').nth(n)?.0 + 1,
        None => 0,
    };
    let mut out = film.to_string();
    let mut from = first;
    let mut found = false;
    while let Some(k) = out[from..].find(name).map(|k| from + k) {
        if out[first..k].contains('\n') {
            break;
        }
        let after = out[k + name.len()..].trim_start();
        let before = out[..k].trim_end();
        from = k + name.len();
        if !after.starts_with(':') || before.ends_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '#') {
            continue;
        }
        let mut depth = 0;
        let attribute = !out[..k].rsplit('<').next().unwrap_or("").contains('>');
        let mut quote = None;
        let end = out[k..].char_indices().find(|(_, c)| {
            if let Some(q) = quote {
                quote = quote.filter(|_| *c != q);
                return false;
            }
            if *c == '\'' || *c == '"' && !attribute {
                quote = Some(*c);
            }
            depth += i32::from(*c == '(') - i32::from(*c == ')');
            depth == 0 && matches!(c, ';' | '}') || depth == 0 && *c == '"' && attribute
        });
        let end = end.map_or(out.len(), |(i, c)| k + i + usize::from(c == ';'));
        let lines = "\n".repeat(out[k..end].matches('\n').count());
        out.replace_range(k..end, &lines);
        from = k;
        found = true;
    }
    found.then_some(out)
}

pub(super) fn silenced(film: &str, line: usize) -> Option<(String, String)> {
    let row = |i: usize| film[..i].matches('\n').count() + 1;
    let (mut from, mut at, mut near) = (0, 0, None);
    while let Some(k) = film[from..].find("<script").map(|k| from + k) {
        let body = k + film[k..].find('>')? + 1;
        let end = body + film[body..].find("</script>")?;
        at += 1;
        from = end + 9;
        let code = &film[body..end];
        if line < row(k) || line > row(end) || code.trim().is_empty() || code.contains("const pfLines = ") || code.contains("const rows = ") {
            continue;
        }
        if near.is_none() || row(k) == line {
            near = Some((body, end, at));
        }
        if row(k) == line {
            break;
        }
    }
    let (body, end, at) = near?;
    let code = &film[body..end];
    let who = code.split_once("[data-pf-comp=\"").and_then(|x| x.1.split('"').next()).map_or(format!("script {at} of the film"), |c| format!("the script of composition \"{c}\""));
    let empty = "\n".repeat(code.matches('\n').count());
    Some((format!("{}{empty}{}", &film[..body], &film[end..]), who))
}

fn shadows(film: &str, width: f64) -> String {
    film.split('\n').map(|line| {
        let Some(at) = line.find("box-shadow").or_else(|| line.find("boxShadow")) else { return line.to_string() };
        let mut parts = line[at..].split("cqw");
        let mut out = line[..at].to_string();
        let mut before = parts.next().unwrap_or("").to_string();
        for next in parts {
            let from = before.char_indices().rev().find(|(_, c)| !c.is_ascii_digit() && *c != '.' && *c != '-').map_or(0, |(k, c)| k + c.len_utf8());
            match before[from..].parse::<f64>() {
                Ok(n) => out += &format!("{}{}px", &before[..from], (n * width).round() / 100.0),
                Err(_) => out += &format!("{before}cqw"),
            }
            before = next.to_string();
        }
        out + &before
    }).collect::<Vec<_>>().join("\n")
}

pub(super) fn dropped(film: &str, place: &str, said: &str, name: &str) -> Option<(String, Option<String>)> {
    let lines: Vec<&str> = film.split('\n').collect();
    let line = place.split_once("line ").and_then(|x| x.1.split(|c: char| !c.is_ascii_digit()).next()?.parse::<usize>().ok());
    let value = said.split('"').nth(1).filter(|v| *v != name);
    let id = place.strip_prefix('#').and_then(|p| p.split_whitespace().next());
    let mut at: Vec<usize> = match (line, id) {
        (Some(n), _) => vec![n],
        (None, Some(id)) => {
            let (tag, row) = (format!("id=\"{id}\""), format!("[\"{id}\","));
            (1..=lines.len()).filter(|n| lines[n - 1].contains(&tag) || lines[n - 1].starts_with(&row)).collect()
        }
        _ => vec![],
    };
    if at.is_empty() || !at.iter().any(|n| lines.get(n - 1).is_some_and(|l| l.contains(name))) {
        at = (1..=lines.len()).filter(|n| lines[n - 1].contains(name) && value.is_none_or(|v| lines[n - 1].contains(v))).collect();
    }
    if at.is_empty() {
        at = (1..=lines.len()).filter(|n| lines[n - 1].contains(name)).collect();
    }
    let mut inside = false;
    let code: Vec<bool> = lines
        .iter()
        .map(|l| {
            let script = inside || l.contains("<script");
            inside = script && !l.contains("</script>");
            script && !l.starts_with("[\"")
        })
        .collect();
    let scripted = value.and_then(|v| at.iter().copied().find(|n| code.get(n - 1).copied().unwrap_or(false) && lines[n - 1].contains(v)));
    at.retain(|n| !code.get(n - 1).copied().unwrap_or(false));
    if at.is_empty() {
        return scripted.and_then(|n| silenced(film, n)).map(|(next, who)| (next, Some(who)));
    }
    let mut out: Option<String> = None;
    let webkit = format!("-webkit-{name}");
    for n in at {
        let now = out.as_deref().unwrap_or(film);
        let row = now.split('\n').nth(n - 1).is_some_and(|l| l.starts_with("[\"") && l.contains(&format!("\",\"s\",\"{name}\",")));
        let next = if row {
            let mut all: Vec<&str> = now.split('\n').collect();
            all[n - 1] = "";
            Some(all.join("\n"))
        } else {
            without(now, n, name)
        };
        out = next.or(out);
        if let Some(next) = without(out.as_deref().unwrap_or(film), n, &webkit) {
            out = Some(next);
        }
    }
    out.map(|next| (next, None))
}

impl Room {
    fn sheet(&mut self, css: &str, base: &str, scope: Option<(&str, &str)>) {
        let mut out = String::new();
        pieces(css, |head, body| {
            let Some(body) = body else {
                if head.starts_with("@import") {
                    self.report.lose(format!("CSS {head}: put that CSS into a <style>"));
                }
                return;
            };
            if head.starts_with("@font-face") {
                self.face(body, base);
                return;
            }
            if head.starts_with("@keyframes") || head.starts_with("@-webkit-keyframes") {
                if !head.starts_with("@-") {
                    out += &format!("{head} {{{body}}}\n");
                }
                return;
            }
            if head.starts_with('@') {
                self.report.lose(format!("CSS {} rule", head.split_whitespace().next().unwrap_or(head)));
                return;
            }
            let body = urls(body, |u| {
                let rel = self.home.inside(base, u)?;
                if super::pointer(&self.home.from.join(&rel)) {
                    self.report.lose(format!("{rel}: it is only a Git LFS pointer. Run git lfs pull there"));
                    return Some("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGBgAAAABQABpfZFQAAAAABJRU5ErkJggg==".into());
                }
                self.home.taken.insert(rel.clone());
                Some(rel)
            });
            let all = list(head);
            if declared(&body, "white-space").is_some_and(|v| v.starts_with("pre")) {
                for s in &all {
                    let last = s.rsplit([' ', '>', '+', '~']).next().unwrap_or("");
                    self.pre.insert(last.split(':').next().unwrap_or("").to_string());
                }
            }
            let all: Vec<String> = all.iter().map(|s| match scope {
                Some((comp, root)) => {
                    let place = format!("[data-pf-comp=\"{comp}\"]");
                    let own = [format!("#{root}"), format!("[data-composition-id=\"{comp}\"]"), format!("[data-composition-id='{comp}']")];
                    match own.iter().find(|o| s.strip_prefix(o.as_str()).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_'))) {
                        Some(o) => format!("{place}{}", &s[o.len()..]),
                        None if s.starts_with(":root") || *s == "html" || *s == "body" => s.to_string(),
                        None => format!("{place} {s}"),
                    }
                }
                None => s.to_string(),
            }).collect();
            out += &format!("{} {{{body}}}\n", all.join(", "));
        });
        self.css += &out;
    }

    fn face(&mut self, body: &str, base: &str) {
        let Some(family) = declared(body, "font-family").map(|f| f.trim_matches(['"', '\'']).to_string()) else { return };
        let mut files = vec![];
        urls(body, |u| {
            files.push(u.to_string());
            None
        });
        let usable = |f: &&String| f.to_ascii_lowercase().ends_with(".ttf") || f.to_ascii_lowercase().ends_with(".otf") || f.to_ascii_lowercase().ends_with(".ttc");
        let Some(rel) = files.iter().filter(usable).find_map(|f| self.home.inside(base, f)) else {
            let file = files.first().and_then(|f| f.rsplit('.').next()).unwrap_or("no");
            self.report.lose(format!("the font files of \"{family}\" (.{file}): only .ttf and .otf files are read"));
            return;
        };
        let Ok(data) = std::fs::read(self.home.from.join(&rel)) else { return };
        let mut cx = parley::FontContext::new();
        let made = cx.collection.register_fonts(parley::fontique::Blob::new(std::sync::Arc::new(data.clone())), None);
        let Some(real) = made.first().and_then(|f| cx.collection.family_name(f.0)).map(str::to_string) else {
            self.report.lose(format!("the font file {rel} can't be read"));
            return;
        };
        let name = Path::new(&rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let to = self.home.to.join("fonts").join(&name);
        if to.exists() {
            if std::fs::read(&to).ok().as_ref() != Some(&data) {
                self.report.lose(format!("fonts/{name}: another file of this name is already beside the film. It was kept, not {rel}"));
            }
        } else if crate::film::room_for(&to).is_err() || std::fs::write(&to, data).is_err() {
            self.report.lose(format!("the font file {rel} could not be copied into fonts/"));
        }
        if !real.eq_ignore_ascii_case(&family) {
            self.fonts.push((family, real));
        }
    }

    fn times(&self, all: &[Node]) -> HashMap<String, (String, Option<f64>)> {
        let mut out = HashMap::new();
        page::each(all, &mut |e| {
            if let (Some(id), Some(at)) = (e.get("id"), e.get("data-start")) {
                out.insert(id.to_string(), (at.to_string(), number(e, "data-duration")));
            }
        });
        out
    }

    fn begins(&mut self, value: &str, ids: &HashMap<String, (String, Option<f64>)>, deep: usize) -> f64 {
        let v = value.trim();
        if let Ok(n) = v.trim_end_matches('s').parse::<f64>() {
            return n;
        }
        let (id, shift) = match v.rfind(" + ").map(|k| (k, 1.0)).or_else(|| v.rfind(" - ").map(|k| (k, -1.0))) {
            Some((k, sign)) => (v[..k].trim(), sign * v[k + 3..].trim().parse::<f64>().unwrap_or(0.0)),
            None => (v, 0.0),
        };
        match ids.get(id).filter(|_| deep < 60).cloned() {
            Some((at, Some(long))) => self.begins(&at, ids, deep + 1) + long + shift,
            _ => {
                self.report.lose(format!("data-start=\"{v}\": no clip \"{id}\" with a length, so it starts at 0"));
                0.0
            }
        }
    }

    fn media(&mut self, e: &mut El, base: &str, name: &str) -> Option<String> {
        let src = e.get(name)?.to_string();
        if src.starts_with("data:") || src.starts_with('#') {
            return Some(src);
        }
        if src.contains("://") || src.starts_with("//") {
            self.report.lose(format!("<{} {name}=\"{src}\">: nothing is loaded from the web", e.tag));
            return None;
        }
        let Some(rel) = self.home.inside(base, &src) else {
            self.report.lose(format!("<{} {name}=\"{src}\">: the file is not in the project folder", e.tag));
            return None;
        };
        if super::pointer(&self.home.from.join(&rel)) {
            self.report.lose(format!("{rel}: it is only a Git LFS pointer. Run git lfs pull there"));
            return None;
        }
        self.home.taken.insert(rel.clone());
        Some(rel)
    }

    fn walk(&mut self, all: &mut Vec<Node>, base: &str, comp: (f64, f64), ids: &HashMap<String, (String, Option<f64>)>, comp_name: Option<&str>) {
        let mut i = 0;
        while i < all.len() {
            if matches!(all[i], Node::Text(_)) {
                i += 1;
                continue;
            }
            let Node::El(mut e) = std::mem::replace(&mut all[i], Node::Text(String::new())) else {
                i += 1;
                continue;
            };
            if self.one(&mut e, base, comp, ids, comp_name) {
                all[i] = Node::El(e);
                i += 1;
            } else {
                all.remove(i);
            }
        }
    }

    fn one(&mut self, e: &mut El, base: &str, comp: (f64, f64), ids: &HashMap<String, (String, Option<f64>)>, comp_name: Option<&str>) -> bool {
        if e.is("script") {
            return self.script(e, base, comp_name);
        }
        if e.is("style") {
            let css = e.text();
            self.sheet(&css, base, None);
            return false;
        }
        if e.is("link") {
            let href = e.get("href").unwrap_or("").to_string();
            if e.get("rel") == Some("stylesheet") {
                match self.home.inside(base, &href).and_then(|r| std::fs::read_to_string(self.home.from.join(&r)).ok().map(|t| (r, t))) {
                    Some((rel, text)) => {
                        let folder = rel.rfind('/').map_or("", |k| &rel[..=k]).to_string();
                        self.sheet(&text, &folder, None);
                    }
                    None => {
                        let short = href.split(['?', '#']).next().unwrap_or(&href);
                        self.report.lose(format!("stylesheet {short}: not in the project folder, nothing is loaded from the web"));
                    }
                }
            }
            return false;
        }
        if ["meta", "title", "base", "template", "noscript"].iter().any(|t| e.is(t)) {
            return false;
        }
        for a in ["data-color-grading", "data-automation"] {
            if e.get(a).is_some() {
                self.report.lose(format!("{a} on <{}>", e.tag));
            }
        }
        let media = e.is("video") || e.is("audio");
        let placed = e.get("data-start").map(str::to_string);
        let from = comp.0 + placed.as_deref().map_or(0.0, |v| self.begins(v, ids, 0));
        let long = number(e, "data-duration").or_else(|| (e.is("img") && placed.is_some()).then_some(3.0));
        let until = long.map_or(comp.1, |d| from + d).min(comp.1);
        let skip = number(e, "data-media-start").or_else(|| number(e, "data-playback-start")).unwrap_or(0.0);
        let speed = number(e, "data-playback-rate").unwrap_or(1.0);
        let host = e.get("data-composition-src").map(str::to_string);
        if media && e.get("src").is_none() {
            let inner = page::find(&e.kids, &|k| k.is("source")).and_then(|s| s.get("src")).map(str::to_string);
            if let Some(src) = inner {
                e.set("src", src);
                e.kids.clear();
            }
        }
        if e.is("audio") {
            let fades = (number(e, "data-fade-in").unwrap_or(0.0), number(e, "data-fade-out").unwrap_or(0.0));
            let volume = number(e, "data-volume").or_else(|| number(e, "volume")).unwrap_or(1.0);
            if let Some(src) = self.media(e, base, "src") {
                self.sounds.push(Sound { src, at: from, until: long.map_or(f64::MAX, |d| from + d), skip, volume, speed, fades });
            }
            return false;
        }
        if e.is("video") {
            let heard = e.get("muted").is_none() && (e.get("data-has-audio") == Some("true") || e.get("data-volume").is_some());
            let volume = if heard { number(e, "data-volume").unwrap_or(1.0) } else { 0.0 };
            let Some(src) = self.media(e, base, "src") else { return false };
            e.set("src", src);
            for a in ["muted", "autoplay", "playsinline", "preload", "crossorigin"] {
                e.drop_attr(a);
            }
            e.set("volume", short(volume));
            e.set("start", format!("{}s", short(from)));
            if skip > 0.0 {
                e.set("skip", format!("{}s", short(skip)));
            }
            if speed != 1.0 {
                e.set("speed", short(speed));
            }
            if until < self.total - 1e-6 {
                e.set("until", format!("{}s", short(until)));
            }
            self.videos += 1;
        }
        for name in ["src", "poster", "href", "xlink:href"] {
            if ((e.is("img") && name == "src") || (e.is("image") && name.ends_with("href")) || name == "poster") && e.get(name).is_some() {
                match self.media(e, base, name) {
                    Some(src) => e.set(name, src),
                    None => return false,
                }
            }
        }
        if let Some(style) = e.get("style").map(str::to_string) {
            let home = &mut self.home;
            let new = urls(&style.replace("&quot;", "'"), |u| home.take(base, u));
            if new.contains("url(") || style.contains("url(") {
                e.set("style", new.replace('"', "'"));
            }
        }
        if let Some(key) = e.get("data-var-text").map(str::to_string)
            && let Some(v) = self.values.get(&key)
        {
            let v = v.as_str().map_or(v.to_string(), str::to_string);
            e.kids = vec![Node::Text(v.replace('&', "&amp;").replace('<', "&lt;"))];
        }
        if placed.is_some() && (from > 1e-6 || until < self.total - 1e-6) {
            e.set("data-pf-from", short(from));
            e.set("data-pf-to", short(until));
        }
        if placed.is_some() && e.get("data-composition-id").is_none() {
            self.clips += 1;
        }
        let id = e.get("data-composition-id").map(str::to_string);
        match (host, id) {
            (Some(file), id) => self.mount(e, base, &file, id, (from, until), skip),
            (None, Some(id)) => {
                self.timeline(&id, from, skip);
                let ids = self.times(&e.kids);
                self.walk(&mut e.kids, base, (from, until), &ids, comp_name);
            }
            (None, None) => self.walk(&mut e.kids, base, comp, ids, comp_name),
        }
        true
    }

    fn timeline(&mut self, id: &str, from: f64, skip: f64) {
        match self.timelines.iter().find(|t| t.0 == id) {
            Some(t) if (t.1 - from).abs() > 1e-6 => self.report.lose(format!("composition \"{id}\" is used twice: its timeline runs only for the first")),
            Some(_) => {}
            None => self.timelines.push((id.into(), from, skip)),
        }
    }

    fn mount(&mut self, host: &mut El, base: &str, file: &str, id: Option<String>, span: (f64, f64), skip: f64) {
        let Some(rel) = self.home.inside(base, file) else {
            self.report.lose(format!("composition {file}: not in the project folder"));
            return;
        };
        if self.seen.contains(&rel) && self.seen.len() > 200 {
            return;
        }
        self.seen.push(rel.clone());
        let Ok(text) = std::fs::read_to_string(self.home.from.join(&rel)) else { return };
        let folder = rel.rfind('/').map_or("", |k| &rel[..=k]).to_string();
        let mut all = match page::parse(&text) {
            Ok(all) => all,
            Err(why) => {
                self.report.lose(format!("{rel}: {why}"));
                return;
            }
        };
        let inner = page::find(&all, &|e| e.is("template")).is_some();
        let mut nodes = if inner {
            take(&mut all, "template").unwrap_or_default()
        } else {
            take(&mut all, "body").unwrap_or(all)
        };
        let id = id.or_else(|| page::find(&nodes, &|e| e.get("data-composition-id").is_some()).and_then(|e| e.get("data-composition-id")).map(str::to_string)).unwrap_or_else(|| format!("part{}", self.seen.len()));
        let root = page::find(&nodes, &|e| e.get("data-composition-id").is_some()).and_then(|e| e.get("id")).unwrap_or("").to_string();
        let fresh = format!("{id}-{root}");
        let mut styles = vec![];
        lift(&mut nodes, &mut styles);
        for css in styles {
            self.sheet(&css, &folder, Some((&id, if root.is_empty() { "\u{0}" } else { &root })));
        }
        mark(&mut nodes, &id, &root, &fresh);
        self.timeline(&id, span.0, skip);
        self.scenes += 1;
        let ids = self.times(&nodes);
        self.walk(&mut nodes, &folder, span, &ids, Some(&id));
        host.drop_attr("data-composition-src");
        host.kids = nodes;
    }

    fn script(&mut self, e: &mut El, base: &str, comp: Option<&str>) -> bool {
        if let Some(src) = e.get("src").map(str::to_string) {
            let file = src.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
            let web = src.contains("://") || src.starts_with("//");
            let found = if web { None } else { self.home.take(base, &src) };
            let found = found.or_else(|| {
                let near = search(&self.home.from, &file, 0)?;
                self.home.take("", &near)
            });
            match found {
                Some(rel) => {
                    if web {
                        self.report.change(format!("{file} is read from {rel}, not from the web"));
                    }
                    e.set("src", rel);
                }
                None => {
                    self.report.lose(format!("script {src}: nothing is loaded from the web. Save {file} beside the film"));
                    e.set("src", file);
                }
            }
            return true;
        }
        if e.get("type").is_some_and(|t| t.contains("json")) {
            return true;
        }
        let code = e.text();
        if code.contains("three") && (code.contains("WebGLRenderer") || code.contains("THREE.")) {
            self.report.lose("a three.js scene: look at `check`, custom shaders are not drawn");
        }
        let mut code = code;
        for (i, _) in code.clone().match_indices(['"', '\'', '`']) {
            let quote = code.as_bytes().get(i).copied().unwrap_or(b'"') as char;
            if let Some(end) = code.get(i + 1..).and_then(|r| r.find(quote))
                && (4..200).contains(&end)
                && code[i + 1..i + 1 + end].contains('.')
            {
                let path = code[i + 1..i + 1 + end].to_string();
                self.home.take(base, &path);
            }
        }
        if let Some(comp) = comp {
            let root = format!("#{comp}-root");
            for q in ['"', '\'', '`'] {
                code = code.replace(&format!("{q}#root{q}"), &format!("{q}{root}{q}")).replace(&format!("{q}#root "), &format!("{q}{root} ")).replace(&format!("getElementById({q}root{q})"), &format!("getElementById({q}{comp}-root{q})"));
            }
            if code.contains("gsap") {
                code = format!("\ngsap.context(() => {{{code}\n}}, document.querySelector('[data-pf-comp=\"{comp}\"]'));\n");
            }
            e.kids = vec![Node::Text(code)];
        }
        true
    }

    fn spaced(&self, all: &mut [Node], inside: bool) {
        for n in all {
            match n {
                Node::Text(t) if inside && !t.trim().is_empty() => {
                    let mut out = String::new();
                    let mut chars = t.chars().peekable();
                    let mut before = ' ';
                    while let Some(c) = chars.next() {
                        let keep = c == ' ' && (before == ' ' || chars.peek() == Some(&' '));
                        out.push(if keep { '\u{a0}' } else { c });
                        before = c;
                    }
                    *t = out;
                }
                Node::El(e) if !["script", "style", "svg", "pre"].iter().any(|t| e.is(t)) => {
                    let own = self.pre.iter().any(|s| {
                        s.strip_prefix('.').map_or_else(|| s.strip_prefix('#').map_or_else(|| e.is(s), |i| e.get("id") == Some(i)), |c| e.get("class").is_some_and(|all| all.split_whitespace().any(|x| x == c)))
                    });
                    self.spaced(&mut e.kids, inside || own);
                }
                _ => {}
            }
        }
    }
}

fn take(all: &mut [Node], tag: &str) -> Option<Vec<Node>> {
    all.iter_mut().find_map(|n| match n {
        Node::El(e) if e.is(tag) => Some(std::mem::take(&mut e.kids)),
        Node::El(e) => take(&mut e.kids, tag),
        Node::Text(_) => None,
    })
}

fn lift(all: &mut Vec<Node>, styles: &mut Vec<String>) {
    all.retain_mut(|n| match n {
        Node::El(e) if e.is("style") => {
            styles.push(e.text());
            false
        }
        Node::El(e) => {
            lift(&mut e.kids, styles);
            true
        }
        Node::Text(_) => true,
    });
}

fn mark(all: &mut [Node], comp: &str, root: &str, fresh: &str) {
    for n in all {
        if let Node::El(e) = n {
            if e.get("data-composition-id").is_some() {
                e.drop_attr("data-composition-id");
                e.set("data-pf-comp", comp);
                if root == "root" {
                    e.set("id", fresh);
                }
            } else {
                mark(&mut e.kids, comp, root, fresh);
            }
        }
    }
}

fn sized(all: &mut [Node]) -> bool {
    all.iter_mut().any(|n| match n {
        Node::El(e) if e.get("data-composition-id").is_some() => {
            e.set("data-pf-size", "");
            true
        }
        Node::El(e) => sized(&mut e.kids),
        Node::Text(_) => false,
    })
}

fn evened(film: &str) -> String {
    let mut parts = film.split("round ");
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let end = part.find([')', ';', '"', '\'', '`', '\n']).unwrap_or(0);
        let four: Option<Vec<f64>> = part[..end].split_whitespace().map(|v| v.strip_suffix("px").unwrap_or(v).parse().ok()).collect();
        out += "round ";
        match four.filter(|f| f.len() == 4) {
            Some(f) => out += &format!("{}px{}", short(f.into_iter().fold(0.0, f64::max)), &part[end..]),
            None => out += part,
        }
    }
    out
}

fn measured(text: &str) -> bool {
    text.match_indices("ch").any(|(i, _)| text[..i].ends_with(|c: char| c.is_ascii_digit() || c == '}') && !text[i + 2..].starts_with(|c: char| c.is_alphanumeric()))
}

fn in_ems(value: &str, wide: f64) -> String {
    let (mut out, mut from) = (String::new(), 0);
    for (i, _) in value.match_indices("ch") {
        let start = value[from..i].rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).map_or(from, |k| from + k + value[from + k..].chars().next().map_or(1, char::len_utf8));
        let Some(n) = value[start..i].parse::<f64>().ok().filter(|_| !value[i + 2..].starts_with(|c: char| c.is_alphanumeric())) else { continue };
        out += &value[from..start];
        out += &format!("{}em", short(n * wide));
        from = i + 2;
    }
    out + &value[from..]
}

fn ems(mut film: String) -> String {
    let doc = scraper::Html::parse_document(&film);
    let Ok(styles) = scraper::Selector::parse("style") else { return film };
    let mut rules: Vec<(String, String)> = vec![];
    for sheet in doc.select(&styles) {
        pieces(&sheet.text().collect::<String>(), |head, body| {
            if let Some(body) = body.filter(|_| !head.starts_with('@')) {
                rules.push((head.to_string(), body.to_string()));
            }
        });
    }
    let named = |body: &str| {
        let mut family = declared(body, "font-family").or_else(|| declared(body, "font"))?;
        if let Some(name) = family.split_once("var(").and_then(|x| x.1.split([')', ',']).next()).map(str::to_string) {
            family += &rules.iter().rev().find_map(|r| declared(&r.1, name.trim())).unwrap_or_default();
        }
        let family = family.to_lowercase();
        Some(["mono", "code", "courier", "consol", "menlo"].iter().any(|w| family.contains(w)))
    };
    let fonts: Vec<(scraper::Selector, bool)> = rules.iter().filter_map(|r| Some((scraper::Selector::parse(&r.0).ok()?, named(&r.1)?))).collect();
    let wide = |e: scraper::ElementRef| {
        let mono = std::iter::once(e).chain(e.ancestors().filter_map(scraper::ElementRef::wrap)).find_map(|a| a.value().attr("style").and_then(named).or_else(|| fonts.iter().rev().find(|f| f.0.matches(&a)).map(|f| f.1)));
        if mono == Some(true) { 0.6 } else { 0.5 }
    };
    let mut changes: Vec<(String, String)> = vec![];
    for (head, body) in rules.iter().filter(|r| measured(&r.1)) {
        let found = named(body).map(|mono| if mono { 0.6 } else { 0.5 }).or_else(|| scraper::Selector::parse(head).ok().and_then(|s| doc.select(&s).next()).map(wide));
        changes.push((format!("{{{body}}}"), format!("{{{}}}", in_ems(body, found.unwrap_or(0.5)))));
    }
    let Ok(inline) = scraper::Selector::parse("[style]") else { return film };
    for e in doc.select(&inline) {
        if let Some(old) = e.value().attr("style").filter(|v| measured(v)) {
            changes.push((format!("style=\"{old}\""), format!("style=\"{}\"", in_ems(old, wide(e)))));
        }
    }
    for (old, new) in changes {
        film = film.replacen(&old, &new, 1);
    }
    film
}

fn search(dir: &Path, name: &str, deep: usize) -> Option<String> {
    let mut all: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().take(2000).collect();
    all.sort_by_key(|e| e.file_name());
    for e in &all {
        if e.file_name().to_string_lossy() == name && e.file_type().is_ok_and(|t| t.is_file()) {
            return Some(name.to_string());
        }
    }
    all.iter().filter(|e| deep < 5 && e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != ".git").find_map(|e| search(&e.path(), name, deep + 1).map(|r| format!("{}/{r}", e.file_name().to_string_lossy())))
}

pub fn start(index: &Path, to: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(index).map_err(|e| format!("can't read {}: {e}", index.display()))?;
    let from = index.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut all = page::parse(&text).map_err(|why| format!("{}: {why}", index.display()))?;
    let root = page::find(&all, &|e| e.get("data-composition-id").is_some() && !e.is("html")).ok_or(format!("{} has no element with data-composition-id", index.display()))?;
    let top = page::find(&all, &|e| e.is("html"));
    let mut report = Report::default();
    let shape = top.and_then(|t| t.get("data-resolution")).unwrap_or("");
    let (dw, dh) = match shape {
        "portrait" => (1080.0, 1920.0),
        "square" => (1080.0, 1080.0),
        "landscape-4k" => (3840.0, 2160.0),
        "portrait-4k" => (2160.0, 3840.0),
        _ => (1920.0, 1080.0),
    };
    let even = |v: f64| ((v / 2.0).round() * 2.0).clamp(64.0, 4096.0) as u32;
    let (w, h) = (even(number(root, "data-width").unwrap_or(dw)), even(number(root, "data-height").unwrap_or(dh)));
    let fps = number(root, "data-fps").unwrap_or(30.0).round().clamp(10.0, 120.0);
    let mut last: f64 = 0.0;
    page::each(&all, &mut |e| {
        if let (Some(a), Some(d)) = (number(e, "data-start"), number(e, "data-duration")) {
            last = last.max(a + d);
        }
    });
    let total = number(root, "data-duration").unwrap_or_else(|| {
        if last <= 0.0 {
            report.lose("the length: no data-duration says it, so the film is 10 s. Change the scene's duration");
        }
        if last > 0.0 { last } else { 10.0 }
    });
    let mut values = serde_json::Map::new();
    if let Some(declared) = top.and_then(|t| t.get("data-composition-variables")) {
        let plain = declared.replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
        for v in serde_json::from_str::<Vec<serde_json::Value>>(&plain).unwrap_or_default() {
            if let Some(id) = v["id"].as_str() {
                values.insert(id.into(), v["default"].clone());
            }
        }
    }
    let mut room = Room { home: Home::new(from, to), report, css: String::new(), sounds: vec![], timelines: vec![], pre: BTreeSet::new(), fonts: vec![], values, total, videos: 0, clips: 0, scenes: 0, seen: vec![] };
    crate::film::room_for(to)?;
    let mut head = take(&mut all, "head").unwrap_or_default();
    let mut body = take(&mut all, "body").unwrap_or_else(|| std::mem::take(&mut all));
    let none = HashMap::new();
    room.walk(&mut head, "", (0.0, total), &none, None);
    let ids = room.times(&body);
    room.walk(&mut body, "", (0.0, total), &ids, None);
    room.spaced(&mut body, false);
    sized(&mut body);
    room.css.insert_str(0, &format!("[data-pf-size] {{ position: relative; width: {w}px; height: {h}px }}\n"));
    let mut film = format!("<film width=\"{w}\" height=\"{h}\" fps=\"{}\">\n<style>\n{}.pf-off {{ visibility: hidden !important }}\n</style>\n", short(fps), room.css);
    for s in &room.sounds {
        film += &format!("<audio src=\"{}\"", s.src.replace('"', "&quot;"));
        if s.at > 1e-6 {
            film += &format!(" start=\"{}s\"", short(s.at));
        }
        if s.until < total - 1e-6 {
            film += &format!(" until=\"{}s\"", short(s.until));
        }
        if s.skip > 0.0 {
            film += &format!(" skip=\"{}s\"", short(s.skip));
        }
        if s.volume != 1.0 {
            film += &format!(" volume=\"{}\"", short(s.volume.clamp(0.0, 4.0)));
        }
        if s.fades.0 > 0.0 {
            film += &format!(" fade-in=\"{}s\"", short(s.fades.0));
        }
        if s.fades.1 > 0.0 {
            film += &format!(" fade-out=\"{}s\"", short(s.fades.1));
        }
        film += "/>\n";
        if s.speed != 1.0 {
            room.report.lose(format!("{}: played at its own speed, not {}", s.src, short(s.speed)));
        }
    }
    film += &format!("<scene duration=\"{}s\" style=\"padding: 0px\">\n<script>window.__timelines = window.__timelines || {{}};", short(total));
    if !room.values.is_empty() {
        let v = serde_json::Value::Object(room.values.clone()).to_string().replace("</", "<\\/");
        film += &format!(" window.__hyperframes = {{ getVariables: () => ({v}) }};");
    }
    film += "</script>\n";
    page::write(&head, &mut film);
    film += "\n";
    page::write(&body, &mut film);
    if film.contains("round ") && film.contains("inset(") {
        room.report.lose("rounded clips with four corner sizes (inset(… round a b c d)): all corners get the largest");
    }
    film = evened(&film);
    if measured(&film) {
        room.report.change("ch, the width of a 0, taken as 0.6em in a monospace font and 0.5em in others");
        film = ems(film);
    }
    let lines = serde_json::to_string(&room.timelines).unwrap_or("[]".into()).replace("</", "<\\/");
    film += &format!("\n<script>\n{}\n</script>\n</scene>\n</film>\n", SHIM.replace("TIMELINES", &lines));
    for (from, to) in &room.fonts {
        film = renamed(&film, from, &format!("'{to}'"));
    }
    if film.contains("cqw") {
        let width = film.split_once("<film width=\"").and_then(|x| x.1.split('"').next()?.parse::<f64>().ok()).unwrap_or(1920.0);
        let changed = shadows(&film, width);
        if changed != film {
            room.report.lose("cqw in box shadows: counted from the film's width, not from the box around it");
        }
        film = changed;
    }
    let mut report = room.report;
    let copied = room.home.copy(&mut report)?;
    let (film, left) = super::cure(film, to, &mut report);
    std::fs::write(to, &film).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let mut out = format!("Wrote {} from a HyperFrames project: {w}×{h}, {} s, {} fps; {}, {}, {}, {}. Its scripts and GSAP timelines run as written, in one scene.\n", to.display(), short(total), short(fps), count(room.clips, "timed clip"), count(room.scenes, "sub-composition"), count(room.videos, "video"), count(room.sounds.len(), "sound"));
    if copied > 0 {
        out += &format!("{} copied beside the film.\n", count(copied, "file"));
    }
    out += &report.said(20);
    if let Some(e) = left {
        out += &format!("The film can't be used yet: {e}\n");
    }
    out += &format!("Next: postyframes check {0}, then postyframes sheet {0}", to.display());
    Ok(out + "\n")
}
