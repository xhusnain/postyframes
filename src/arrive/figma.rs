use super::{Home, Report, page};
use serde_json::Value as J;
use std::path::{Path, PathBuf};

const HOLD: f64 = 3.0;

pub enum Design {
    Json(PathBuf),
    Drawings(Vec<PathBuf>),
}

fn has(p: &Path, end: &str) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(end))
}

pub fn found(file: &Path) -> Option<Design> {
    if file.is_dir() {
        let mut all: Vec<PathBuf> = std::fs::read_dir(file).ok()?.flatten().map(|e| e.path()).filter(|p| has(p, "svg")).collect();
        all.sort();
        return (!all.is_empty()).then_some(Design::Drawings(all));
    }
    if has(file, "svg") && file.is_file() {
        return Some(Design::Drawings(vec![file.to_path_buf()]));
    }
    (has(file, "json") && std::fs::read_to_string(file).is_ok_and(|t| t.contains("\"absoluteBoundingBox\""))).then(|| Design::Json(file.to_path_buf()))
}

fn number(v: &J, name: &str, other: f64) -> f64 {
    v[name].as_f64().unwrap_or(other)
}

fn short(n: f64) -> String {
    super::eval::shown((n * 100.0).round() / 100.0)
}

fn colour(c: &J, fade: f64) -> String {
    let part = |n: &str| (number(c, n, 0.0).clamp(0.0, 1.0) * 255.0).round() as u8;
    let a = number(c, "a", 1.0) * fade;
    if a >= 0.999 {
        format!("#{:02x}{:02x}{:02x}", part("r"), part("g"), part("b"))
    } else {
        format!("rgba({}, {}, {}, {})", part("r"), part("g"), part("b"), short(a))
    }
}

fn shown(v: &J) -> impl Iterator<Item = &J> {
    v.as_array().into_iter().flatten().filter(|p| p["visible"].as_bool() != Some(false))
}

fn safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn size(node: &J) -> (f64, f64, f64, f64) {
    let b = &node["absoluteBoundingBox"];
    (number(b, "x", 0.0), number(b, "y", 0.0), number(b, "width", 0.0), number(b, "height", 0.0))
}

fn corners(node: &J) -> String {
    let px = |v: f64| format!("{}px", short(v));
    if node["type"] == "ELLIPSE" {
        "border-radius: 50% / 50%; ".into()
    } else if let Some(r) = node["rectangleCornerRadii"].as_array() {
        format!("border-radius: {}; ", r.iter().map(|r| px(r.as_f64().unwrap_or(0.0))).collect::<Vec<_>>().join(" "))
    } else if number(node, "cornerRadius", 0.0) > 0.0 {
        format!("border-radius: {}; ", px(number(node, "cornerRadius", 0.0)))
    } else {
        String::new()
    }
}

struct Made<'a> {
    report: &'a mut Report,
    home: Home,
    words: usize,
    layers: usize,
}

impl Made<'_> {
    fn lose(&mut self, node: &J, what: &str) {
        self.report.lose(format!("\"{}\": {what}", node["name"].as_str().unwrap_or("a layer")));
    }

    fn paint(&mut self, node: &J, w: f64, h: f64) -> Option<String> {
        let mut layers = vec![];
        for p in shown(&node["fills"]) {
            let fade = number(p, "opacity", 1.0);
            let stops: Vec<String> = p["gradientStops"].as_array().into_iter().flatten().map(|s| format!("{} {}%", colour(&s["color"], fade), short(number(s, "position", 0.0) * 100.0))).collect();
            match p["type"].as_str().unwrap_or("") {
                "SOLID" => {
                    let c = colour(&p["color"], fade);
                    layers.push(format!("linear-gradient({c}, {c})"));
                }
                "GRADIENT_LINEAR" => {
                    let at = |i: usize, n: &str| number(&p["gradientHandlePositions"][i], n, 0.0);
                    let angle = ((at(1, "x") - at(0, "x")) * w).atan2(-(at(1, "y") - at(0, "y")) * h).to_degrees();
                    layers.push(format!("linear-gradient({}deg, {})", short(angle), stops.join(", ")));
                }
                "GRADIENT_RADIAL" => layers.push(format!("radial-gradient(circle, {})", stops.join(", "))),
                "IMAGE" => {
                    let name = p["imageRef"].as_str().or(p["imageHash"].as_str()).unwrap_or("");
                    let file = ["png", "jpg", "jpeg", "webp"].iter().find_map(|end| self.home.take("", &format!("images/{name}.{end}")));
                    match file {
                        Some(f) => {
                            let seat = self.seat(node, p, w, h);
                            layers.push(format!("url('{f}') {seat} no-repeat"));
                        }
                        None => {
                            self.lose(node, &format!("its picture is not on disk. Save it as images/{name}.png beside the file"));
                            layers.push("linear-gradient(#cccccc, #cccccc)".into());
                        }
                    }
                }
                other => self.lose(node, &format!("a {other} fill is left out")),
            }
        }
        if layers.len() > 1 {
            let solid = layers.iter().rposition(|l| l.starts_with("url(") || l.starts_with("linear-gradient") || l.starts_with("radial"));
            self.lose(node, "several fills: only one is drawn");
            let picture = layers.iter().rposition(|l| l.starts_with("url(")).filter(|_| layers.last().is_some_and(|l| l.contains("rgba(")));
            return picture.or(solid).map(|k| layers.swap_remove(k));
        }
        layers.pop()
    }

    fn seat(&mut self, node: &J, fill: &J, w: f64, h: f64) -> String {
        match fill["scaleMode"].as_str() {
            Some("FIT") => return "center / contain".into(),
            Some("TILE") => self.lose(node, "its picture is laid as tiles: it is drawn once and fills the shape"),
            Some("STRETCH" | "CROP") => {
                let at = |r: usize, c: usize| fill["imageTransform"][r][c].as_f64();
                if let (Some(across), Some(lean), Some(left), Some(slant), Some(down), Some(top)) = (at(0, 0), at(0, 1), at(0, 2), at(1, 0), at(1, 1), at(1, 2)) {
                    if across > 1e-4 && down > 1e-4 && lean.abs() < 1e-3 && slant.abs() < 1e-3 {
                        let (wide, high) = (w / across, h / down);
                        return format!("{}px {}px / {}px {}px", short(-left * wide), short(-top * high), short(wide), short(high));
                    }
                    self.lose(node, "its picture is turned or mirrored inside the shape: it is drawn upright and fills the shape");
                }
            }
            _ => {}
        }
        "center / cover".into()
    }

    fn mask(&mut self, node: &J, from: (f64, f64)) -> Option<String> {
        let kind = node["type"].as_str().unwrap_or("");
        if !matches!(kind, "ELLIPSE" | "RECTANGLE" | "ROUNDED_RECTANGLE" | "FRAME") {
            return None;
        }
        if number(node, "rotation", 0.0).abs() > 0.001 {
            self.lose(node, "the mask is turned: its upright outline is used");
        }
        let full = shown(&node["fills"]).any(|p| p["type"] == "IMAGE" || p["type"] == "SOLID" && number(p, "opacity", 1.0) * number(&p["color"], "a", 1.0) > 0.99);
        if node["maskType"] == "LUMINANCE" || node["maskType"] != "VECTOR" && (!full || number(node, "opacity", 1.0) < 0.99) {
            self.lose(node, "the mask is soft or see-through: it cuts with a hard edge");
        }
        let (x, y, w, h) = size(node);
        Some(format!("position: absolute; left: {}px; top: {}px; width: {}px; height: {}px; {}overflow: hidden", short(x - from.0), short(y - from.1), short(w), short(h), corners(node)))
    }

    fn effects(&mut self, node: &J, words: bool) -> String {
        let (mut shadows, mut css) = (vec![], String::new());
        for e in shown(&node["effects"]) {
            let (x, y, r) = (number(&e["offset"], "x", 0.0), number(&e["offset"], "y", 0.0), number(e, "radius", 0.0));
            match e["type"].as_str().unwrap_or("") {
                kind @ ("DROP_SHADOW" | "INNER_SHADOW") => {
                    let c = colour(&e["color"], 1.0);
                    if words {
                        shadows.push(format!("{}px {}px {}px {c}", short(x), short(y), short(r)));
                    } else {
                        let inset = if kind == "INNER_SHADOW" { "inset " } else { "" };
                        shadows.push(format!("{inset}{}px {}px {}px {}px {c}", short(x), short(y), short(r), short(number(e, "spread", 0.0))));
                    }
                }
                "LAYER_BLUR" => css += &format!("filter: blur({}px); ", short(r / 2.0)),
                other => self.lose(node, &format!("the {other} effect is left out")),
            }
        }
        if !shadows.is_empty() {
            css += &format!("{}: {}; ", if words { "text-shadow" } else { "box-shadow" }, shadows.join(", "));
        }
        css
    }

    fn node(&mut self, node: &J, from: (f64, f64), out: &mut String, deep: usize) {
        if node["visible"].as_bool() == Some(false) {
            return;
        }
        if deep > 40 {
            self.lose(node, "layers nested more than 40 deep are left out");
            return;
        }
        if self.layers >= 5000 {
            self.report.lose("more than 5,000 layers: the rest is left out");
            return;
        }
        self.layers += 1;
        let (x, y, w, h) = size(node);
        let kind = node["type"].as_str().unwrap_or("");
        let mut css = format!("position: absolute; left: {}px; top: {}px; width: {}px; height: {}px; ", short(x - from.0), short(y - from.1), short(w), short(h));
        let fade = number(node, "opacity", 1.0);
        if fade < 0.999 {
            css += &format!("opacity: {}; ", short(fade));
        }
        if number(node, "rotation", 0.0).abs() > 0.001 {
            self.lose(node, "it is turned: its upright outline is used");
        }
        if node["isMask"].as_bool() == Some(true) {
            self.lose(node, "a mask is left out");
            return;
        }
        if let Some(b) = node["blendMode"].as_str().filter(|b| !matches!(*b, "NORMAL" | "PASS_THROUGH")) {
            self.lose(node, &format!("the {b} blend mode is drawn as normal"));
        }
        if kind == "TEXT" {
            self.text(node, css, out);
            return;
        }
        if matches!(kind, "VECTOR" | "BOOLEAN_OPERATION" | "STAR" | "LINE" | "REGULAR_POLYGON") {
            let paths: Vec<&str> = node["fillGeometry"].as_array().into_iter().flatten().chain(node["strokeGeometry"].as_array().into_iter().flatten()).filter_map(|p| p["path"].as_str()).collect();
            if paths.is_empty() {
                let wide = number(node, "strokeWeight", 1.0);
                if let Some(s) = shown(&node["strokes"]).find(|s| s["type"] == "SOLID").filter(|_| (w < 0.5) != (h < 0.5)) {
                    let (dx, dy) = if w < 0.5 { (wide / 2.0, 0.0) } else { (0.0, wide / 2.0) };
                    *out += &format!("<div style=\"position: absolute; left: {}px; top: {}px; width: {}px; height: {}px; opacity: {}; background: {}\"></div>\n", short(x - from.0 - dx), short(y - from.1 - dy), short(w.max(wide)), short(h.max(wide)), short(fade), colour(&s["color"], number(s, "opacity", 1.0)));
                    return;
                }
                self.lose(node, "a drawn shape without its outline. Fetch the file with geometry=paths, or export it as SVG");
                return;
            }
            let ink = shown(&node["fills"]).chain(shown(&node["strokes"])).find(|p| p["type"] == "SOLID").map_or("#888888".into(), |p| colour(&p["color"], number(p, "opacity", 1.0)));
            *out += &format!("<svg viewBox=\"0 0 {} {}\" style=\"{css}overflow: visible\">", short(w.max(1.0)), short(h.max(1.0)));
            for d in paths {
                *out += &format!("<path d=\"{}\" fill=\"{ink}\"/>", safe(d));
            }
            *out += "</svg>\n";
            return;
        }
        if let Some(fill) = self.paint(node, w, h) {
            css += &format!("background: {fill}; ");
        }
        css += &corners(node);
        if let Some(s) = shown(&node["strokes"]).find(|s| s["type"] == "SOLID") {
            let (wide, ink) = (number(node, "strokeWeight", 1.0), colour(&s["color"], number(s, "opacity", 1.0)));
            let inside = match node["strokeAlign"].as_str() {
                Some("OUTSIDE") => 0.0,
                Some("CENTER") => wide / 2.0,
                _ => wide,
            };
            css += &if css.contains("url(") { format!("outline: {}px solid {ink}; outline-offset: {}px; ", short(wide), short(-inside)) } else { format!("border: {}px solid {ink}; box-sizing: border-box; ", short(wide)) };
        }
        css += &self.effects(node, false);
        if node["clipsContent"].as_bool() == Some(true) {
            css += "overflow: hidden; ";
        }
        let edge = if css.contains("border: ") { number(node, "strokeWeight", 1.0) } else { 0.0 };
        *out += &format!("<div style=\"{}\">\n", css.trim_end_matches("; "));
        let (mut from, mut cut) = ((x + edge, y + edge), false);
        for k in node["children"].as_array().into_iter().flatten() {
            if k["isMask"].as_bool() == Some(true) && k["visible"].as_bool() != Some(false) && let Some(css) = self.mask(k, (x + edge, y + edge)) {
                if cut {
                    self.lose(k, "a second mask in one group: it takes over from the first");
                    *out += "</div>\n";
                }
                *out += &format!("<div style=\"{css}\">\n");
                (from, cut) = ((size(k).0, size(k).1), true);
                continue;
            }
            self.node(k, from, out, deep + 1);
        }
        *out += if cut { "</div>\n" } else { "" };
        *out += "</div>\n";
    }

    fn text(&mut self, node: &J, mut css: String, out: &mut String) {
        self.words += 1;
        let s = &node["style"];
        let family = s["fontFamily"].as_str().unwrap_or("sans-serif").replace(['\'', '"', ';', '<'], "");
        css += &format!("margin: 0px; font-family: '{family}'; font-size: {}px; font-weight: {}; ", short(number(s, "fontSize", 16.0)), number(s, "fontWeight", 400.0));
        if s["italic"].as_bool() == Some(true) {
            css += "font-style: italic; ";
        }
        if number(s, "letterSpacing", 0.0) != 0.0 {
            css += &format!("letter-spacing: {}px; ", short(number(s, "letterSpacing", 0.0)));
        }
        if number(s, "lineHeightPx", 0.0) > 0.0 {
            css += &format!("line-height: {}px; ", short(number(s, "lineHeightPx", 0.0)));
        }
        let align = match s["textAlignHorizontal"].as_str() {
            Some("CENTER") => "center",
            Some("RIGHT") => "right",
            _ => "left",
        };
        let keep = if s["textAutoResize"] == "WIDTH_AND_HEIGHT" { "pre" } else { "pre-wrap" };
        css += &format!("text-align: {align}; white-space: {keep}; ");
        match s["textCase"].as_str() {
            Some("UPPER") => css += "text-transform: uppercase; ",
            Some("LOWER") => css += "text-transform: lowercase; ",
            _ => {}
        }
        if let Some(p) = shown(&node["fills"]).next() {
            if p["type"] == "SOLID" {
                css += &format!("color: {}; ", colour(&p["color"], number(p, "opacity", 1.0)));
            } else {
                self.lose(node, "the words have a gradient or picture fill: they are black");
            }
        }
        css += &self.effects(node, true);
        if node["characterStyleOverrides"].as_array().is_some_and(|a| a.iter().any(|x| x.as_u64() != Some(0))) {
            self.lose(node, "the words have several styles: the first is used for all");
        }
        let words = safe(node["characters"].as_str().unwrap_or("")).replace(['\u{2028}', '\u{2029}'], "\n").replace('\n', "<br>");
        *out += &format!("<div style=\"{}\">{words}</div>\n", css.trim_end_matches("; "));
    }
}

fn frames<'a>(v: &'a J, out: &mut Vec<&'a J>) {
    match v["type"].as_str() {
        Some("DOCUMENT" | "CANVAS" | "SECTION") => v["children"].as_array().into_iter().flatten().for_each(|k| frames(k, out)),
        Some(_) if v["visible"].as_bool() != Some(false) && size(v).2 > 0.0 => out.push(v),
        _ => {}
    }
}

fn even(v: f64) -> f64 {
    ((v / 2.0).round() * 2.0).clamp(64.0, 4096.0)
}

fn fitted(inner: &str, own: (f64, f64), film: (f64, f64)) -> String {
    let scale = (film.0 / own.0).min(film.1 / own.1);
    let (x, y) = ((film.0 - own.0 * scale) / 2.0, (film.1 - own.1 * scale) / 2.0);
    let moved = if (scale - 1.0).abs() < 0.001 && x.abs() < 1.0 && y.abs() < 1.0 { String::new() } else { format!("; transform: translate({}px, {}px) scale({}); transform-origin: 0px 0px", short(x), short(y), super::eval::shown((scale * 10000.0).round() / 10000.0)) };
    format!("<scene duration=\"{HOLD}s\" camera=\"1.04\" style=\"padding: 0px\">\n<div style=\"position: absolute; left: 0px; top: 0px; width: {}px; height: {}px{moved}\">\n{inner}</div>\n</scene>\n", short(own.0), short(own.1))
}

fn drawing(made: &mut Made, file: &Path) -> Result<(String, (f64, f64)), String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if std::fs::metadata(file).is_ok_and(|m| m.len() > 8_000_000) {
        return Err(format!("{name} is over 8 MB, the most a drawing may be"));
    }
    let src = std::fs::read_to_string(file).map_err(|e| format!("can't read {name}: {e}"))?;
    let all = page::parse(&src).map_err(|why| format!("{name}: {why}"))?;
    let svg = page::find(&all, &|e| e.is("svg")).ok_or(format!("{name} has no <svg>"))?;
    let view: Vec<f64> = svg.get("viewBox").map_or(vec![], |v| v.split([' ', ',']).filter_map(|n| n.parse().ok()).collect());
    let side = |attr: &str, i: usize| svg.get(attr).and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).or(view.get(i).copied()).filter(|v| *v > 0.0);
    let (Some(w), Some(h)) = (side("width", 2), side("height", 3)) else { return Err(format!("{name} does not say how large it is")) };
    page::each(&all, &mut |e| {
        if e.is("text") {
            made.words += 1;
        }
        if e.is("script") || e.is("foreignObject") {
            made.report.lose(format!("{name}: <{}> is left out", e.tag));
        }
        if e.is("image") {
            made.report.lose(format!("{name}: a picture inside the drawing (<image>) is left out. Export it as its own PNG and add it with <img>"));
        }
        if e.get("href").or_else(|| e.get("xlink:href")).is_some_and(|h| !h.starts_with('#') && !h.starts_with("data:")) {
            made.report.lose(format!("{name}: a <{}> that points outside the file is left out", e.tag));
        }
    });
    if page::find(&all, &|e| e.is("text")).is_none() {
        made.report.lose(format!("{name} has no <text>: if it should have words, export it from Figma with \"Outline text\" off"));
    }
    let mut root = page::El { tag: "svg".into(), attrs: svg.attrs.clone(), kids: copy(&svg.kids) };
    root.attrs.retain(|a| !a.0.starts_with("xmlns"));
    if root.get("viewBox").is_none() {
        root.set("viewBox", format!("0 0 {} {}", short(w), short(h)));
    }
    root.drop_attr("width");
    root.drop_attr("height");
    root.set("style", format!("width: {}px; height: {}px", short(w), short(h)));
    let mut out = String::new();
    page::write(&[page::Node::El(root)], &mut out);
    Ok((out + "\n", (w, h)))
}

fn copy(all: &[page::Node]) -> Vec<page::Node> {
    all.iter()
        .filter_map(|n| match n {
            page::Node::Text(t) => Some(page::Node::Text(t.clone())),
            page::Node::El(e) if e.is("script") || e.is("foreignObject") || e.is("image") => None,
            page::Node::El(e) => {
                let mut attrs = e.attrs.clone();
                attrs.retain(|a| !(a.0.ends_with("href") && !a.1.starts_with('#') && !a.1.starts_with("data:")) && !a.0.starts_with("on"));
                Some(page::Node::El(page::El { tag: e.tag.clone(), attrs, kids: copy(&e.kids) }))
            }
        })
        .collect()
}

pub fn start(design: &Design, to: &Path) -> Result<String, String> {
    let mut report = Report::default();
    let first = match design {
        Design::Json(f) => f,
        Design::Drawings(all) => &all[0],
    };
    let dir = first.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    crate::film::room_for(to)?;
    let mut made = Made { report: &mut report, home: Home::new(dir, to), words: 0, layers: 0 };
    let mut parts: Vec<(String, (f64, f64))> = vec![];
    match design {
        Design::Json(file) => {
            if std::fs::metadata(file).is_ok_and(|m| m.len() > 60_000_000) {
                return Err(format!("{} is over 60 MB, the most a Figma file may be", file.display()));
            }
            let src = std::fs::read_to_string(file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
            let v: J = serde_json::from_str(&src).map_err(|e| format!("{} can't be read as JSON (layers may be nested at most about 60 deep): {e}", file.display()))?;
            let mut all = vec![];
            frames(&v["document"], &mut all);
            for n in v["nodes"].as_object().into_iter().flatten() {
                frames(&n.1["document"], &mut all);
            }
            if all.len() > 100 {
                made.report.lose(format!("{} frames: only the first 100 are brought in", all.len()));
            }
            for f in all.into_iter().take(100) {
                let (x, y, w, h) = size(f);
                if f["children"].as_array().is_some_and(Vec::is_empty) && shown(&f["fills"]).next().is_none() {
                    made.lose(f, "an empty frame is left out");
                    continue;
                }
                let mut inner = String::new();
                made.node(f, (x, y), &mut inner, 0);
                parts.push((inner, (w, h)));
            }
        }
        Design::Drawings(all) => {
            if all.len() > 100 {
                made.report.lose(format!("{} drawings: only the first 100 are brought in", all.len()));
            }
            for f in all.iter().take(100) {
                parts.push(drawing(&mut made, f)?);
            }
        }
    }
    let Some(&(_, (w, h))) = parts.first() else { return Err("no frame is in this file".into()) };
    let film_size = (even(w), even(h));
    if parts.iter().any(|p| (p.1.0 - w).abs() > 1.0 || (p.1.1 - h).abs() > 1.0) {
        made.report.lose("the frames differ in size: each is scaled to fit the size of the first");
    }
    let mut film = format!("<film width=\"{}\" height=\"{}\" fps=\"30\">\n<style>\nfilm {{ background: #ffffff; color: #000000 }}\n</style>\n", film_size.0, film_size.1);
    for (inner, own) in &parts {
        film += &fitted(inner, *own, film_size);
    }
    film += "</film>\n";
    let (words, home) = (made.words, made.home);
    home.copy(&mut report)?;
    let (film, left) = super::cure(film, to, &mut report);
    std::fs::write(to, &film).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    let n = parts.len();
    let mut out = format!("Wrote {} from a Figma {}: {}×{}, {n} frame{} as scene{} of {HOLD} s each, {words} piece{} of text kept as text. Only a slow camera drift moves: give each scene its movements.\n", to.display(), if matches!(design, Design::Json(_)) { "file" } else { "SVG export" }, film_size.0, film_size.1, if n == 1 { "" } else { "s" }, if n == 1 { "" } else { "s" }, if words == 1 { "" } else { "s" });
    out += &report.said(25);
    if let Some(e) = left {
        out += &format!("The film can't be used yet: {e}\n");
    }
    out += &format!("Next: postyframes check {0}, then postyframes sheet {0}", to.display());
    Ok(out + "\n")
}
