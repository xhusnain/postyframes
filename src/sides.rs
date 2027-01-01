use crate::css::{Rule, Sheet, decls};
use ego_tree::NodeId;
use scraper::{ElementRef, Html};

pub const MARK: &str = "data-pf-side";
const WHOLE: [&str; 6] = ["split", "count-from", "level", "morph", "fit", "stagger"];
const FLAT: [&str; 9] = ["img", "svg", "video", "lottie", "world", "br", "canvas", "style", "captions"];

pub fn cut(sel: &str) -> Option<(String, bool)> {
    let (base, first) = [("::before", true), (":before", true), ("::after", false), (":after", false)].iter().find_map(|(end, first)| Some((sel.trim_end().strip_suffix(end)?, *first)))?;
    let open = base.is_empty() || base.ends_with(|c: char| c.is_whitespace() || ">+~".contains(c));
    Some((if open { format!("{base}*") } else { base.to_string() }, first))
}

pub fn said(v: &str, look: &dyn Fn(&str, &str) -> Option<String>) -> Result<Option<String>, String> {
    if matches!(v, "none" | "normal") {
        return Ok(None);
    }
    let way = |what: &str| Err(format!("content: {v} is not supported{what}. Write the text itself in quotes: content: \"1\""));
    let plain = crate::css::bare(v);
    if plain.contains("counters(") {
        return way(": counters() is not counted here");
    }
    if plain.contains("url(") {
        return Err("content: url() is not supported. Write content: \"\" with a size and background: url(a.png) center / cover".into());
    }
    let (mut out, mut rest) = (String::new(), v.trim());
    while let Some(q) = rest.chars().next() {
        if q != '"' && q != '\'' {
            let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            match word {
                "open-quote" => out.push('\u{201c}'),
                "close-quote" => out.push('\u{201d}'),
                _ => {
                    let call = rest.split_once('(').and_then(|(name, r)| r.split_once(')').map(|(inner, after)| (name, inner, after)));
                    let Some((name @ ("attr" | "counter"), inner, after)) = call else { return way("") };
                    let Some(text) = look(name, inner.trim()) else {
                        return way(if name == "attr" { ": attr() names something this element does not have" } else { ": counters are counted only after counter-reset or counter-increment" });
                    };
                    out += &text;
                    rest = after.trim_start();
                    continue;
                }
            }
            rest = after.trim_start();
            continue;
        }
        let mut chars = rest[1..].char_indices().peekable();
        let mut end = None;
        while let Some((i, c)) = chars.next() {
            if c == q {
                end = Some(i + 2);
                break;
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            let mut hex = String::new();
            while let Some((_, h)) = chars.peek().filter(|x| x.1.is_ascii_hexdigit() && hex.len() < 6) {
                hex.push(*h);
                chars.next();
            }
            if hex.is_empty() {
                out.extend(chars.next().map(|x| x.1));
            } else {
                out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                if chars.peek().is_some_and(|x| x.1 == ' ') {
                    chars.next();
                }
            }
        }
        let Some(end) = end else { return way("") };
        rest = rest[end..].trim_start();
    }
    Ok(Some(out))
}

fn won(e: ElementRef, sheet: &Sheet, side: Option<bool>, name: &str) -> Option<(String, usize)> {
    let hits = sheet.rules.iter().enumerate().filter(|(_, r)| r.side == side && r.selector.matches(&e));
    let ruled = hits.flat_map(|(i, r)| r.decls.iter().map(move |d| ((d.strong, r.weight, i), d))).filter(|x| x.1.name == name).max_by(|a, b| a.0.cmp(&b.0)).map(|x| x.1.clone());
    let own = e.value().attr("style").filter(|_| side.is_none()).and_then(|s| decls(s, 0).ok()).and_then(|l| l.into_iter().rfind(|d| d.name == name));
    let best = match (ruled, own) {
        (Some(r), Some(o)) => if r.strong && !o.strong { r } else { o },
        (r, o) => o.or(r)?,
    };
    Some((best.value, best.line))
}

fn counted(v: &str, or: i64) -> Vec<(String, i64)> {
    let mut out: Vec<(String, i64)> = vec![];
    for w in v.split_whitespace().filter(|w| *w != "none") {
        match (w.parse::<i64>(), out.last_mut()) {
            (Ok(n), Some(last)) => last.1 = n,
            _ => out.push((w.to_string(), or)),
        }
    }
    out
}

fn numbered(n: i64, style: &str) -> String {
    let roman = |mut n: i64| {
        let mut out = String::new();
        for (k, s) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
            while n >= k {
                out += s;
                n -= k;
            }
        }
        out
    };
    let letter = |n: i64| char::from(b'a' + ((n - 1) % 26) as u8).to_string();
    match style {
        "decimal-leading-zero" => format!("{n:02}"),
        "lower-roman" if (1..4000).contains(&n) => roman(n),
        "upper-roman" if (1..4000).contains(&n) => roman(n).to_uppercase(),
        "lower-alpha" | "lower-latin" if n > 0 => letter(n),
        "upper-alpha" | "upper-latin" if n > 0 => letter(n).to_uppercase(),
        _ => n.to_string(),
    }
}

fn count(e: ElementRef, sheet: &Sheet, side: Option<bool>, all: &mut Vec<(String, i64, NodeId)>) {
    let up = e.parent().map_or_else(|| e.id(), |p| p.id());
    let scope = if side.is_some() { e.id() } else { up };
    for (name, n) in won(e, sheet, side, "counter-reset").map_or(vec![], |x| counted(&x.0, 0)) {
        all.push((name, n, scope));
    }
    for (name, n) in won(e, sheet, side, "counter-increment").map_or(vec![], |x| counted(&x.0, 1)) {
        match all.iter_mut().rev().find(|c| c.0 == name && (c.2 == e.id() || e.ancestors().any(|a| a.id() == c.2))) {
            Some(c) => c.1 += n,
            None => all.push((name, n, scope)),
        }
    }
}

fn safe(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn graft(d: &mut Html, html: &str) -> Option<NodeId> {
    let part = Html::parse_fragment(html).tree;
    let root = d.tree.extend_tree(part).id();
    let made = d.tree.get(root)?.descendants().find(|n| n.value().as_element().is_some_and(|e| e.attr(MARK).is_some()))?.id();
    d.tree.get_mut(made)?.detach();
    Some(made)
}

pub fn any(rules: &[Rule]) -> bool {
    rules.iter().any(|r| r.side.is_some())
}

pub fn write(d: &mut Html, sheet: &Sheet) -> Vec<(usize, String)> {
    let mut wrong: Vec<(usize, String)> = vec![];
    let hosts: Vec<NodeId> = d.tree.nodes().filter_map(ElementRef::wrap).filter(|e| e.value().name() == "scene" || e.ancestors().filter_map(ElementRef::wrap).any(|a| a.value().name() == "scene")).filter(|e| !FLAT.contains(&e.value().name()) && !e.ancestors().filter_map(ElementRef::wrap).any(|a| FLAT.contains(&a.value().name()))).map(|e| e.id()).collect();
    let mut counts: Vec<(String, i64, NodeId)> = vec![];
    for host in hosts {
        let mut made = vec![];
        if let Some(e) = d.tree.get(host).and_then(ElementRef::wrap) {
            count(e, sheet, None, &mut counts);
        }
        for first in [true, false] {
            let Some(e) = d.tree.get(host).and_then(ElementRef::wrap) else { continue };
            let Some((v, line)) = won(e, sheet, Some(first), "content") else { continue };
            count(e, sheet, Some(first), &mut counts);
            let look = |kind: &str, inner: &str| {
                if kind == "attr" {
                    return e.value().attr(inner).map(String::from);
                }
                let (name, style) = inner.split_once(',').unwrap_or((inner, "decimal"));
                let found = counts.iter().rev().find(|c| c.0 == name.trim() && (c.2 == e.id() || e.ancestors().any(|a| a.id() == c.2)));
                found.map(|c| numbered(c.1, style.trim()))
            };
            let text = match said(&v, &look) {
                Ok(Some(t)) => t,
                Ok(None) => continue,
                Err(m) => {
                    if !wrong.iter().any(|w| w.0 == line) {
                        wrong.push((line, m));
                    }
                    continue;
                }
            };
            let of = |name: &str, side: Option<bool>| won(e, sheet, side, name).map_or(String::new(), |x| x.0);
            let shown = of("display", None);
            let row = e.value().name() == "scene" && shown.is_empty() || ["flex", "grid"].iter().any(|k| shown.contains(k));
            let side = of("display", Some(first));
            let apart = of("position", Some(first)) == "absolute" || matches!(side.as_str(), "block" | "flex" | "grid" | "table");
            let kids: Vec<_> = e.children().collect();
            let words = kids.iter().any(|k| k.value().as_text().is_some_and(|t| !t.trim().is_empty()) || k.value().as_element().is_some_and(|x| crate::film::inline(x.name()) && x.name() != "br"));
            let boxes = kids.iter().any(|k| k.value().as_element().is_some_and(|x| !crate::film::inline(x.name()) && crate::film::known(x.name())));
            let wrap = apart && !row && words && !boxes;
            if wrap && let Some(k) = WHOLE.iter().find(|k| e.value().attr(k).is_some()) {
                wrong.push((line, format!("a {} that is a box of its own does not work on an element with {k}. Put the {k} on a <span> or a <div> inside, or draw the box as a <div> beside the words", if first { "::before" } else { "::after" })));
                continue;
            }
            if wrap && of("background-clip", None).contains("text") | of("-webkit-background-clip", None).contains("text") {
                wrong.push((line, "a ::before or ::after that is a box of its own does not work on words with background-clip: text. Put those words into a <div> inside".into()));
                continue;
            }
            made.push((first, text, apart || row, wrap));
        }
        if made.iter().any(|m| m.3) {
            let kids: Vec<NodeId> = d.tree.get(host).map(|n| n.children().filter(|k| !k.value().as_element().is_some_and(|x| crate::film::silent(x.name()))).map(|k| k.id()).collect()).unwrap_or_default();
            if let Some(w) = graft(d, &format!("<div {MARK}=\"words\"></div>")) {
                for k in kids {
                    if let Some(mut n) = d.tree.get_mut(w) {
                        n.append_id(k);
                    }
                }
                if let Some(mut h) = d.tree.get_mut(host) {
                    h.append_id(w);
                }
            }
        }
        for (first, text, apart, _) in made {
            let name = if first { "before" } else { "after" };
            let own = if apart { " data-pf-apart=\"1\"" } else { "" };
            let Some(new) = graft(d, &format!("<span {MARK}=\"{name}\"{own}>{}</span>", safe(&text))) else { continue };
            if let Some(mut h) = d.tree.get_mut(host) {
                if first { h.prepend_id(new) } else { h.append_id(new) };
            }
        }
    }
    wrong
}
