use super::{
    Home, Report,
    eval::{self, Clock, Element, File, Link, Run, V, get, text},
    tsx,
};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
};

#[derive(Default)]
struct Dom {
    key: String,
    tag: String,
    text: Option<String>,
    attrs: Vec<(String, String)>,
    style: Vec<(String, String)>,
    kids: Vec<Dom>,
}

struct Heard {
    src: String,
    from: usize,
    to: usize,
    skip: f64,
    speed: f64,
    volume: Vec<(usize, f64)>,
}

#[derive(Clone, Copy)]
struct Place<'a> {
    at: Clock,
    frame: usize,
    path: &'a str,
    line: &'a str,
}

struct Reader<'a> {
    run: &'a Run,
    home: Home,
    heard: BTreeMap<String, Heard>,
    lost: BTreeMap<String, Vec<String>>,
    videos: BTreeMap<String, (f64, f64)>,
    classes: usize,
    deep: u32,
    made: usize,
}

const MOST_MADE: usize = 50_000;
const DEEPEST: u32 = 300;
const MOST_KEPT: usize = 20_000_000;

const UNITLESS: [&str; 16] = ["opacity", "z-index", "font-weight", "line-height", "flex", "flex-grow", "flex-shrink", "order", "zoom", "scale", "fill-opacity", "stroke-opacity", "stroke-width", "stroke-dashoffset", "stroke-dasharray", "aspect-ratio"];

const PAINT: [&str; 22] = ["stroke", "strokeWidth", "strokeDasharray", "strokeDashoffset", "strokeLinecap", "strokeLinejoin", "strokeOpacity", "strokeMiterlimit", "fillOpacity", "fillRule", "clipPath", "clipRule", "stopColor", "stopOpacity", "fontFamily", "fontSize", "fontWeight", "fontStyle", "textAnchor", "dominantBaseline", "letterSpacing", "pointerEvents"];

fn kebab(name: &str) -> String {
    if name.starts_with("--") {
        return name.into();
    }
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    for vendor in ["webkit-", "moz-", "ms-"] {
        if let Some(rest) = out.trim_start_matches('-').strip_prefix(vendor) {
            return if rest.starts_with("background-clip") || rest.starts_with("text-") { format!("-{vendor}{rest}") } else { rest.to_string() };
        }
    }
    out
}

fn length(name: &str, v: &V) -> String {
    match v {
        V::Num(n) if UNITLESS.contains(&name) || name.starts_with("--") => eval::shown(*n),
        V::Num(n) => format!("{}px", eval::shown(*n)),
        v => v.string(),
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn attribute(s: &str) -> String {
    escape(s).replace('"', "&quot;")
}

fn prop(e: &Element, name: &str) -> V {
    e.props.iter().rev().find(|p| &*p.0 == name).map_or(V::Undef, |p| p.1.clone())
}

fn number(e: &Element, name: &str, other: f64) -> f64 {
    let v = prop(e, name);
    if matches!(v, V::Num(_)) { v.number() } else { other }
}

impl Reader<'_> {
    fn lose(&mut self, place: &str, why: &str) {
        let (place, why) = match why.split_once(' ') {
            Some((at, rest)) if at.rsplit_once(':').is_some_and(|x| x.1.parse::<u32>().is_ok()) => (at.to_string(), rest.to_string()),
            _ => (place.to_string(), why.to_string()),
        };
        let places = self.lost.entry(why).or_default();
        if places.len() < 500 && !places.contains(&place) {
            places.push(place);
        }
    }

    fn checked(&mut self, place: &str, v: V) -> Option<V> {
        match v {
            V::Lost(r) => {
                self.lose(place, &r);
                None
            }
            v => Some(v),
        }
    }

    fn render(&mut self, v: &V, p: Place, out: &mut Vec<Dom>) {
        match v {
            V::Str(_) | V::Num(_) => {
                let t = v.string();
                if !t.is_empty() {
                    out.push(Dom { key: p.path.to_string(), text: Some(t), ..Dom::default() });
                }
            }
            V::Arr(all) => {
                for (i, x) in all.iter().enumerate() {
                    let key = match x {
                        V::El(e) => {
                            let k = prop(e, "key");
                            if matches!(k, V::Undef) { i.to_string() } else { format!("k{}", k.string()) }
                        }
                        _ => i.to_string(),
                    };
                    let path = format!("{}.{key}", p.path);
                    self.deep += 1;
                    if self.deep < DEEPEST {
                        self.render(x, Place { path: &path, ..p }, out);
                    } else {
                        self.lose(p.line, "lists nested more than 300 deep are left out");
                    }
                    self.deep -= 1;
                }
            }
            V::Lost(r) => self.lose(if p.line.is_empty() { p.path } else { p.line }, r),
            V::El(e) => {
                self.deep += 1;
                if self.deep < DEEPEST {
                    self.element(e, p, out);
                } else {
                    self.lose(&e.place, "components that contain themselves are not read");
                }
                self.deep -= 1;
            }
            _ => {}
        }
    }

    fn element(&mut self, e: &Element, p: Place, out: &mut Vec<Dom>) {
        let p = Place { line: &e.place, ..p };
        self.made += 1;
        if self.made > MOST_MADE {
            self.lose(&e.place, "more than 50,000 elements in one frame: the rest is left out");
            return;
        }
        self.run.clock.set(p.at);
        let children = prop(e, "children");
        match &e.tag {
            V::Str(tag) => {
                let path = format!("{}/{tag}", p.path);
                let mut d = self.dom(e, tag, &path);
                let inner = Place { path: &path, ..p };
                match &children {
                    V::Arr(_) => self.render(&children, inner, &mut d.kids),
                    one => {
                        let path = format!("{path}.0");
                        self.render(one, Place { path: &path, ..p }, &mut d.kids);
                    }
                }
                d.kids = joined(std::mem::take(&mut d.kids));
                out.push(d);
            }
            V::Fun(..) => {
                let props = V::Obj(Rc::new(e.props.clone()));
                let made = self.run.call(&e.tag, vec![props]);
                let path = format!("{}/{}", p.path, e.place.rsplit(':').next().unwrap_or(""));
                match made {
                    V::Lost(r) => self.lose(&e.place, &r),
                    made => self.render(&made, Place { path: &path, ..p }, out),
                }
            }
            V::Lib(name) => {
                let name = name.to_string();
                self.builtin(e, &name, p, out);
            }
            V::Lost(r) => {
                let r = r.to_string();
                self.lose(&e.place, &r);
                let path = format!("{}/x", p.path);
                self.render(&children, Place { path: &path, ..p }, out);
            }
            _ => self.lose(&e.place, "an element that is not a component"),
        }
    }

    fn fill(&mut self, e: Option<&Element>, path: String, style: Vec<(String, String)>) -> Dom {
        let mut d = match e {
            Some(e) => self.dom(e, "div", &path),
            None => Dom { key: path, tag: "div".into(), ..Dom::default() },
        };
        let base = [("position", "absolute"), ("top", "0px"), ("left", "0px"), ("right", "0px"), ("bottom", "0px"), ("width", "100%"), ("height", "100%"), ("display", "flex"), ("flex-direction", "column")];
        let mut all: Vec<(String, String)> = base.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect();
        for (k, v) in d.style.drain(..).chain(style) {
            match all.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1 = v,
                None => all.push((k, v)),
            }
        }
        d.style = all;
        d
    }

    fn sequence(&mut self, e: &Element, from: f64, long: f64, children: &V, p: Place, extra: Vec<(String, String)>, out: &mut Vec<Dom>) {
        let local = p.at.frame - from;
        if local < 0.0 || local >= long {
            return;
        }
        let at = Clock { frame: local, long: if long.is_finite() { long } else { p.at.long - from }, ..p.at };
        let path = format!("{}/s{}", p.path, e.place.rsplit(':').next().unwrap_or(""));
        let inner = Place { at, path: &path, ..p };
        if prop(e, "layout").string() == "none" {
            self.render(children, inner, out);
        } else {
            let mut d = self.fill(Some(e), path.clone(), extra);
            self.render(children, inner, &mut d.kids);
            out.push(d);
        }
    }

    fn flat(v: &V, out: &mut Vec<Rc<Element>>) {
        match v {
            V::Arr(a) => a.iter().for_each(|x| Self::flat(x, out)),
            V::El(e) if matches!(&e.tag, V::Lib(n) if &**n == "Fragment" || &**n == "React.Fragment") => Self::flat(&prop(e, "children"), out),
            V::El(e) => out.push(e.clone()),
            _ => {}
        }
    }

    fn series(&mut self, e: &Element, p: Place, out: &mut Vec<Dom>) {
        let mut all = vec![];
        Self::flat(&prop(e, "children"), &mut all);
        struct Part {
            e: Rc<Element>,
            from: f64,
            long: f64,
            enter: Option<(f64, String, String)>,
            leave: Option<(f64, String, String)>,
        }
        let mut parts: Vec<Part> = vec![];
        let mut at = 0.0;
        let mut coming: Option<(f64, String, String)> = None;
        for c in all {
            let name = match &c.tag {
                V::Lib(n) => n.to_string(),
                _ => String::new(),
            };
            if name.ends_with(".Transition") {
                let timing = prop(&c, "timing");
                let frames = get(&timing, "frames").number();
                let frames = if frames.is_finite() { frames } else { 0.0 };
                let show = prop(&c, "presentation");
                let (kind, way) = (get(&show, "kind").string(), get(&show, "direction").string());
                if !matches!(kind.as_str(), "fade" | "slide" | "undefined") {
                    self.lose(&c.place, &format!("the {kind} transition: shown as a fade"));
                }
                at -= frames;
                if let Some(last) = parts.last_mut() {
                    last.leave = Some((frames, kind.clone(), way.clone()));
                }
                coming = Some((frames, kind, way));
                continue;
            }
            if name.ends_with(".Overlay") {
                self.lose(&c.place, "a TransitionSeries.Overlay is left out");
                continue;
            }
            if !name.ends_with(".Sequence") {
                self.lose(&c.place, "only Sequence and Transition are read inside a series");
                continue;
            }
            let long = number(&c, "durationInFrames", f64::INFINITY);
            let from = at + number(&c, "offset", 0.0);
            at = from + long;
            parts.push(Part { e: c, from, long, enter: coming.take(), leave: None });
        }
        for (i, part) in parts.iter().enumerate() {
            let local = p.at.frame - part.from;
            let mut extra = vec![];
            let mut moved = String::new();
            let sides = |way: &str| match way {
                "from-right" => (1.0, 0.0),
                "from-top" => (0.0, -1.0),
                "from-bottom" => (0.0, 1.0),
                _ => (-1.0, 0.0),
            };
            if let Some((n, kind, way)) = &part.enter
                && local < *n
            {
                let done = ((local + 0.0) / n.max(1.0)).clamp(0.0, 1.0);
                if kind == "slide" {
                    let (x, y) = sides(way);
                    moved = format!("translate({}%, {}%)", eval::shown(x * (1.0 - done) * 100.0), eval::shown(y * (1.0 - done) * 100.0));
                } else {
                    extra.push(("opacity".to_string(), eval::shown(done)));
                }
            }
            if let Some((n, kind, way)) = &part.leave
                && local >= part.long - n
                && kind == "slide"
            {
                let done = ((local - (part.long - n)) / n.max(1.0)).clamp(0.0, 1.0);
                let (x, y) = sides(way);
                moved = format!("translate({}%, {}%)", eval::shown(-x * done * 100.0), eval::shown(-y * done * 100.0));
            }
            if parts.iter().any(|q| q.enter.as_ref().is_some_and(|t| t.1 == "slide")) {
                extra.push(("transform".to_string(), if moved.is_empty() { "translate(0%, 0%)".into() } else { moved }));
            }
            let path = format!("{}.{i}", p.path);
            let children = prop(&part.e, "children");
            self.sequence(&part.e, part.from, part.long, &children, Place { path: &path, ..p }, extra, out);
        }
    }

    fn source(&mut self, e: &Element) -> Option<String> {
        let v = prop(e, "src");
        let src = self.checked(&e.place, v)?.string();
        if src.starts_with("data:") {
            return Some(src);
        }
        if src.contains("://") {
            self.lose(&e.place, &format!("{src}: nothing is loaded from the web"));
            return None;
        }
        match self.home.take("", &src) {
            Some(rel) => Some(rel),
            None => {
                self.lose(&e.place, &format!("the file {src} is not in the project"));
                None
            }
        }
    }

    fn sound(&mut self, e: &Element, src: String, p: Place) {
        if prop(e, "muted").truthy() {
            return;
        }
        let volume = match prop(e, "volume") {
            V::Undef => 1.0,
            f @ V::Fun(..) => self.run.call(&f, vec![V::Num(p.at.frame)]).number(),
            v => v.number(),
        };
        let volume = if volume.is_finite() { (volume * 100.0).round() / 100.0 } else { 1.0 };
        let skip = number(e, "trimBefore", number(e, "startFrom", 0.0)) / p.at.fps;
        let speed = number(e, "playbackRate", 1.0);
        let key = format!("{}|{}|{src}", p.path, e.place);
        let heard = self.heard.entry(key).or_insert(Heard { src, from: p.frame, to: p.frame, skip: skip + p.at.frame / p.at.fps * speed, speed, volume: vec![] });
        heard.to = p.frame;
        if heard.volume.last().is_none_or(|v| v.1 != volume) {
            heard.volume.push((p.frame - heard.from, volume));
        }
    }

    fn builtin(&mut self, e: &Element, name: &str, p: Place, out: &mut Vec<Dom>) {
        let children = prop(e, "children");
        let short = name.strip_prefix("React.").unwrap_or(name);
        let line = e.place.rsplit(':').next().unwrap_or("");
        match short {
            "Fragment" | "StrictMode" | "Suspense" | "Folder" => {
                let path = format!("{}/f{line}", p.path);
                self.render(&children, Place { path: &path, ..p }, out);
            }
            "AbsoluteFill" => {
                let path = format!("{}/a{line}", p.path);
                let mut d = self.fill(Some(e), path.clone(), vec![]);
                self.render(&children, Place { path: &path, ..p }, &mut d.kids);
                out.push(d);
            }
            "Sequence" => self.sequence(e, number(e, "from", 0.0), number(e, "durationInFrames", f64::INFINITY), &children, p, vec![], out),
            "Series" | "TransitionSeries" => self.series(e, p, out),
            "Loop" => {
                let long = number(e, "durationInFrames", p.at.long).max(1.0);
                let times = number(e, "times", f64::INFINITY);
                if p.at.frame < long * times {
                    let path = format!("{}/l{line}", p.path);
                    let at = Clock { frame: p.at.frame.rem_euclid(long), long, ..p.at };
                    self.render(&children, Place { at, path: &path, ..p }, out);
                }
            }
            "Freeze" => {
                let at = Clock { frame: number(e, "frame", 0.0), ..p.at };
                let path = format!("{}/z{line}", p.path);
                self.render(&children, Place { at, path: &path, ..p }, out);
            }
            "Audio" | "Html5Audio" => {
                if let Some(src) = self.source(e) {
                    self.sound(e, src, p);
                }
            }
            "Img" | "Video" | "OffthreadVideo" | "Html5Video" => {
                let Some(src) = self.source(e) else { return };
                let path = format!("{}/m{line}", p.path);
                let tag = if short == "Img" { "img" } else { "video" };
                let mut d = self.dom(e, tag, &path);
                d.attrs.retain(|a| !["src", "volume", "muted", "playbackrate", "startfrom", "endat", "trimbefore", "trimafter", "transparent", "loop", "pauseWhenBuffering"].iter().any(|n| a.0.eq_ignore_ascii_case(n)));
                d.attrs.push(("src".into(), src));
                if tag == "video" {
                    let speed = number(e, "playbackRate", 1.0);
                    let skip = number(e, "trimBefore", number(e, "startFrom", 0.0)) / p.at.fps;
                    let begins = (p.frame as f64 - p.at.frame) / p.at.fps;
                    let (start, skip) = *self.videos.entry(format!("{path}|{}", p.path)).or_insert((begins.max(0.0), skip));
                    let volume = match prop(e, "volume") {
                        V::Undef => 1.0,
                        f @ V::Fun(..) => self.run.call(&f, vec![V::Num(p.at.frame)]).number(),
                        v => v.number(),
                    };
                    let volume = if prop(e, "muted").truthy() || !volume.is_finite() { 0.0 } else { volume };
                    d.attrs.push(("volume".into(), eval::shown(volume)));
                    d.attrs.push(("start".into(), format!("{}s", eval::shown(start))));
                    if skip > 0.0 {
                        d.attrs.push(("skip".into(), format!("{}s", eval::shown(skip))));
                    }
                    if speed != 1.0 {
                        d.attrs.push(("speed".into(), eval::shown(speed)));
                    }
                    if prop(e, "loop").truthy() {
                        d.attrs.push(("loop".into(), String::new()));
                    }
                }
                out.push(d);
            }
            _ => {
                let what = name.strip_prefix("module:").map_or(name, |_| "a module");
                self.lose(&e.place, &format!("<{what}> is not read"));
                let path = format!("{}/x{line}", p.path);
                self.render(&children, Place { path: &path, ..p }, out);
            }
        }
    }

    fn dom(&mut self, e: &Element, tag: &str, path: &str) -> Dom {
        let mut d = Dom { key: path.to_string(), tag: tag.to_string(), ..Dom::default() };
        for (name, v) in &e.props {
            let name = &**name;
            if matches!(name, "children" | "key" | "ref" | "from" | "durationInFrames" | "layout" | "name" | "premountFor" | "offset" | "showInTimeline") || name.starts_with("on") && name.chars().nth(2).is_some_and(char::is_uppercase) {
                continue;
            }
            if name == "style" {
                let Some(v) = self.checked(&e.place, v.clone()) else { continue };
                let V::Obj(all) = v else { continue };
                for (k, v) in all.iter() {
                    let k = kebab(k);
                    let Some(v) = self.checked(&e.place, v.clone()) else { continue };
                    if matches!(v, V::Undef | V::Null | V::Bool(_)) {
                        d.style.retain(|x| x.0 != k);
                        continue;
                    }
                    let mut value = length(&k, &v);
                    if k == "transform-style" {
                        self.lose(&e.place, "depth (preserve-3d) is left out: boxes are flat here");
                        continue;
                    }
                    if ["circle", "ellipse", "rect", "line", "path", "polygon", "polyline", "g", "text"].contains(&tag) && (k == "filter" || k == "box-shadow") {
                        self.lose(&e.place, &format!("{k} on a shape inside an <svg> is left out"));
                        continue;
                    }
                    if k == "transform" && value.contains("translateZ(") {
                        self.lose(&e.place, "depth (translateZ) is left out: boxes are flat here");
                        while let Some((a, b)) = value.split_once("translateZ(") {
                            value = format!("{a}{}", b.split_once(')').map_or("", |x| x.1));
                        }
                    }
                    if k == "transform" && value.contains("rotate") {
                        let flat = tilted(&value);
                        if flat != value {
                            self.lose(&e.place, "turns past 80 degrees (a card flip) stop at 80: boxes have one face here");
                            value = flat;
                        }
                    }
                    if k == "background-image" && value.contains("data:image/svg") {
                        self.lose(&e.place, "a background picture written as SVG inside the CSS is left out");
                        continue;
                    }
                    if value.contains("NaN") || value.contains("undefined") {
                        self.lose(&e.place, &format!("the value of {k} comes out as \"{}\"", value.chars().take(40).collect::<String>()));
                        continue;
                    }
                    if value.contains("url(") {
                        let home = &mut self.home;
                        value = value.replace('"', "'");
                        if let Some(inner) = value.split_once("url(").and_then(|x| x.1.split_once(')')).map(|x| x.0.trim_matches('\'').to_string())
                            && !inner.starts_with("data:")
                        {
                            home.take("", &inner);
                        }
                    }
                    match d.style.iter_mut().find(|x| x.0 == k) {
                        Some(x) => x.1 = value,
                        None => d.style.push((k, value)),
                    }
                }
                continue;
            }
            if name == "className" {
                self.classes += 1;
                d.attrs.push(("class".into(), v.string()));
                continue;
            }
            if name == "dangerouslySetInnerHTML" {
                self.lose(&e.place, "dangerouslySetInnerHTML is not read");
                continue;
            }
            if name == "filter" && ["circle", "ellipse", "rect", "line", "path", "polygon", "polyline", "g", "text"].contains(&tag) {
                self.lose(&e.place, "filter on a shape inside an <svg> is left out");
                continue;
            }
            let Some(v) = self.checked(&e.place, v.clone()) else { continue };
            if matches!(v, V::Undef | V::Null | V::Fun(..) | V::Obj(_) | V::Bool(false)) {
                continue;
            }
            let name = if PAINT.contains(&name) { kebab(name) } else if name == "xlinkHref" { "href".into() } else { name.to_string() };
            d.attrs.push((name, v.string()));
        }
        if tag == "svg" && !d.attrs.iter().any(|a| a.0 == "viewBox") {
            let clock = self.run.clock.get();
            let side = |name: &str, whole: f64| d.attrs.iter().chain(&d.style).find(|a| a.0 == name).and_then(|a| a.1.trim_end_matches("px").parse::<f64>().ok()).unwrap_or(whole);
            let view = format!("0 0 {} {}", eval::shown(side("width", clock.width)), eval::shown(side("height", clock.height)));
            d.attrs.push(("viewBox".into(), view));
        }
        d
    }
}

fn tilted(value: &str) -> String {
    let mut out = value.to_string();
    for name in ["rotateX(", "rotateY("] {
        let mut from = 0;
        while let Some(at) = out[from..].find(name).map(|k| from + k + name.len()) {
            let Some(end) = out[at..].find("deg)").map(|k| at + k) else { break };
            if let Ok(n) = out[at..end].trim().parse::<f64>()
                && n.abs() > 80.0
            {
                out.replace_range(at..end, &eval::shown(n.clamp(-80.0, 80.0)));
            }
            from = at;
        }
    }
    out
}

fn joined(all: Vec<Dom>) -> Vec<Dom> {
    let mut out: Vec<Dom> = vec![];
    for d in all {
        match (out.last_mut().and_then(|l| l.text.as_mut()), &d.text) {
            (Some(before), Some(next)) => before.push_str(next),
            _ => out.push(d),
        }
    }
    out
}

#[derive(Default)]
struct Track {
    tag: String,
    is_text: bool,
    kids: Vec<Track>,
    keys: Vec<String>,
    seen: Vec<usize>,
    values: BTreeMap<(u8, String), Vec<(usize, Option<String>)>>,
}

impl Track {
    fn note(&mut self, key: (u8, String), frame: usize, value: &str) {
        let first = self.seen.first() == Some(&frame);
        let all = self.values.entry(key).or_default();
        if all.is_empty() && !first {
            all.push((self.seen[0], None));
        }
        if all.last().is_none_or(|l| l.1.as_deref() != Some(value)) {
            all.push((frame, Some(value.to_string())));
        }
    }
}

#[cfg(test)]
thread_local!(static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

fn merge(into: &mut Vec<Track>, keys: &mut Vec<String>, all: Vec<Dom>, frame: usize, kept: &mut usize) {
    let mut after = 0;
    let mut used = std::collections::HashSet::new();
    for d in all {
        let mut key = format!("{}#{}", d.key, d.tag);
        let mut n = 1;
        while !used.insert(key.clone()) {
            n += 1;
            key = format!("{}#{}#{n}", d.key, d.tag);
        }
        let i = match keys.get(after).filter(|k| **k == key).map(|_| after).or_else(|| keys.iter().position(|k| {
            #[cfg(test)]
            LOOKED.set(LOOKED.get() + 1);
            *k == key
        })) {
            Some(i) => i,
            None => {
                let at = after.min(keys.len());
                keys.insert(at, key.clone());
                into.insert(at, Track { tag: d.tag.clone(), is_text: d.text.is_some(), ..Track::default() });
                at
            }
        };
        after = i + 1;
        let t = &mut into[i];
        t.seen.push(frame);
        let size: usize = d.attrs.iter().chain(&d.style).map(|x| x.1.len()).chain(d.text.iter().map(String::len)).sum();
        *kept += 1 + size / 64;
        for (k, v) in &d.attrs {
            t.note((1, k.clone()), frame, v);
        }
        for (k, v) in &d.style {
            t.note((0, k.clone()), frame, v);
        }
        if let Some(v) = &d.text {
            t.note((2, String::new()), frame, v);
        }
        let gone: Vec<(u8, String)> = t.values.keys().filter(|k| k.0 == 0 && !d.style.iter().any(|s| s.0 == k.1) || k.0 == 1 && !d.attrs.iter().any(|s| s.0 == k.1)).cloned().collect();
        for k in gone {
            let all = t.values.entry(k).or_default();
            if all.last().is_some_and(|l| l.1.is_some()) {
                all.push((frame, None));
            }
        }
        merge(&mut t.kids, &mut t.keys, d.kids, frame, kept);
    }
}

struct Writer {
    fps: f64,
    total: usize,
    ids: usize,
    moves: usize,
    css: String,
    rows: Vec<String>,
}

const LETTERING: [&str; 13] = ["color", "font", "font-size", "font-weight", "font-style", "font-family", "font-variant-numeric", "letter-spacing", "line-height", "text-decoration", "text-shadow", "text-transform", "vertical-align"];

fn lettering(t: &Track) -> bool {
    t.is_text || ["span", "strong", "em", "b", "i", "br"].contains(&t.tag.as_str()) && t.values.keys().all(|k| if k.0 == 0 { LETTERING.contains(&k.1.as_str()) } else { k.1 != "class" }) && t.kids.iter().all(lettering)
}

fn skeleton(s: &str) -> (String, Vec<f64>) {
    let (mut shape, mut numbers, mut word) = (String::new(), vec![], String::new());
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || c == '.' || c == '-' && word.is_empty() {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            match word.parse() {
                Ok(n) => {
                    numbers.push(n);
                    shape.push('#');
                }
                Err(_) => shape += &word,
            }
            word.clear();
        }
        shape.push(c);
    }
    (shape, numbers)
}

fn frames_of(all: &[(usize, Option<String>)], from: usize, to: usize) -> Vec<(usize, String)> {
    let mut points: Vec<(usize, String)> = vec![];
    for (f, v) in all {
        let Some(v) = v else { continue };
        if let Some(last) = points.last().cloned()
            && *f > last.0 + 1
        {
            points.push((f - 1, last.1));
        }
        points.push((*f, v.clone()));
    }
    if let Some(last) = points.last().cloned()
        && last.0 < to
    {
        points.push((to, last.1));
    }
    if points.first().is_some_and(|p| p.0 > from) {
        points.insert(0, (from, points[0].1.clone()));
    }
    let mut out: Vec<(usize, String)> = vec![];
    for p in points {
        while out.len() >= 2 {
            let (a, b) = (&out[out.len() - 2], &out[out.len() - 1]);
            let ((sa, na), (sb, nb), (sc, nc)) = (skeleton(&a.1), skeleton(&b.1), skeleton(&p.1));
            let part = (b.0 - a.0) as f64 / (p.0 - a.0).max(1) as f64;
            if sa == sb && sb == sc && na.iter().zip(&nb).zip(&nc).all(|((a, b), c)| (a + (c - a) * part - b).abs() <= 0.002 + (c - a).abs() * 0.01) {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

impl Writer {
    fn node(&mut self, t: &Track, parent: &[usize], out: &mut String) {
        let (Some(&first), Some(&last)) = (t.seen.first(), t.seen.last()) else { return };
        let always = t.seen.len() == parent.len();
        if t.is_text {
            let all = t.values.get(&(2, String::new())).map_or(&[][..], Vec::as_slice);
            let now = all.first().and_then(|x| x.1.clone()).unwrap_or_default();
            if all.len() < 2 && always {
                *out += &escape(&now);
                return;
            }
            self.ids += 1;
            let id = format!("p{}", self.ids);
            *out += &format!("<span id=\"{id}\">{}</span>", escape(&now));
            if all.len() > 1 {
                let list: Vec<(usize, &String)> = all.iter().filter_map(|x| Some((x.0, x.1.as_ref()?))).collect();
                self.row(&id, "t", "", &list);
            }
            if !always {
                self.shows(&id, t, parent);
            }
            return;
        }
        let mut id = None;
        let mut fixed_style = String::new();
        let mut fixed_attrs = String::new();
        let mut moving = vec![];
        let mut anims = vec![];
        for ((kind, name), all) in &t.values {
            let start = all.first().and_then(|x| x.1.clone());
            let same = all.len() == 1 && all[0].0 == first;
            if let Some(v) = &start {
                if *kind == 0 {
                    fixed_style += &format!("{name}: {}; ", v.replace(';', "\\;"));
                } else {
                    fixed_attrs += &format!(" {name}=\"{}\"", attribute(v));
                }
            }
            if same {
                continue;
            }
            if *kind == 0 && matches!(name.as_str(), "opacity" | "transform") && all.iter().all(|x| x.1.is_some()) && start.is_some() {
                let points = frames_of(all, first, last);
                if points.len() <= 240 {
                    self.moves += 1;
                    let key = format!("m{}", self.moves);
                    let body: String = points.iter().map(|(f, v)| format!("{}% {{ {name}: {v} }} ", eval::shown(*f as f64 / self.total as f64 * 100.0))).collect();
                    self.css += &format!("@keyframes {key} {{ {body}}}\n");
                    anims.push(format!("{key} {}s linear both", eval::shown(self.total as f64 / self.fps)));
                    continue;
                }
            }
            moving.push((*kind, name.clone(), all.clone()));
        }
        if !anims.is_empty() {
            fixed_style += &format!("animation: {}; ", anims.join(", "));
        }
        if !moving.is_empty() || !always {
            self.ids += 1;
            id = Some(format!("p{}", self.ids));
        }
        if let Some(id) = &id {
            for (kind, name, all) in &moving {
                let list: Vec<(usize, String)> = all.iter().map(|x| (x.0, x.1.clone().unwrap_or_default())).collect();
                let list: Vec<(usize, &String)> = list.iter().map(|x| (x.0, &x.1)).collect();
                self.row(id, if *kind == 0 { "s" } else { "a" }, name, &list);
            }
            if !always {
                self.shows(id, t, parent);
            }
        }
        let inline = |k: &Track| k.is_text || ["span", "strong", "em", "b", "i", "code", "a"].contains(&k.tag.as_str());
        let boxed = |k: &Track| k.values.get(&(0, "display".to_string())).is_some_and(|v| v.iter().any(|x| x.1.as_deref() == Some("inline-block")));
        let words = match t.kids.as_slice() {
            [k] if k.is_text && k.seen.len() == t.seen.len() => k.values.get(&(2, String::new())).filter(|v| v.len() > 1),
            _ => None,
        };
        if words.is_some() && id.is_none() {
            self.ids += 1;
            id = Some(format!("p{}", self.ids));
        }
        let line = !t.values.contains_key(&(0, "display".to_string())) && t.kids.len() > 1 && t.kids.iter().any(|k| boxed(k) || !k.is_text && inline(k) && !k.kids.iter().all(lettering)) && t.kids.iter().all(|k| inline(k) || boxed(k));
        if line {
            fixed_style += "display: flex; flex-wrap: wrap; align-items: center; white-space: pre-wrap; ";
            if fixed_style.contains("text-align: center") {
                fixed_style += "justify-content: center; ";
            }
        }
        *out += &format!("<{}", t.tag);
        if let Some(id) = &id {
            *out += &format!(" id=\"{id}\"");
            fixed_attrs = fixed_attrs.replace(" id=", " data-id=");
        }
        *out += &fixed_attrs;
        if !fixed_style.is_empty() {
            *out += &format!(" style=\"{}\"", fixed_style.trim_end().trim_end_matches(';').replace('"', "'"));
        }
        *out += ">";
        if ["img", "br", "hr", "input"].contains(&t.tag.as_str()) {
            return;
        }
        match (words, &id) {
            (Some(all), Some(id)) => {
                *out += &escape(all.first().and_then(|x| x.1.as_deref()).unwrap_or(""));
                let list: Vec<(usize, &String)> = all.iter().filter_map(|x| Some((x.0, x.1.as_ref()?))).collect();
                self.row(id, "t", "", &list);
            }
            _ => {
                for k in &t.kids {
                    self.node(k, &t.seen, out);
                }
            }
        }
        *out += &format!("</{}>", t.tag);
    }

    fn row(&mut self, id: &str, kind: &str, name: &str, list: &[(usize, &String)]) {
        let row = serde_json::json!([id, kind, name, list]);
        self.rows.push(row.to_string().replace("</", "<\\/"));
    }

    fn shows(&mut self, id: &str, t: &Track, parent: &[usize]) {
        let mut list: Vec<(usize, String)> = vec![];
        let mut mine = t.seen.iter().peekable();
        for &f in parent {
            let here = mine.next_if_eq(&&f).is_some();
            let v = if here { "" } else { "1" };
            if list.last().is_none_or(|l| l.1 != v) {
                list.push((f, v.to_string()));
            }
        }
        let list: Vec<(usize, &String)> = list.iter().map(|x| (x.0, &x.1)).collect();
        self.row(id, "h", "", &list);
    }
}

const PLAYER: &str = r#"(() => {
const rows = ROWS;
const all = rows.map((r) => ({ e: document.getElementById(r[0]), r, now: -1 }));
eachFrame((t) => {
const frame = Math.round(t * FPS);
for (const x of all) {
const [, kind, name, list] = x.r;
let i = 0;
while (i + 1 < list.length && list[i + 1][0] <= frame) i++;
if (i === x.now || !x.e) continue;
x.now = i;
const v = list[i][1];
if (kind === "t") x.e.textContent = v;
else if (kind === "h") x.e.classList.toggle("pf-off", v === "1");
else if (kind === "a") v === "" ? x.e.removeAttribute(name) : x.e.setAttribute(name, v);
else x.e.style.setProperty(name, v);
}
});
})();"#;

fn places(all: &[String]) -> String {
    let more = if all.len() > 4 { format!(" and {} more places", all.len() - 4) } else { String::new() };
    format!("{}{more}:", all[..all.len().min(4)].join(", "))
}

fn inside(root: &Path, p: &Path) -> Option<PathBuf> {
    let real = p.canonicalize().ok()?;
    (real.is_file() && real.starts_with(root)).then_some(real)
}

fn resolve(root: &Path, from: &Path, name: &str) -> Option<PathBuf> {
    let base = if let Some(r) = name.strip_prefix("@/") { root.join("src").join(r) } else if name.starts_with('.') { from.parent()?.join(name) } else { return None };
    let text = base.to_string_lossy().into_owned();
    ["", ".tsx", ".ts", ".jsx", ".js", ".json", "/index.tsx", "/index.ts", "/index.jsx", "/index.js"].iter().find_map(|end| inside(root, Path::new(&format!("{text}{end}"))))
}

struct Loaded {
    files: Vec<File>,
    at: HashMap<PathBuf, usize>,
    css: Vec<PathBuf>,
    bad: Vec<String>,
    root: PathBuf,
}

impl Loaded {
    fn add(&mut self, path: &Path) -> Option<usize> {
        if let Some(k) = self.at.get(path) {
            return Some(*k);
        }
        if self.files.len() > 300 {
            return None;
        }
        let name = path.strip_prefix(&self.root).unwrap_or(path).to_string_lossy().replace('\\', "/");
        let src = std::fs::read_to_string(path).ok().filter(|s| s.len() < 2_000_000)?;
        let module = match tsx::parse(&src) {
            Ok(m) => m,
            Err(e) => {
                self.bad.push(format!("{name}: this file can't be read ({e})"));
                tsx::Module::default()
            }
        };
        let imports: Vec<String> = module.imports.iter().map(|i| i.2.clone()).collect();
        let k = self.files.len();
        self.files.push(File::new(name, module));
        self.at.insert(path.to_path_buf(), k);
        for from in imports {
            let Some(found) = resolve(&self.root, path, &from) else {
                if from.starts_with('.') && from.ends_with(".css") {
                    continue;
                }
                if from.starts_with('.') || from.starts_with("@/") {
                    self.bad.push(format!("{}: the imported file {from} is not in the project", self.files[k].name));
                }
                continue;
            };
            let ext = found.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let link = match ext.as_str() {
                "tsx" | "ts" | "jsx" | "js" | "mjs" => self.add(&found).map(Link::File),
                "json" => std::fs::read_to_string(&found).ok().and_then(|t| serde_json::from_str(&t).ok()).map(|v| Link::Value(json(&v))),
                "css" => {
                    self.css.push(found.clone());
                    None
                }
                _ => Some(Link::Value(text(found.strip_prefix(&self.root).unwrap_or(&found).to_string_lossy().replace('\\', "/")))),
            };
            if let Some(link) = link {
                self.files[k].links.insert(from, link);
            }
        }
        Some(k)
    }
}

fn json(v: &serde_json::Value) -> V {
    use serde_json::Value as J;
    match v {
        J::Null => V::Null,
        J::Bool(b) => V::Bool(*b),
        J::Number(n) => V::Num(n.as_f64().unwrap_or(0.0)),
        J::String(s) => text(s),
        J::Array(a) => V::Arr(Rc::new(a.iter().map(json).collect())),
        J::Object(o) => V::Obj(Rc::new(o.iter().map(|(k, v)| (Rc::from(k.as_str()), json(v))).collect())),
    }
}

fn sources(dir: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<_> = all.flatten().collect();
    all.sort_by_key(|e| e.file_name());
    for e in all.into_iter().take(500) {
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() && deep < 5 && !["node_modules", ".git", "public", "out", "build", "dist"].contains(&name.as_str()) {
            sources(&path, deep + 1, out);
        } else if kind.is_file() && ["tsx", "jsx"].iter().any(|x| path.extension().is_some_and(|e| e == *x)) && out.len() < 400 {
            out.push(path);
        }
    }
}

pub fn project(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("package.json")).is_ok_and(|t| t.contains("\"remotion\""))
}

fn compositions(run: &Run, v: &V, out: &mut Vec<Rc<Element>>, deep: u32) {
    if deep > 30 {
        return;
    }
    match v {
        V::Arr(a) => a.iter().for_each(|x| compositions(run, x, out, deep + 1)),
        V::El(e) => match &e.tag {
            V::Lib(n) if &**n == "Composition" => out.push(e.clone()),
            V::Fun(..) => compositions(run, &run.call(&e.tag, vec![V::Obj(Rc::new(e.props.clone()))]), out, deep + 1),
            _ => compositions(run, &prop(e, "children"), out, deep + 1),
        },
        _ => {}
    }
}

pub fn start(file: &Path, to: &Path) -> Result<String, String> {
    let single = file.is_file();
    let mut dir = if single { file.parent().filter(|d| !d.as_os_str().is_empty()).map_or(PathBuf::from("."), Path::to_path_buf) } else { file.to_path_buf() };
    if single && let Some(up) = dir.canonicalize().ok().and_then(|d| d.ancestors().take(4).find(|a| a.join("package.json").is_file()).map(Path::to_path_buf)) {
        dir = up;
    }
    let root = dir.canonicalize().map_err(|e| format!("can't open {}: {e}", dir.display()))?;
    let entries = if single {
        vec![file.canonicalize().map_err(|e| format!("can't read {}: {e}", file.display()))?]
    } else {
        let mut all = vec![];
        sources(&root, 0, &mut all);
        all.retain(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains("<Composition")));
        all
    };
    if entries.is_empty() {
        return Err(format!("{} has no <Composition> in its .tsx files. Give the file with the video's component", file.display()));
    }
    let mut loaded = Loaded { files: vec![], at: HashMap::new(), css: vec![], bad: vec![], root: root.clone() };
    let roots: Vec<usize> = entries.iter().filter_map(|p| loaded.add(p)).collect();
    let run = Run::new(std::mem::take(&mut loaded.files));
    let mut found = vec![];
    for &k in &roots {
        let names: Vec<String> = run.files[k].module.values.iter().map(|x| x.0.clone()).collect();
        for name in names.iter().filter(|n| n.starts_with(|c: char| c.is_ascii_uppercase()) || *n == "default") {
            if let Some(v @ V::Fun(..)) = run.global(k, name) {
                let before = found.len();
                let made = run.call(&v, vec![V::Obj(Rc::new(vec![]))]);
                compositions(&run, &made, &mut found, 0);
                if found.len() > before {
                    break;
                }
            }
        }
    }
    let mut report = Report::default();
    let (mut w, mut h, mut fps, mut total) = (1920.0, 1080.0, 30.0, 150.0);
    let (video, title, others) = if let Some(c) = found.first() {
        for (name, into) in [("width", &mut w), ("height", &mut h), ("fps", &mut fps), ("durationInFrames", &mut total)] {
            match prop(c, name) {
                V::Num(n) if n > 0.0 => *into = n,
                v => {
                    let why = if let V::Lost(r) = v { r.to_string() } else { "it is not a number in the code".into() };
                    report.lose(format!("{} {name}: {why}. {into} is used", c.place));
                }
            }
        }
        let mut props = vec![];
        if let V::Obj(o) = prop(c, "defaultProps") {
            props = (*o).clone();
        }
        let component = match prop(c, "component") {
            V::Undef => prop(c, "lazyComponent"),
            v => v,
        };
        let video = V::El(Rc::new(Element { tag: component, props, place: c.place.clone() }));
        if !matches!(prop(c, "calculateMetadata"), V::Undef) {
            report.lose(format!("{} calculateMetadata is not run: the numbers written on the <Composition> are used", c.place));
        }
        (video, prop(c, "id").string(), found.iter().skip(1).map(|c| prop(c, "id").string()).collect::<Vec<_>>())
    } else {
        let k = roots[0];
        let name = run.export(k, "default", 0).map(|v| ("default".to_string(), v)).or_else(|| {
            run.files[k].module.values.iter().rev().filter(|x| x.0.starts_with(|c: char| c.is_ascii_uppercase())).find_map(|x| run.global(k, &x.0).filter(|v| matches!(v, V::Fun(..))).map(|v| (x.0.clone(), v)))
        });
        let (name, v) = name.ok_or(format!("{} has no component and no <Composition>", file.display()))?;
        report.lose("no <Composition> says the size and length: 1920×1080, 30 fps, 150 frames are used. Change the scene's duration");
        (V::El(Rc::new(Element { tag: v, props: vec![], place: Rc::from(run.files[k].name.as_str()) })), name, vec![])
    };
    let even = |v: f64| ((v / 2.0).round() * 2.0).clamp(64.0, 4096.0);
    (w, h) = (even(w), even(h));
    let fps = fps.round().clamp(10.0, 120.0);
    let frames = total.round().clamp(1.0, 36_000.0) as usize;
    crate::film::room_for(to)?;
    let home = Home::new(&root, to);
    let mut reader = Reader { run: &run, home, heard: BTreeMap::new(), lost: BTreeMap::new(), videos: BTreeMap::new(), classes: 0, deep: 0, made: 0 };
    let mut tracks: Vec<Track> = vec![];
    let mut keys = vec![];
    let began = std::time::Instant::now();
    let (mut done, mut kept) = (0, 0);
    for f in 0..frames {
        let at = Clock { frame: f as f64, fps, width: w, height: h, long: frames as f64 };
        run.clock.set(at);
        run.next_frame();
        reader.made = 0;
        let mut all = vec![];
        reader.render(&video, Place { at, frame: f, path: "", line: "" }, &mut all);
        merge(&mut tracks, &mut keys, all, f, &mut kept);
        done = f + 1;
        if kept > MOST_KEPT {
            report.lose(format!("the film is too large to be read whole: only the first {done} of {frames} frames were read"));
            break;
        }
        if began.elapsed().as_secs() > 60 {
            report.lose(format!("reading took over 60 s, so only the first {done} of {frames} frames were read"));
            break;
        }
    }
    let frames = done;
    let every: Vec<usize> = (0..frames).collect();
    let mut writer = Writer { fps, total: frames, ids: 0, moves: 0, css: String::new(), rows: vec![] };
    let mut body = String::new();
    for t in &tracks {
        writer.node(t, &every, &mut body);
        body.push('\n');
    }
    if body.trim().is_empty() {
        let why = reader.lost.iter().next().map_or_else(|| "nothing is shown".into(), |x| format!("{} {}", places(x.1), x.0));
        return Err(format!("nothing of \"{title}\" can be read: {why}"));
    }
    let mut css = String::new();
    for f in &loaded.css {
        let Ok(t) = std::fs::read_to_string(f) else { continue };
        let name = f.strip_prefix(&root).unwrap_or(f).to_string_lossy().into_owned();
        if t.contains("tailwind") {
            report.lose(format!("{name}: Tailwind is not read"));
        } else {
            css += &t;
        }
    }
    if reader.classes > 0 {
        report.lose(format!("className styling on {} elements over all frames: only inline styles and plain CSS files are read", reader.classes));
    }
    let seconds = |f: usize| eval::shown(f as f64 / fps);
    let mut film = format!("<film width=\"{w}\" height=\"{h}\" fps=\"{fps}\">\n<style>\nfilm {{ background: #000000; color: #000000 }}\n{css}\n{}.pf-off {{ display: none !important }}\n</style>\n", writer.css);
    for s in reader.heard.values() {
        let src = &s.src;
        film += &format!("<audio src=\"{}\"", attribute(src));
        if s.from > 0 {
            film += &format!(" start=\"{}s\"", seconds(s.from));
        }
        if s.to + 1 < frames {
            film += &format!(" until=\"{}s\"", seconds(s.to + 1));
        }
        if s.skip > 0.001 {
            film += &format!(" skip=\"{}s\"", eval::shown(s.skip));
        }
        if s.volume.len() == 1 && s.volume[0].1 != 1.0 {
            film += &format!(" volume=\"{}\"", eval::shown(s.volume[0].1));
        } else if s.volume.len() > 1 {
            let step = s.volume.len().div_ceil(12);
            let mut points: Vec<String> = s.volume.iter().step_by(step).map(|(f, v)| format!("{} {}s", eval::shown(*v), seconds(*f))).collect();
            if let Some(last) = s.volume.last().filter(|_| (s.volume.len() - 1) % step != 0) {
                points.push(format!("{} {}s", eval::shown(last.1), seconds(last.0)));
            }
            film += &format!(" volume=\"{}\"", points.join(", "));
        }
        if s.speed != 1.0 {
            report.lose(format!("{src}: played at its own speed, not {}", eval::shown(s.speed)));
        }
        film += "/>\n";
    }
    film += &format!("<scene duration=\"{}s\" style=\"padding: 0px\">\n{body}", seconds(frames));
    if !writer.rows.is_empty() {
        film += &format!("<script>\n{}\n</script>\n", PLAYER.replace("FPS", &eval::shown(fps)).replace("ROWS", &format!("[\n{}\n]", writer.rows.join(",\n"))));
    }
    film += "</scene>\n</film>\n";
    let sounds = reader.heard.len();
    let lost = std::mem::take(&mut reader.lost);
    let n = reader.home.copy(&mut report)?;
    for b in &loaded.bad {
        report.lose(b.clone());
    }
    for (why, at) in &lost {
        report.lose(format!("{} {why}", places(at)));
    }
    for note in run.notes.borrow().iter() {
        report.lose(note.clone());
    }
    let (film, left) = super::cure(film, to, &mut report);
    std::fs::write(to, &film).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    let mut out = format!("Wrote {} from the Remotion composition \"{title}\": {w}×{h}, {} s ({frames} frames at {fps} fps). A first draft: what the code showed in each frame, {} moving values as keyframes or a table, {sounds} sound{}.\n", to.display(), seconds(frames), writer.moves + writer.rows.len(), if sounds == 1 { "" } else { "s" });
    if !others.is_empty() {
        out += &format!("Other compositions there: {}.\n", others.join(", "));
    }
    if n > 0 {
        out += &format!("{n} file{} copied beside the film.\n", if n == 1 { "" } else { "s" });
    }
    out += &report.said(25);
    if let Some(e) = left {
        out += &format!("The film can't be used yet: {e}\n");
    }
    out += &format!("Next: postyframes check {0}, then postyframes sheet {0}", to.display());
    Ok(out + "\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_later_frame_finds_each_element_in_its_place_without_a_search() {
        let frame = || (0..2000).map(|i| super::Dom { key: i.to_string(), tag: "div".into(), ..Default::default() }).collect::<Vec<_>>();
        let (mut tracks, mut keys, mut kept) = (vec![], vec![], 0);
        super::merge(&mut tracks, &mut keys, frame(), 0, &mut kept);
        super::LOOKED.set(0);
        for f in 1..4 {
            super::merge(&mut tracks, &mut keys, frame(), f, &mut kept);
        }
        assert_eq!((tracks.len(), super::LOOKED.get()), (2000, 0));
    }
}
