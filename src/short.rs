use crate::css::{Decl, split_top};

const SIDES: [&str; 4] = ["margin", "padding", "inset", "border"];
const QUIET: [&str; 14] = [
    "will-change", "pointer-events", "cursor", "user-select", "-webkit-user-select", "touch-action", "-webkit-tap-highlight-color", "-webkit-font-smoothing", "-moz-osx-font-smoothing", "text-rendering", "-webkit-text-size-adjust", "text-size-adjust",
    "overscroll-behavior", "caret-color",
];

pub fn quiet(name: &str) -> bool {
    QUIET.contains(&name) || name.starts_with("scroll-") || name.starts_with("scrollbar-")
}

fn side(kind: &str, start: bool, rtl: bool) -> &'static str {
    match (kind, start) {
        ("block", true) => "top",
        ("block", false) => "bottom",
        (_, s) if s != rtl => "left",
        _ => "right",
    }
}

fn logical(name: &str) -> Option<(&str, &str, Option<bool>)> {
    let base = SIDES.into_iter().find(|b| name.strip_prefix(b).is_some_and(|r| r.starts_with('-')))?;
    match &name[base.len() + 1..] {
        "inline" => Some((base, "inline", None)),
        "block" => Some((base, "block", None)),
        "inline-start" => Some((base, "inline", Some(true))),
        "inline-end" => Some((base, "inline", Some(false))),
        "block-start" => Some((base, "block", Some(true))),
        "block-end" => Some((base, "block", Some(false))),
        _ => None,
    }
}

const OTHER: [(&str, &str); 4] = [("grid-gap", "gap"), ("grid-row-gap", "row-gap"), ("grid-column-gap", "column-gap"), ("word-wrap", "overflow-wrap")];

const MOVE: [&str; 7] = ["animation-name", "animation-duration", "animation-timing-function", "animation-delay", "animation-iteration-count", "animation-direction", "animation-fill-mode"];

const PREFIXED: [&str; 7] = ["animation", "transform", "transform-origin", "box-shadow", "border-radius", "box-sizing", "transition"];

fn unprefixed(name: &str) -> Option<&str> {
    let bare = ["-webkit-", "-moz-", "-ms-"].iter().find_map(|p| name.strip_prefix(p))?;
    (PREFIXED.contains(&bare) || MOVE.contains(&bare)).then_some(bare)
}

pub fn known(name: &str) -> bool {
    name == "font" || name == "flex-flow" || OTHER.iter().any(|o| o.0 == name) || unprefixed(name).is_some() || logical(name).is_some()
}

pub fn moved(all: &mut Vec<(Decl, u8)>, value: impl Fn(&str) -> String) {
    let Some(at) = all.iter().rposition(|(d, _)| d.name == MOVE[0]) else { return };
    if all.iter().any(|(d, _)| d.name == "animation") {
        return;
    }
    let lists: Vec<Vec<String>> = MOVE.iter().map(|n| all.iter().rev().find(|(d, _)| d.name == *n).map_or(vec![], |(d, _)| split_top(&value(&d.value), ','))).collect();
    let moves: Vec<String> = (0..lists[0].len()).filter(|i| lists[0][*i] != "none").map(|i| {
        let one = |k: usize, or: &str| lists[k].get(i % lists[k].len().max(1)).cloned().unwrap_or_else(|| or.to_string());
        [one(0, ""), one(1, "0s"), one(2, "ease"), one(3, "0s"), one(4, "1"), one(5, "normal"), one(6, "")].join(" ")
    }).collect();
    let (mut joined, from) = all[at].clone();
    (joined.name, joined.value) = ("animation".into(), if moves.is_empty() { "none".into() } else { moves.join(", ") });
    all.retain(|(d, _)| !MOVE.contains(&d.name.as_str()));
    all.push((joined, from));
}

fn font(v: &str) -> Result<Vec<(String, String)>, String> {
    let bad = || format!("\"{v}\" is not understood. Write weight, size and family, like font: 700 24px/1.2 Inter");
    let v = v.replace(" /", "/").replace("/ ", "/");
    let parts = split_top(&v, ' ');
    let sized = |w: &String| w.starts_with(|c: char| c.is_ascii_digit() || c == '.') && w.split('/').next().is_some_and(|x| x.ends_with(|c: char| c.is_alphabetic() || c == '%')) || w.starts_with("calc(") || w.starts_with("clamp(") || w.starts_with("min(") || w.starts_with("max(");
    let k = parts.iter().position(sized).ok_or_else(bad)?;
    let (mut style, mut weight) = ("normal", "normal");
    for w in &parts[..k] {
        match w.as_str() {
            "normal" | "small-caps" => {}
            "italic" | "oblique" => style = w,
            "bold" => weight = w,
            w if w.parse::<f64>().is_ok() => weight = w,
            _ => return Err(bad()),
        }
    }
    if parts[..k].iter().any(|w| w == "small-caps") {
        return Err("small-caps is not supported. Use text-transform: uppercase and a smaller size".into());
    }
    let (size, line) = match split_top(&parts[k], '/')[..] {
        [ref s] => (s.clone(), "normal".to_string()),
        [ref s, ref l] => (s.clone(), l.clone()),
        _ => return Err(bad()),
    };
    let family = parts[k + 1..].join(" ");
    if family.is_empty() {
        return Err(bad());
    }
    Ok([("font-style", style.to_string()), ("font-weight", weight.to_string()), ("font-variant-numeric", "normal".into()), ("font-size", size), ("line-height", line), ("font-family", family)].map(|(k, v)| (k.to_string(), v)).to_vec())
}

fn flow(v: &str) -> Result<Vec<(String, String)>, String> {
    let (mut way, mut wrap) = (None, None);
    for w in split_top(v, ' ') {
        let slot = match w.as_str() {
            "row" | "row-reverse" | "column" | "column-reverse" => &mut way,
            "nowrap" | "wrap" | "wrap-reverse" => &mut wrap,
            _ => return Err(format!("{w} is not known. Write a direction (row, row-reverse, column, column-reverse), a wrap (nowrap, wrap, wrap-reverse) or one of each, like flex-flow: row wrap")),
        };
        if slot.replace(w).is_some() {
            return Err(format!("\"{v}\" says the same thing twice. Write one direction and one wrap, like flex-flow: row wrap"));
        }
    }
    if way.is_none() && wrap.is_none() {
        return Err("flex-flow is empty. Write it like flex-flow: row wrap".into());
    }
    Ok([("flex-direction", way.unwrap_or_else(|| "row".into())), ("flex-wrap", wrap.unwrap_or_else(|| "nowrap".into()))].map(|(k, v)| (k.to_string(), v)).to_vec())
}

pub fn long(d: &Decl, value: &str, rtl: bool) -> Result<Vec<Decl>, String> {
    let made = if let Some(o) = OTHER.iter().find(|o| o.0 == d.name) {
        vec![(o.1.to_string(), value.to_string())]
    } else if let Some(bare) = unprefixed(&d.name) {
        vec![(bare.to_string(), value.to_string())]
    } else if d.name == "font" {
        font(value)?
    } else if d.name == "flex-flow" {
        flow(value)?
    } else if let Some((base, kind, one)) = logical(&d.name) {
        let name = |start: bool| if base == "inset" { side(kind, start, rtl).to_string() } else { format!("{base}-{}", side(kind, start, rtl)) };
        match one {
            Some(start) => vec![(name(start), value.to_string())],
            None if base == "border" => vec![(name(true), value.to_string()), (name(false), value.to_string())],
            None => {
                let p = split_top(value, ' ');
                let (Some(a), true) = (p.first(), p.len() < 3) else { return Err(format!("\"{value}\" needs one or two sizes, like {}: 20px 40px", d.name)) };
                vec![(name(true), a.clone()), (name(false), p.get(1).unwrap_or(a).clone())]
            }
        }
    } else {
        return Ok(vec![d.clone()]);
    };
    Ok(made.into_iter().map(|(name, value)| Decl { name, value, ..d.clone() }).collect())
}
