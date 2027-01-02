use crate::parts::{attrs, tag_end};
use crate::people::{LOOKS, said, tone};

pub const OWN: [&str; 21] = ["id", "goes", "pos", "turn", "size", "lean", "head", "face", "look", "skin", "hair", "top", "legs", "shoes", "sleeves", "right-hand", "left-hand", "right-foot", "left-foot", "opacity", "avoid"];
const TIMES: [&str; 2] = ["from", "to"];
const FACES: [&str; 3] = ["smile", "calm", "wow"];
const SHOE: [f32; 3] = [0.095, 0.068, 0.165];
const TORSO: &str = "0 0.345, 0.07 0.352, 0.112 0.385, 0.127 0.44, 0.125 0.5, 0.122 0.57, 0.116 0.63, 0.095 0.675, 0.055 0.7, 0 0.708";

pub fn told() -> String {
    format!("<person pos=\"0 0 0\" right-hand=\"#cup\" face=\"wow\"/> in a <world> is a soft figure: pos is the ground between the feet, size the height, turn=\"0 180 0\" shows the back. right-hand, left-hand, right-foot and left-foot go where you say, a place in the world or on a thing (#cup 0 0.1 0), by formulas too, or from hold to hold with times (right-hand=\"#a, #b at 1s, #c at 2s\"; rest, #c at 2s hangs or swings until then), and the arms and legs bend by themselves. goes=\"#step-1, #step-2 at 1.7s, sit #bike at 4s\" lets the figure stand on things, step or jump from one to the next, walk to a place (2 0 0.5) and sit on a chair or a bicycle, feet on the pedals; at is when it leaves, and it looks where it goes. Before a place or a thing it can also do something with the whole body: dive #vase (leaps, its hands are there just before the end, and it lies), catch #vase (the same, but it leaves by itself so that the hands are there just before the thing lands, and keeps it in both hands from then on), fall 1 0 0 (from any height, lands on its back), lie 1 0 0, kneel 1 0 0 (kneel #car: beside it, both hands at work on it), hang #bar (by both hands), swing #bolt (on a rope of its present distance, like a pendulum; draw the rope: <mesh shape=\"strand\" path=\"#bolt, #ana-body 0 0 0.2\" size=\"0.03\"/>); the next place gets it up again. lean=\"10 0 0\" bows the body, head=\"0 30 0\" turns the head. look: {}. face: {}, also in turn, face=\"smile, wow at 2s\"", LOOKS.join(", "), FACES.join(", "))
}

struct Make<'a> {
    fine: bool,
    size: f32,
    out: &'a mut String,
}

impl Make<'_> {
    fn part(&mut self, shape: &str, size: [f32; 3], at: [f32; 3], color: &str, more: &str) {
        let [a, b, c] = size.map(|v| v * self.size);
        let [x, y, z] = at.map(|v| v * self.size);
        *self.out += &format!("<mesh shape=\"{shape}\" size=\"{a:.4} {b:.4} {c:.4}\" pos=\"{x:.4} {y:.4} {z:.4}\" color=\"{color}\"{more}></mesh>");
    }

    fn hair(&mut self, look: &str, hair: &str) {
        let soft = " shine=\"0.25\" detail=\"96\"";
        match look {
            "curly" => for k in 0..34 {
                let (up, round) = (0.96 - 1.02 * (k as f32 + 0.5) / 34.0, k as f32 * 2.399_963);
                let wide = (1.0 - up * up).max(0.0).sqrt();
                let (x, z) = (round.cos() * wide, round.sin() * wide);
                if z > 0.35 && up < 0.62 {
                    continue;
                }
                self.part("sphere", [0.115; 3], [x * 0.15, 0.852 + up * 0.15, z * 0.148 - 0.012], hair, soft);
            },
            "hijab" => {
                self.part("sphere", [0.37, 0.375, 0.34], [0.0, 0.848, -0.042], hair, " shine=\"0.12\" detail=\"96\"");
                self.part("sphere", [0.27, 0.17, 0.235], [0.0, 0.69, 0.006], hair, " shine=\"0.12\"");
            }
            _ => {
                if self.fine {
                    self.fringe(hair, soft);
                } else {
                    self.part("sphere", [0.345, 0.33, 0.335], [0.0, 0.879, -0.036], hair, soft);
                }
                match look {
                    "long" => {
                        self.part("capsule", [0.3, 0.37, 0.15], [0.0, 0.745, -0.095], hair, soft);
                    }
                    "bun" => self.part("sphere", [0.15; 3], [0.0, 1.035, -0.05], hair, soft),
                    "beard" => self.part("sphere", [0.25, 0.15, 0.17], [0.0, 0.752, 0.068], hair, soft),
                    _ => {}
                }
            }
        }
    }

    fn fringe(&mut self, hair: &str, soft: &str) {
        self.part("sphere", [0.332, 0.318, 0.318], [0.0, 0.888, -0.034], hair, soft);
        self.part("sphere", [0.29, 0.21, 0.2], [0.0, 0.815, -0.062], hair, soft);
        for (round, up, wide, long, tilt) in [(-78.0f32, 20.0f32, 0.06, 0.1, 6.0), (-52.0, 42.0, 0.09, 0.085, 24.0), (-26.0, 47.0, 0.1, 0.09, 30.0), (2.0, 48.0, 0.1, 0.085, 26.0), (29.0, 50.0, 0.095, 0.075, 12.0), (55.0, 43.0, 0.085, 0.08, -18.0), (78.0, 20.0, 0.06, 0.1, -6.0)] {
            let ((s, c), (high, out)) = (round.to_radians().sin_cos(), up.to_radians().sin_cos());
            let at = [s * out * 0.15, 0.85 + high * 0.1525, c * out * 0.1425];
            self.part("sphere", [wide, long, 0.042], at, hair, &format!("{soft} turn=\"{:.1} {round} {tilt}\"", -up * 0.9));
        }
    }

    fn skin_at(&self, x: f32, y: f32) -> f32 {
        0.1425 * (1.0 - (x / 0.15).powi(2) - ((y - 0.85) / 0.1525).powi(2)).max(0.0).sqrt()
    }

    fn face(&mut self, face: &str, beard: bool) -> Result<(), String> {
        let blink = "scale=\"1 {abs(sin(t*0.83 + 0.7)) < 0.05 ? 0.12 : 1} 1\"";
        let fine = self.fine;
        for x in [-0.052, 0.052].into_iter().filter(|_| fine) {
            let z = self.skin_at(x, 0.84);
            self.part("sphere", [0.032, 0.047, 0.01], [x, 0.84, z], "#1d1a20", &format!(" shine=\"0.15\" turn=\"0 {:.1} 0\" {blink}", x * 400.0));
            self.part("sphere", [0.009, 0.009, 0.004], [x - 0.005, 0.85, z + 0.0045], "#ffffff", &format!(" shine=\"0\" {}", blink.replace("0.12", "0.01")));
        }
        for x in [-0.052, 0.052].into_iter().filter(|_| !fine) {
            self.part("sphere", [0.031, 0.046, 0.018], [x, 0.84, 0.1385], "#1d1a20", &format!(" shine=\"0.9\" {blink}"));
        }
        let steps = said(face)?;
        for (i, s) in steps.iter().enumerate() {
            if !FACES.contains(&s.name) || !s.rest.is_empty() {
                return Err(format!("face=\"{}\" is not known. There are: {}, also in turn: face=\"smile, wow at 2s\"", s.deed, FACES.join(", ")));
            }
            let time = |s: &crate::people::Said| s.late.map(|w| crate::style::seconds(w).map_err(|m| format!("face=\"{}\": {m}", s.deed))).transpose();
            let (from, to) = (time(s)?, steps.get(i + 1).map(time).transpose()?.flatten());
            if i > 0 && from.is_none() {
                return Err(format!("face=\"{}\" needs its time, like {} at 2s: only the first face is there from the start", s.deed, s.name));
            }
            let when = from.map_or(String::new(), |t| format!(" from=\"{t}s\"")) + &to.map_or(String::new(), |t| format!(" to=\"{t}s\""));
            let (ink, z) = if beard { ("#f4ece6", 0.153) } else { ("#7a2a2a", if self.fine { self.skin_at(0.0, 0.772) + 0.002 } else { 0.1385 }) };
            match s.name {
                "smile" => {
                    let at = |x: f32, y: f32| format!("{:.4} {:.4} {:.4}", x * self.size, y * self.size, if self.fine && !beard { self.skin_at(x, y) + 0.001 } else { z - x * x * 4.0 } * self.size);
                    *self.out += &format!("<mesh shape=\"pipe\" path=\"{}, {}, {}, {}, {}\" tube=\"{:.4}\" color=\"{ink}\"{when}></mesh>", at(-0.04, 0.787), at(-0.022, 0.773), at(0.0, 0.768), at(0.022, 0.773), at(0.04, 0.787), 0.0052 * self.size);
                }
                "wow" => self.part("sphere", [0.05, 0.066, 0.02], [0.0, 0.768, z - 0.007], ink, &when),
                _ => self.part("capsule", [0.011, 0.062, 0.011], [0.0, 0.772, z - 0.002], ink, &format!(" turn=\"0 0 90\"{when}")),
            }
        }
        Ok(())
    }
}

fn made(own: &std::collections::HashMap<&str, &str>, n: usize) -> Result<String, String> {
    let given = |k: &str| own.get(k).map(|v| v.trim());
    if let Some(k) = own.keys().filter(|k| !OWN.contains(k) && !TIMES.contains(k) && **k != "class").min() {
        return Err(match *k {
            "x" | "y" => format!("{k}= belongs to the drawn person in an <svg>. In a <world> write pos=\"0 0 0\""),
            "does" => "does= belongs to the drawn person in an <svg>. In a <world> say where they stand: goes=\"-2 0 0, 2 0 0 at 1s\", and where the hands go: right-hand=\"0.8 {1.4 + 0.3*sin(t*6)} 0.3\" waves, and a figure that walks is <thing name=\"character-female-c\" path=\"-2 0 0, 2 0 0\" time=\"3s\" does=\"walk\"/>".to_string(),
            "path" => "a <person> steps from place to place with goes=\"-2 0 0, 2 0 0 at 0.5s, #step at 3s\" instead of path. Or use <thing name=\"character-female-c\" path=\"-2 0 0, 2 0 0\" time=\"3s\" does=\"walk\"/>".to_string(),
            k => crate::known::unknown("it", k, &OWN).replacen("it has", "has", 1),
        });
    }
    let size = given("size").unwrap_or("1.75");
    let tall = size.parse::<f32>().ok().filter(|v| *v > 0.0).ok_or(format!("size=\"{size}\" is the height of the figure in units, like size=\"1.75\". To grow or shrink it put it in a <group scale=\"{{…}}\">"))?;
    let hex = |k: &str, usual: &str| {
        let v = given(k).unwrap_or(usual);
        let c = if k == "skin" { tone(v) } else { crate::style::color(v).map_err(|m| format!("{k}: {m}")) }?.to_rgba8();
        Ok::<_, String>(format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b))
    };
    let look = given("look").unwrap_or("short");
    if !LOOKS.contains(&look) {
        return Err(format!("look=\"{look}\" is not known. There are: {}", LOOKS.join(", ")));
    }
    let (skin, hair, top, legs, shoes) = (hex("skin", "3")?, hex("hair", "#2f2622")?, hex("top", "#e4572e")?, hex("legs", "#33384a")?, hex("shoes", "#f4f1ea")?);
    let bare = match given("sleeves") {
        None | Some("long") => false,
        Some("short") => true,
        Some(v) => return Err(format!("sleeves=\"{v}\": write short or long")),
    };
    let id = given("id").filter(|v| !v.is_empty()).map_or(format!("person-{n}"), str::to_string);
    let text = |k: &str, usual: &str| given(k).unwrap_or(usual).replace('"', "&quot;");
    let mut out = String::new();
    let goes = given("goes").map_or(String::new(), |v| {
        let own: Vec<&str> = ["turn", "lean", "head", "right-hand", "left-hand"].into_iter().filter(|k| given(k).is_some_and(|v| !v.trim_start().starts_with("rest,"))).collect();
        format!(" data-goes=\"{}\" data-tall=\"{tall}\" data-own=\"{}\"", v.replace('"', "&quot;"), own.join(" "))
    });
    if let Some(k) = ["pos", "right-foot", "left-foot"].into_iter().find(|k| given("goes").is_some() && given(k).is_some()) {
        return Err(format!("goes= says where the feet stand, so {k}= does nothing. Take {k} away, or goes"));
    }
    let outer: String = ["opacity", "avoid", "from", "to"].iter().filter_map(|k| given(k).map(|v| format!(" {k}=\"{}\"", v.replace('"', "&quot;")))).collect();
    out += &format!("<group{outer}><group id=\"{id}\" pos=\"{}\" turn=\"{}\"{goes}>", text("pos", "0 0 0"), text("turn", "0 0 0"));
    let hip = 0.4 * tall;
    out += &format!("<group id=\"{id}-body\" pos=\"0 {hip:.4} 0\" turn=\"{}\"><group pos=\"0 {:.4} 0\">", text("lean", "0 0 0"), -hip);
    let mut m = Make { fine: !goes.is_empty(), size: tall, out: &mut out };
    *m.out += &format!("<mesh shape=\"lathe\" profile=\"{TORSO}\" size=\"{tall}\" scale=\"1 1 0.78\" color=\"{top}\" shine=\"0.12\"></mesh>");
    m.part("sphere", [0.235, 0.15, 0.185], [0.0, 0.395, 0.0], &legs, " shine=\"0.12\"");
    m.part("cylinder", [0.075, 0.08, 0.075], [0.0, 0.715, 0.0], &skin, "");
    let neck = 0.72 * tall;
    *m.out += &format!("<group id=\"{id}-head\" pos=\"0 {neck:.4} 0\" turn=\"{}\"><group pos=\"0 {:.4} 0\">", text("head", "0 0 0"), -neck);
    m.part("sphere", [0.3, 0.305, 0.285], [0.0, 0.85, 0.0], &skin, " detail=\"96\"");
    if look != "hijab" {
        for x in [-0.15, 0.15] {
            m.part("sphere", [0.035, 0.06, 0.045], [x, 0.84, 0.0], &skin, "");
        }
    }
    m.part("sphere", [0.032, 0.028, 0.03], [0.0, 0.812, 0.147], &skin, "");
    m.hair(look, &hair);
    m.face(given("face").unwrap_or("smile"), look == "beard")?;
    out += "</group></group></group></group>";
    out += "</group>";
    let at = |x: f32, y: f32, z: f32| format!("{:.4} {:.4} {:.4}", x * tall, y * tall, z * tall);
    for (side, x) in [("right", -1.0f32), ("left", 1.0)] {
        let hangs = format!("#{id}-body {}", at(0.185 * x, 0.37 - 0.4, 0.05));
        let hand = given(&format!("{side}-hand")).map_or(hangs.clone(), |h| h.trim_start().strip_prefix("rest,").map_or(h.to_string(), |then| format!("{hangs},{then}")));
        let sleeve = if bare { 0.42 } else { 0.9 };
        out += &format!("<mesh id=\"{id}-{side}-arm\" data-of=\"{id}\" shape=\"limb\" path=\"#{id}-body {}, {}\" long=\"{:.4}\" stretch size=\"{:.4} {:.4}\" end=\"{:.4}\" bend=\"{} -0.3 -0.75\" color=\"{top}\" tip=\"{skin} {sleeve}\" shine=\"0.12\"></mesh>", at(0.108 * x, 0.635 - 0.4, 0.0), hand.replace('"', "&quot;"), 0.34 * tall, 0.086 * tall, 0.064 * tall, 0.088 * tall, 0.6 * x);
        let foot = given(&format!("{side}-foot")).map_or(format!("#{id} {}", at(0.075 * x, 0.045, 0.0)), str::to_string);
        out += &format!("<mesh id=\"{id}-{side}-leg\" data-of=\"{id}\" shape=\"limb\" path=\"#{id}-body {}, {}\" long=\"{:.4}\" stretch size=\"{:.4} {:.4}\" end=\"{}\" bend=\"{} 0.35 1\" color=\"{legs}\" tip=\"{shoes} 0.94\" shine=\"0.12\"></mesh>", at(0.06 * x, -0.01, 0.0), foot.replace('"', "&quot;"), 0.375 * tall, 0.118 * tall, 0.085 * tall, SHOE.map(|v| format!("{:.4}", v * tall)).join(" "), 0.3 * x);
    }
    Ok(out + "</group>")
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>) -> String {
    let mut out = String::with_capacity(src.len() + 512);
    let (mut rest, mut n) = (src, 0);
    while let Some(i) = rest.find("<person") {
        let Some(end) = tag_end(&rest[i..]).map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let whole = !rest[i + 7..].starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>');
        if whole || out.matches("<world").count() <= out.matches("</world").count() || out.matches("<skin").count() > out.matches("</skin").count() {
            out.push_str(&rest[i..=end]);
            rest = &rest[end + 1..];
            continue;
        }
        n += 1;
        match made(&attrs(rest[i + 7..end].trim_end_matches('/')), n) {
            Ok(x) => out += &x,
            Err(m) => bad.push(("<person>".into(), m)),
        }
        rest = &rest[end + 1..];
        if let Some(c) = rest.find("</person>").filter(|c| rest[..*c].trim().is_empty()) {
            rest = &rest[c + 9..];
        }
    }
    out + rest
}
