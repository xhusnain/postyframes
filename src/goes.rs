use crate::people::said;

const HOW: &str = "goes=\"900\" is the x where it stops, goes=\"900 at 1s for 2s, 300 at 4s\" are two ways after each other";
const HOPS: [&str; 1] = ["rabbit"];

struct Way {
    to: f64,
    start: f64,
    end: f64,
    turns: f64,
}

pub struct Gait {
    ways: Vec<Way>,
    from: f64,
    size: f64,
    hops: bool,
}

fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn first(body: &str, key: &str) -> Option<f64> {
    body.split(&format!(" {key}=\"")).nth(1)?.split('"').next()?.parse().ok()
}

fn hip(body: &str) -> Option<(f64, f64)> {
    let d = body.split(" d=\"M").nth(1)?;
    let mut all = d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter(|v| !v.is_empty()).map(str::parse::<f64>);
    Some((all.next()?.ok()?, all.next()?.ok()?))
}

impl Gait {
    pub fn read(name: &str, goes: &str, x: &str, size: f64, body: &str) -> Result<Gait, String> {
        let wrong = |m: String| format!("<thing name=\"{name}\" goes=\"{goes}\">: {m}. {HOW}");
        let from: f64 = x.trim_end_matches("px").parse().map_err(|_| wrong("its x has to be a plain number, the place where it starts".into()))?;
        let legs = body.contains("- leg");
        let hops = HOPS.contains(&name);
        let (mut ways, mut free, mut spot): (Vec<Way>, f64, f64) = (vec![], 0.0, from);
        for s in said(goes).map_err(wrong)? {
            let to: f64 = s.name.trim_end_matches("px").parse().map_err(|_| wrong(format!("\"{}\" is no place", s.deed)))?;
            if !s.rest.is_empty() {
                return Err(wrong(format!("\"{}\" has more than one number, but it goes along the ground: only x", s.deed)));
            }
            let start = s.late.map(|w| crate::style::seconds(w).map_err(|_| wrong(format!("\"{w}\" is no time in seconds")))).transpose()?.unwrap_or(free);
            if start < free - 1e-6 {
                return Err(wrong(format!("\"{}\" starts at {}s, but the way before it ends at {}s", s.deed, num(start), num(free))));
            }
            let far = (to - spot).abs();
            if far < 1.0 {
                return Err(wrong(format!("\"{}\": it stands there already", s.deed)));
            }
            let pace = if legs { 0.9 } else if hops { 1.0 } else { 1.5 };
            let end = start + s.long.unwrap_or((far / (size * pace)).clamp(0.5, 8.0));
            let turns = (far / (size * if hops { 0.75 } else { 0.5 })).round().max(1.0);
            ways.push(Way { to, start, end, turns });
            (free, spot) = (end, to);
        }
        if ways.is_empty() {
            return Err(wrong("it says no place".into()));
        }
        Ok(Gait { ways, from, size, hops })
    }

    fn sum(&self, much: impl Fn(f64, &Way) -> f64) -> String {
        let mut spot = self.from;
        self.ways.iter().map(|w| {
            let part = format!("{}*ramp(t,{},{})", num(much(w.to - spot, w)), num(w.start), num(w.end));
            spot = w.to;
            part
        }).collect::<Vec<_>>().join(" + ")
    }

    pub fn place(&self, y: &str) -> String {
        let k = self.size / 100.0;
        let lift = if self.hops { format!("{{{} - {}*abs(sin(3.14159265*({})))}}", y.trim_matches(['{', '}']), num(self.size * 0.17), self.sum(|_, w| w.turns)) } else { y.to_string() };
        let mut face = String::new();
        let mut spot = self.from;
        let mut last = 0.0;
        for w in &self.ways {
            let side = (w.to - spot).signum();
            face = if face.is_empty() { num(side) } else if side == last { face } else { format!("(t < {} ? {face} : {})", num(w.start), num(side)) };
            (spot, last) = (w.to, side);
        }
        let wide = if face == "1" { num(k) } else { format!("{{{}*{face}}}", num(k)) };
        format!("translate({{{} + {}}} {lift}) scale({wide} {})", num(self.from), self.sum(|d, _| d), num(k))
    }

    pub fn part(&self, name: &str, body: &str, nth: usize) -> Option<String> {
        let k = self.size / 100.0;
        if name.starts_with("wheel") {
            let (x, y, r) = (first(body, "cx")?, first(body, "cy")?, first(body, "r")?);
            return Some(format!("rotate({{{}}} {} {})", self.sum(|d, _| d.abs() / (r * k) * 57.29578), num(x), num(y)));
        }
        let round = format!("6.2831853*({})", self.sum(|_, w| w.turns));
        if name.starts_with("leg") {
            let (x, y) = hip(body)?;
            return Some(format!("rotate({{{}*sin({round})}} {} {})", if nth.is_multiple_of(2) { "24" } else { "-24" }, num(x), num(y)));
        }
        Some(format!("translate(0 {{-1.6*abs(sin({round}))}})"))
    }
}

pub fn parted(body: &str, id: Option<&str>, gait: &Gait) -> String {
    let legged = body.contains("- leg");
    let mut nth = 0;
    body.split("\n- ").flat_map(|s| s.strip_prefix("- ").or(Some(s))).map(|part| {
        let Some((name, shapes)) = part.split_once('\n') else { return String::new() };
        let name = name.trim();
        if name.starts_with('<') {
            return part.replace('\n', "");
        }
        let moved = (legged || name.starts_with("wheel")).then(|| gait.part(name, shapes, nth)).flatten();
        nth += usize::from(name.starts_with("leg"));
        let inner = moved.map_or_else(|| shapes.replace('\n', ""), |m| format!("<g transform=\"{m}\">{}</g>", shapes.replace('\n', "")));
        format!("<g data-part=\"{name}\"{}>{inner}</g>", id.map_or(String::new(), |i| format!(" id=\"{i}-{name}\"")))
    }).collect()
}

pub fn told(body: &str) -> String {
    let steps = body.contains("- leg");
    if !steps && !body.contains("- wheel") {
        return String::new();
    }
    format!("\nIt goes by itself, {}: goes=\"900 at 1s for 2s, 300 at 4s\" (to x 900, then back to x 300; it faces its way; without `for` it takes its usual speed).", if steps { "with steps" } else { "with turning wheels" })
}
