#![allow(dead_code, unused_imports)]
mod alive;
mod artwork;
mod bare;
mod beat;
mod bodies;
mod bounce;
mod carried;
mod carry;
mod cause;
mod check;
mod lensed;
mod close;
mod card;
mod clear;
mod cloth;
mod clip;
mod cams;
mod caps;
mod css;
mod draw;
mod effects;
mod even;
mod expect;
mod face {
    #[derive(Clone, Copy)]
    pub struct Face {
        pub at: f64,
        pub x: f64,
        pub y: f64,
        pub w: f64,
        pub h: f64,
        pub sure: f64,
    }
    pub fn each(_: &std::path::Path, _: f64, _: f64) -> Vec<Face> {
        vec![]
    }

    pub fn main(_: &std::path::Path, _: f64, _: f64) -> Option<Face> {
        None
    }
}
mod figures;
mod film;
mod fonts;
mod flats;
mod flow;
mod format;
mod formula;
mod gauge;
mod guard;
#[cfg(not(target_arch = "wasm32"))]
mod h264;
#[cfg(target_arch = "wasm32")]
mod h264 {
    use std::path::{Path, PathBuf};
    pub struct Part;
    impl Part {
        pub fn new(_: &Path, _: usize, _: usize, _: f32, _: bool) -> Result<Self, String> {
            Err(String::new())
        }
        pub fn frame(&mut self, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
        pub fn finish(self, _: &Path) -> Result<(), String> {
            Ok(())
        }
    }
    pub fn ready() -> Option<PathBuf> {
        None
    }
    pub fn status() -> String {
        String::new()
    }
    pub fn mp4(_: usize, _: &dyn Fn(usize) -> Result<Vec<u8>, String>, _: (u32, u32, u32), _: &mut dyn std::io::Write) -> Result<(), String> {
        Err(String::new())
    }
}
mod icons;
mod lang;
#[cfg(not(target_arch = "wasm32"))]
mod listen;
#[cfg(target_arch = "wasm32")]
mod listen {
    pub fn languages() -> Vec<&'static str> {
        vec![]
    }

    pub fn knows(_: &str) -> bool {
        false
    }

    pub fn ready(_: Option<&str>) -> bool {
        false
    }

    pub fn missing(_: Option<&str>) -> u64 {
        0
    }

    pub fn fetch(_: Option<&str>) -> Result<(), String> {
        run(&[], false)
    }

    pub fn run(_: &[serde_json::Value], _: bool) -> Result<(), String> {
        Err("words are not heard inside a web page".into())
    }
}
mod lottie;
mod lull;
mod memo;
mod midway;
mod music;
mod skies;
mod mouth;
mod moves;
mod note;
mod around;
mod paint;
mod parts;
mod palm;
mod someone;
mod strew;
mod pen;
mod people;
mod recipe;
mod hands;
mod outline;
mod over;
mod physics;
mod matter;
mod proof;
mod render;
mod ride;
mod room;
mod subs;
mod using;
mod tidy;
mod reuse;
mod stretch;
mod thin;
mod tint;
mod sets;
mod spot;
mod marks;
mod judge;
mod sound;
mod mist;
mod cast;
mod steam;
mod vapor;
mod tags;
mod cues;
mod stuff;
mod foley;
mod spoken;
mod stray;
mod style;
mod lens;
mod light;
mod tell;
mod turns;
mod tree;
mod truth;
mod turn;
mod goes;
mod things;
mod drawn;
mod natural;
mod track;
mod pulse;
mod ramp;
mod desk;
mod onbeat;
mod ear;
mod travel;
mod trim;
mod zones;
mod scenery;
mod script;
mod vector;
mod video;
mod hdr;
mod voice;
mod model;
mod unpack;
mod objects;
mod known;
mod silent;
mod world;
mod rules;
mod kinds;
mod exact;
mod figure;
mod short;
mod calc;
mod sides;
mod sheet;

use std::cell::RefCell;

struct Open {
    film: film::Film,
    canvas: draw::Canvas,
    frame: Vec<u8>,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static KEPT: RefCell<(String, Vec<serde_json::Value>)> = const { RefCell::new((String::new(), Vec::new())) };
}

fn say(text: String) {
    TEXT.with_borrow_mut(|t| *t = text.into_bytes());
}

fn given(at: *const u8, len: usize) -> &'static [u8] {
    unsafe { std::slice::from_raw_parts(at, len) }
}

fn open() -> Result<(), String> {
    let (src, facts) = KEPT.with_borrow(|k| k.clone());
    film::GIVEN.with_borrow_mut(|g| {
        g.get_or_insert_default();
    });
    sound::TOLD.with_borrow_mut(|t| *t = Some(facts.into()));
    carried::anew();
    #[cfg(target_arch = "wasm32")]
    world::chip::shared::anew();
    let path = std::path::Path::new("film.html");
    let (film, bad) = film::read(&film::shaped(&src, path, None)?, path)?;
    let bad: Vec<String> = bad.iter().filter(|p| p.error).map(|p| format!("{} [{}] {}", p.code, p.place, p.text)).collect();
    if !bad.is_empty() {
        return Err(bad.join("\n"));
    }
    let canvas = draw::Canvas::new(&film);
    OPEN.with_borrow_mut(|o| *o = Some(Open { film, canvas, frame: vec![] }));
    Ok(())
}

fn about() -> String {
    let src = KEPT.with_borrow(|k| k.0.clone());
    let values: serde_json::Map<String, serde_json::Value> = film::changeable(&src).into_iter().map(|(k, v)| (k, v.into())).collect();
    OPEN.with_borrow(|o| o.as_ref().map_or(String::new(), |o| serde_json::json!({"width": o.film.w, "height": o.film.h, "fps": o.film.fps, "duration": o.film.dur, "clear": o.film.clear, "values": values}).to_string()))
}

fn told(done: Result<(), String>) -> i32 {
    let good = done.is_ok();
    say(done.map_or_else(|m| m, |()| about()));
    good as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_alloc(len: usize) -> *mut u8 {
    let mut room = Vec::<u8>::with_capacity(len.max(1));
    let at = room.as_mut_ptr();
    std::mem::forget(room);
    at
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_free(at: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(at, 0, len.max(1)) });
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_text() -> *const u8 {
    TEXT.with_borrow(|t| t.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_text_len() -> usize {
    TEXT.with_borrow(|t| t.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_load(at: *const u8, len: usize) -> i32 {
    KEPT.with_borrow_mut(|k| k.0 = String::from_utf8_lossy(given(at, len)).into_owned());
    told(open())
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_change(at: *const u8, len: usize) -> i32 {
    told(change(given(at, len)))
}

fn change(json: &[u8]) -> Result<(), String> {
    let new: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(json).map_err(|_| "the values come as an object: {\"headline\": \"Fresh bread\"}")?;
    let names = film::changeable(&KEPT.with_borrow(|k| k.0.clone()));
    let before = film::VALUES.read().map_err(|_| "values")?.clone();
    let mut now = before.clone();
    for (k, v) in new {
        if !names.iter().any(|n| n.0.eq_ignore_ascii_case(&k)) {
            let all = names.iter().map(|n| n.0.as_str()).collect::<Vec<_>>().join(", ");
            return Err(if all.is_empty() { format!("this film has no value to change. Write {{{{{k} | first text}}}} where it belongs and make the page again") } else { format!("this film has no value called \"{k}\". It has: {all}") });
        }
        now.retain(|n| !n.0.eq_ignore_ascii_case(&k));
        match v {
            serde_json::Value::Null => {}
            serde_json::Value::String(t) => now.push((k, t)),
            v => now.push((k, v.to_string())),
        }
    }
    *film::VALUES.write().map_err(|_| "values")? = now;
    let done = open();
    if done.is_err() {
        *film::VALUES.write().map_err(|_| "values")? = before;
        let _ = open();
    }
    done
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_file(name: *const u8, name_len: usize, at: *const u8, len: usize) {
    let name = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(name, name_len) }).into_owned();
    let data = unsafe { std::slice::from_raw_parts(at, len) }.to_vec();
    film::GIVEN.with_borrow_mut(|g| {
        g.get_or_insert_default().insert(name, data);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_facts(at: *const u8, len: usize) {
    KEPT.with_borrow_mut(|k| k.1 = serde_json::from_slice(given(at, len)).unwrap_or_default());
}

fn inside(o: &Open, t: f64) -> f64 {
    t.clamp(0.0, (o.film.dur - 0.001).max(0.0))
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_needs(t: f64, on: f64) {
    say(OPEN.with_borrow(|o| {
        o.as_ref().map_or("[[], []]".into(), |o| {
            let list = |t: f64| draw::needs(&o.film, inside(o, t)).into_iter().map(|(tag, i)| (format!("{tag:x}"), i)).collect::<Vec<_>>();
            serde_json::json!([list(t), list(on)]).to_string()
        })
    }));
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn pf_picture(name: *const u8, len: usize, i: usize, at: *const u8, size: usize, plan: *const u8, plans: usize) -> i32 {
    let name = String::from_utf8_lossy(given(name, len)).into_owned();
    let made = serde_json::from_slice(given(plan, plans)).ok().and_then(|v| carried::received(&name, i, given(at, size), &v));
    if made.is_none() {
        say(format!("picture {i} of the clip {name} can't be read"));
    }
    made.is_some() as i32
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn pf_chip(edge: usize, most: usize) {
    world::chip::here(edge, most);
    say(world::chip::shared::SOURCE.into());
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn pf_ahead(t: f64) -> i32 {
    let ask = OPEN.with_borrow(|o| o.as_ref().and_then(|o| draw::ahead(&o.film, inside(o, t))));
    let is = ask.is_some();
    say(ask.unwrap_or_default());
    is as i32
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn pf_drawn(at: *const u8, len: usize) {
    clip::answered(given(at, len).to_vec());
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_frame(t: f64) -> *const u8 {
    OPEN.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return std::ptr::null() };
        let t = inside(o, t);
        carried::keep(&draw::needs(&o.film, t));
        let px = o.canvas.average(&o.film, t, 1, 0.0);
        o.frame = if o.film.clear { render::straight(px) } else { render::over_grey(px) };
        o.frame.as_ptr()
    })
}

fn taken(o: &Open, n: usize, blur: bool) -> (f64, usize, f64) {
    let (fps, open) = (o.film.fps as f64, o.film.widest() / o.film.fps as f64);
    let t = o.film.turned(n as f64 / fps);
    let many = if blur { draw::samples(&draw::shot(&o.film, t), &draw::closing(&o.film, t, open)) } else { 1 };
    (n as f64 / fps, many, open)
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_times(n: usize, blur: i32) {
    say(OPEN.with_borrow(|o| {
        o.as_ref().map_or("[]".into(), |o| {
            let (t, many, open) = taken(o, n, blur != 0);
            serde_json::json!((0..many).map(|k| o.film.turned(t) + open * k as f64 / many as f64).collect::<Vec<_>>()).to_string()
        })
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_video(n: usize, blur: i32) -> *const u8 {
    OPEN.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return std::ptr::null() };
        let (t, many, open) = taken(o, n, blur != 0);
        carried::keep(&draw::needs(&o.film, t));
        let mut held = std::mem::take(&mut o.canvas.hold);
        let seen = o.canvas.picture(&o.film, t, many, open, &mut held);
        render::yuv_into(seen, o.film.w as usize, o.film.h as usize, &mut o.frame);
        o.canvas.hold = held;
        o.frame.as_ptr()
    })
}
