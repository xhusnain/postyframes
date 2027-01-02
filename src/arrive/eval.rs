use super::tsx::{E, Func, Jsx, Key, Module, Pat, S};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    rc::Rc,
};

pub type Obj = Vec<(Rc<str>, V)>;

#[derive(Clone)]
pub enum V {
    Num(f64),
    Str(Rc<str>),
    Bool(bool),
    Null,
    Undef,
    Arr(Rc<Vec<V>>),
    Obj(Rc<Obj>),
    Fun(Rc<Func>, Scope, usize),
    Lib(Rc<str>),
    Ease(Rc<Ease>),
    El(Rc<Element>),
    Lost(Rc<str>),
}

pub enum Ease {
    Named(String, f64),
    Bezier([f64; 4]),
    In(V),
    Out(V),
    InOut(V),
}

pub struct Element {
    pub tag: V,
    pub props: Obj,
    pub place: Rc<str>,
}

pub struct Vars {
    own: RefCell<HashMap<String, V>>,
    up: Option<Scope>,
}

pub type Scope = Rc<Vars>;

pub fn scope(up: Option<&Scope>) -> Scope {
    Rc::new(Vars { own: RefCell::default(), up: up.cloned() })
}

pub struct File {
    pub name: String,
    pub module: Module,
    pub links: HashMap<String, Link>,
    cache: RefCell<HashMap<String, V>>,
}

#[derive(Clone)]
pub enum Link {
    File(usize),
    Value(V),
}

impl File {
    pub fn new(name: String, module: Module) -> File {
        File { name, module, links: HashMap::new(), cache: RefCell::default() }
    }
}

#[derive(Clone, Copy)]
pub struct Clock {
    pub frame: f64,
    pub fps: f64,
    pub width: f64,
    pub height: f64,
    pub long: f64,
}

pub struct Run {
    pub files: Vec<File>,
    pub clock: Cell<Clock>,
    pub steps: Cell<u64>,
    deep: Cell<u32>,
    built: Cell<usize>,
    pub notes: RefCell<BTreeSet<String>>,
}

const MOST: u64 = 400_000_000;
const MOST_TEXT: usize = 2_000_000;
const MOST_LIST: usize = 200_000;
const MOST_BUILT: usize = 32_000_000;

fn much() -> V {
    V::Lost(Rc::from("the code builds too much to be read"))
}

pub fn text(s: impl AsRef<str>) -> V {
    V::Str(Rc::from(s.as_ref()))
}

pub fn lib(s: &str) -> V {
    V::Lib(Rc::from(s))
}

pub fn object(all: Vec<(&str, V)>) -> V {
    V::Obj(Rc::new(all.into_iter().map(|(k, v)| (Rc::from(k), v)).collect()))
}

pub fn get(o: &V, key: &str) -> V {
    match o {
        V::Obj(all) => all.iter().rev().find(|x| &*x.0 == key).map_or(V::Undef, |x| x.1.clone()),
        V::Lost(r) => V::Lost(r.clone()),
        _ => V::Undef,
    }
}

pub fn shown(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    let r = (n * 10000.0).round() / 10000.0;
    if r == 0.0 { "0".into() } else { format!("{r}") }
}

impl V {
    pub fn truthy(&self) -> bool {
        match self {
            V::Num(n) => *n != 0.0 && !n.is_nan(),
            V::Str(s) => !s.is_empty(),
            V::Bool(b) => *b,
            V::Null | V::Undef | V::Lost(_) => false,
            _ => true,
        }
    }

    pub fn number(&self) -> f64 {
        match self {
            V::Num(n) => *n,
            V::Str(s) => s.trim().parse().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
            V::Bool(b) => f64::from(u8::from(*b)),
            V::Null => 0.0,
            _ => f64::NAN,
        }
    }

    pub fn string(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out
    }

    fn write(&self, out: &mut String, deep: u32) {
        match self {
            V::Num(n) => out.push_str(&shown(*n)),
            V::Str(s) => out.push_str(s),
            V::Bool(b) => out.push_str(&b.to_string()),
            V::Null => out.push_str("null"),
            V::Arr(a) => {
                for (i, x) in a.iter().enumerate() {
                    if deep > 40 || out.len() > MOST_TEXT {
                        break;
                    }
                    if i > 0 {
                        out.push(',');
                    }
                    x.write(out, deep + 1);
                }
            }
            _ => out.push_str("undefined"),
        }
    }

    fn missing(&self) -> bool {
        matches!(self, V::Null | V::Undef)
    }
}

enum Flow {
    On,
    Out(V),
}

fn bezier(c: [f64; 4], x: f64) -> f64 {
    let at = |a: f64, b: f64, t: f64| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if at(c[0], c[2], mid) < x { lo = mid } else { hi = mid }
    }
    at(c[1], c[3], lo)
}

pub fn spring_at(seconds: f64, mass: f64, damping: f64, stiffness: f64) -> f64 {
    if seconds <= 0.0 {
        return 0.0;
    }
    let (w, z) = ((stiffness / mass).sqrt(), damping / (2.0 * (stiffness * mass).sqrt()));
    let t = seconds;
    if z < 1.0 {
        let d = w * (1.0 - z * z).sqrt();
        1.0 - (-z * w * t).exp() * ((d * t).cos() + z * w / d * (d * t).sin())
    } else {
        1.0 - (-w * t).exp() * (1.0 + w * t)
    }
}

pub fn spring_frames(fps: f64, mass: f64, damping: f64, stiffness: f64) -> f64 {
    let mut last = 0.0;
    for f in 1..(fps as usize * 20) {
        if (1.0 - spring_at(f as f64 / fps, mass, damping, stiffness)).abs() > 0.005 {
            last = f as f64;
        }
    }
    last + 1.0
}

fn interpolate_numbers(x: f64, from: &[f64], left: &str, right: &str) -> (usize, f64) {
    let mut i = 0;
    while i + 2 < from.len() && x > from[i + 1] {
        i += 1;
    }
    let (a, b) = (from[i], from[i + 1]);
    let mut p = if b == a { 0.0 } else { (x - a) / (b - a) };
    if p < 0.0 && left == "clamp" {
        p = 0.0;
    }
    if p > 1.0 && right == "clamp" {
        p = 1.0;
    }
    (i, p)
}

fn colour(s: &str) -> Option<[f64; 4]> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        let d: Vec<u32> = h.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
        let two = |i: usize| f64::from(d[i] * 16 + d[i + 1]);
        return match d.len() {
            3 | 4 => Some([f64::from(d[0] * 17), f64::from(d[1] * 17), f64::from(d[2] * 17), if d.len() == 4 { f64::from(d[3] * 17) / 255.0 } else { 1.0 }]),
            6 | 8 => Some([two(0), two(2), two(4), if d.len() == 8 { two(6) / 255.0 } else { 1.0 }]),
            _ => None,
        };
    }
    if s.starts_with("rgb") {
        let n: Vec<f64> = s.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter_map(|x| x.parse().ok()).collect();
        return (n.len() >= 3).then(|| [n[0], n[1], n[2], n.get(3).copied().unwrap_or(1.0)]);
    }
    match s.as_str() {
        "white" => Some([255.0, 255.0, 255.0, 1.0]),
        "black" => Some([0.0, 0.0, 0.0, 1.0]),
        "transparent" => Some([0.0, 0.0, 0.0, 0.0]),
        "red" => Some([255.0, 0.0, 0.0, 1.0]),
        _ => None,
    }
}

impl Run {
    pub fn new(files: Vec<File>) -> Run {
        Run { files, clock: Cell::new(Clock { frame: 0.0, fps: 30.0, width: 1920.0, height: 1080.0, long: 150.0 }), steps: Cell::new(0), deep: Cell::new(0), built: Cell::new(0), notes: RefCell::default() }
    }

    pub fn next_frame(&self) {
        self.built.set(0);
    }

    fn room(&self, size: usize, most: usize) -> bool {
        if size > most {
            return false;
        }
        let cost = if most == MOST_LIST { size * 16 + 112 } else { size };
        self.built.set(self.built.get().saturating_add(cost));
        self.built.get() <= MOST_BUILT
    }

    fn words(&self, s: String) -> V {
        if self.room(s.len(), MOST_TEXT) { V::Str(Rc::from(s.as_str())) } else { much() }
    }

    fn items(&self, all: Vec<V>) -> V {
        if self.room(all.len(), MOST_LIST) { V::Arr(Rc::new(all)) } else { much() }
    }

    pub fn lost(&self, file: usize, line: u32, why: impl std::fmt::Display) -> V {
        let name = self.files.get(file).map_or("", |f| f.name.as_str());
        V::Lost(Rc::from(format!("{name}:{line} {why}")))
    }

    pub fn note(&self, what: impl Into<String>) {
        self.notes.borrow_mut().insert(what.into());
    }

    pub fn global(&self, file: usize, name: &str) -> Option<V> {
        let f = self.files.get(file)?;
        if let Some(v) = f.cache.borrow().get(name) {
            return Some(v.clone());
        }
        let (_, e) = f.module.values.iter().rev().find(|x| x.0 == name)?;
        f.cache.borrow_mut().insert(name.into(), V::Lost(Rc::from(format!("{} {name} is defined by itself", f.name))));
        let v = self.eval(e, &scope(None), file);
        f.cache.borrow_mut().insert(name.into(), v.clone());
        Some(v)
    }

    pub fn export(&self, file: usize, name: &str, deep: u32) -> Option<V> {
        let f = self.files.get(file)?;
        if name == "*" {
            return Some(lib(&format!("module:{file}")));
        }
        if let Some(v) = self.global(file, name) {
            return Some(v);
        }
        if deep > 8 {
            return None;
        }
        if let Some(v) = self.imported(file, name, deep + 1) {
            return Some(v);
        }
        f.module.imports.iter().filter(|i| i.0 == "*" && i.1 == "*").find_map(|i| match f.links.get(&i.2) {
            Some(Link::File(k)) => self.export(*k, name, deep + 1),
            _ => None,
        })
    }

    fn imported(&self, file: usize, name: &str, deep: u32) -> Option<V> {
        let f = self.files.get(file)?;
        let (_, real, from) = f.module.imports.iter().find(|i| i.0 == name)?;
        match f.links.get(from) {
            Some(Link::Value(v)) => Some(v.clone()),
            Some(Link::File(k)) => self.export(*k, real, deep),
            None => {
                let ours = from == "remotion" || from == "react" || from.starts_with("@remotion/media") || from.starts_with("@remotion/transitions");
                Some(if let Some(font) = from.strip_prefix("@remotion/google-fonts/") {
                    lib(&format!("font:{font}"))
                } else if let Some(kind) = from.strip_prefix("@remotion/transitions/") {
                    lib(&format!("present:{kind}"))
                } else if ours {
                    lib(if real == "default" || real == "*" { "React" } else { real })
                } else {
                    V::Lost(Rc::from(format!("{name} comes from the package \"{from}\"")))
                })
            }
        }
    }

    fn find(&self, s: &Scope, name: &str) -> Option<V> {
        let mut at = Some(s);
        while let Some(v) = at {
            if let Some(x) = v.own.borrow().get(name) {
                return Some(x.clone());
            }
            at = v.up.as_ref();
        }
        None
    }

    fn assign(&self, s: &Scope, name: &str, value: V) {
        let mut at = Some(s);
        while let Some(v) = at {
            if let Some(x) = v.own.borrow_mut().get_mut(name) {
                *x = value;
                return;
            }
            at = v.up.as_ref();
        }
    }

    fn bind(&self, p: &Pat, value: V, s: &Scope, file: usize) {
        match p {
            Pat::Name(n) => {
                s.own.borrow_mut().insert(n.clone(), value);
            }
            Pat::Default(p, e) => {
                let value = if matches!(value, V::Undef) { self.eval(e, s, file) } else { value };
                self.bind(p, value, s, file);
            }
            Pat::Object(all, rest) => {
                for (k, p) in all {
                    self.bind(p, get(&value, k), s, file);
                }
                if let Some(rest) = rest {
                    let left = match &value {
                        V::Obj(o) => V::Obj(Rc::new(o.iter().filter(|x| !all.iter().any(|a| *a.0 == *x.0)).cloned().collect())),
                        v => v.clone(),
                    };
                    s.own.borrow_mut().insert(rest.clone(), left);
                }
            }
            Pat::Array(all) => {
                for (i, p) in all.iter().enumerate() {
                    if let Some(p) = p {
                        let v = match &value {
                            V::Arr(a) => a.get(i).cloned().unwrap_or(V::Undef),
                            v => v.clone(),
                        };
                        self.bind(p, v, s, file);
                    }
                }
            }
        }
    }

    pub fn call(&self, f: &V, args: Vec<V>) -> V {
        match f {
            V::Fun(func, up, file) => {
                if self.deep.get() > 120 {
                    return self.lost(*file, 0, "a function calls itself too deeply");
                }
                self.deep.set(self.deep.get() + 1);
                let s = scope(Some(up));
                let mut args = args.into_iter();
                for p in &func.params {
                    let v = args.next().unwrap_or(V::Undef);
                    self.bind(p, v, &s, *file);
                }
                let out = match self.run(&func.body, &s, *file) {
                    Flow::Out(v) => v,
                    Flow::On => V::Undef,
                };
                self.deep.set(self.deep.get() - 1);
                out
            }
            V::Lib(name) => self.builtin(name, args),
            V::Ease(e) => V::Num(self.ease(e, args.first().map_or(0.0, V::number))),
            V::Lost(r) => V::Lost(r.clone()),
            _ => V::Lost(Rc::from("something that is not a function is called")),
        }
    }

    fn ease(&self, e: &Ease, x: f64) -> f64 {
        let of = |f: &V, x: f64| match self.call(f, vec![V::Num(x)]) {
            V::Num(n) => n,
            _ => x,
        };
        match e {
            Ease::Bezier(c) => bezier(*c, x.clamp(0.0, 1.0)),
            Ease::In(f) => of(f, x),
            Ease::Out(f) => 1.0 - of(f, 1.0 - x),
            Ease::InOut(f) => {
                if x < 0.5 { of(f, x * 2.0) / 2.0 } else { 1.0 - of(f, (1.0 - x) * 2.0) / 2.0 }
            }
            Ease::Named(n, a) => match n.as_str() {
                "quad" => x * x,
                "cubic" => x * x * x,
                "poly" => x.powf(*a),
                "sin" => 1.0 - (x * std::f64::consts::FRAC_PI_2).cos(),
                "circle" => 1.0 - (1.0 - x * x).max(0.0).sqrt(),
                "exp" => 2f64.powf(10.0 * (x - 1.0)),
                "back" => x * x * ((a + 1.0) * x - a),
                "ease" => bezier([0.42, 0.0, 1.0, 1.0], x.clamp(0.0, 1.0)),
                "elastic" => 1.0 - (x * std::f64::consts::FRAC_PI_2).cos().powi(3) * (x * a * std::f64::consts::PI).cos(),
                "bounce" => {
                    let k = 7.5625;
                    if x < 1.0 / 2.75 {
                        k * x * x
                    } else if x < 2.0 / 2.75 {
                        k * (x - 1.5 / 2.75).powi(2) + 0.75
                    } else if x < 2.5 / 2.75 {
                        k * (x - 2.25 / 2.75).powi(2) + 0.9375
                    } else {
                        k * (x - 2.625 / 2.75).powi(2) + 0.984375
                    }
                }
                _ => x,
            },
        }
    }

    fn run(&self, all: &[S], s: &Scope, file: usize) -> Flow {
        for x in all {
            self.steps.set(self.steps.get() + 1);
            if self.steps.get() > MOST {
                return Flow::Out(self.lost(file, 0, "the code runs too long to be read"));
            }
            match x {
                S::Let(p, e) => {
                    let v = self.eval(e, s, file);
                    self.bind(p, v, s, file);
                }
                S::Return(e) => return Flow::Out(self.eval(e, s, file)),
                S::If(c, a, b) => {
                    let c = self.eval(c, s, file);
                    if let V::Lost(r) = &c {
                        self.note(r.to_string());
                    }
                    let inner = scope(Some(s));
                    if let Flow::Out(v) = self.run(if c.truthy() { a } else { b }, &inner, file) {
                        return Flow::Out(v);
                    }
                }
                S::Expr(e) => {
                    self.eval(e, s, file);
                }
                S::Block(b) => {
                    if let Flow::Out(v) = self.run(b, &scope(Some(s)), file) {
                        return Flow::Out(v);
                    }
                }
                S::ForOf(p, over, body) => {
                    if let V::Arr(a) = self.eval(over, s, file) {
                        for v in a.iter() {
                            let inner = scope(Some(s));
                            self.bind(p, v.clone(), &inner, file);
                            if let Flow::Out(v) = self.run(body, &inner, file) {
                                return Flow::Out(v);
                            }
                        }
                    }
                }
                S::For(first, test, step, body) => {
                    let outer = scope(Some(s));
                    self.run(first, &outer, file);
                    let mut n = 0;
                    while n < 10_000 && self.eval(test, &outer, file).truthy() {
                        if let Flow::Out(v) = self.run(body, &scope(Some(&outer)), file) {
                            return Flow::Out(v);
                        }
                        self.eval(step, &outer, file);
                        n += 1;
                    }
                }
                S::Skipped(what, line) => {
                    if let V::Lost(r) = self.lost(file, *line, format!("{what} is not read")) {
                        self.note(r.to_string());
                    }
                }
            }
        }
        Flow::On
    }

    fn spread(&self, items: &[E], s: &Scope, file: usize) -> Result<Vec<V>, V> {
        let mut out = vec![];
        for x in items {
            if let E::Spread(inner) = x {
                let v = self.eval(inner, s, file);
                let more = match &v {
                    V::Arr(a) => a.len(),
                    V::Str(t) => t.chars().count(),
                    V::Lost(_) => return Err(v),
                    _ => 1,
                };
                if out.len() + more > MOST_LIST {
                    return Err(much());
                }
                match v {
                    V::Arr(a) => out.extend(a.iter().cloned()),
                    V::Str(t) => out.extend(t.chars().map(|c| text(c.to_string()))),
                    v => out.push(v),
                }
            } else {
                out.push(self.eval(x, s, file));
            }
            if out.len() > MOST_LIST {
                return Err(much());
            }
        }
        if self.room(out.len(), MOST_LIST) { Ok(out) } else { Err(much()) }
    }

    pub fn eval(&self, e: &E, s: &Scope, file: usize) -> V {
        self.steps.set(self.steps.get() + 1);
        if self.steps.get() > MOST {
            return V::Lost(Rc::from("the code runs too long to be read"));
        }
        match e {
            E::Num(n) => V::Num(*n),
            E::Str(t) => text(t),
            E::Bool(b) => V::Bool(*b),
            E::Null => V::Null,
            E::Undefined => V::Undef,
            E::Template(parts) => {
                let mut out = String::new();
                for p in parts {
                    match self.eval(p, s, file) {
                        V::Lost(r) => return V::Lost(r),
                        v => out += &v.string(),
                    }
                    if out.len() > MOST_TEXT {
                        return much();
                    }
                }
                self.words(out)
            }
            E::Ident(name, line) => self.find(s, name).or_else(|| self.global(file, name)).or_else(|| self.imported(file, name, 0)).unwrap_or_else(|| match name.as_str() {
                "Math" | "Object" | "Array" | "String" | "Number" | "Boolean" | "React" | "parseInt" | "parseFloat" | "JSON" | "isNaN" => lib(name),
                "Infinity" => V::Num(f64::INFINITY),
                "NaN" => V::Num(f64::NAN),
                _ => self.lost(file, *line, format!("\"{name}\" is not defined in the project's files")),
            }),
            E::Array(all) => match self.spread(all, s, file) {
                Ok(all) => V::Arr(Rc::new(all)),
                Err(lost) => lost,
            },
            E::Object(all) => {
                let mut out: Obj = vec![];
                for (k, v) in all {
                    let v = self.eval(v, s, file);
                    match k {
                        Key::Name(n) => out.push((Rc::from(n.as_str()), v)),
                        Key::Computed(k) => out.push((Rc::from(self.eval(k, s, file).string()), v)),
                        Key::Spread => match v {
                            V::Obj(o) => {
                                if !self.room(out.len() + o.len(), MOST_LIST) {
                                    return much();
                                }
                                out.extend(o.iter().cloned());
                            }
                            V::Lost(r) => self.note(r.to_string()),
                            _ => {}
                        },
                    }
                }
                if self.room(out.len(), MOST_LIST) { V::Obj(Rc::new(out)) } else { much() }
            }
            E::Spread(inner) => self.eval(inner, s, file),
            E::Member(of, name, line) => {
                let of = self.eval(of, s, file);
                self.member(&of, name, file, *line)
            }
            E::Index(of, i) => {
                let of = self.eval(of, s, file);
                let i = self.eval(i, s, file);
                match (&of, &i) {
                    (V::Lost(r), _) | (_, V::Lost(r)) => V::Lost(r.clone()),
                    (V::Arr(a), V::Num(n)) => a.get(*n as usize).filter(|_| *n >= 0.0).cloned().unwrap_or(V::Undef),
                    (V::Str(t), V::Num(n)) => t.chars().nth(*n as usize).map_or(V::Undef, |c| text(c.to_string())),
                    _ => self.member(&of, &i.string(), file, 0),
                }
            }
            E::Call(f, args, line) => {
                if let E::Member(of, name, _) = &**f {
                    let target = self.eval(of, s, file);
                    let args = match self.spread(args, s, file) {
                        Ok(args) => args,
                        Err(lost) => return lost,
                    };
                    if name == "push" && let (E::Ident(var, _), V::Arr(a)) = (&**of, &target) {
                        if a.len() + args.len() > MOST_LIST {
                            self.assign(s, var, much());
                            return V::Undef;
                        }
                        self.steps.set(self.steps.get() + a.len() as u64 / 100);
                        let mut a = (**a).clone();
                        a.extend(args);
                        self.assign(s, var, V::Arr(Rc::new(a)));
                        return V::Undef;
                    }
                    if let Some(v) = self.method(&target, name, &args) {
                        return v;
                    }
                    let f = self.member(&target, name, file, *line);
                    return self.placed(self.call(&f, args), file, *line);
                }
                let f = self.eval(f, s, file);
                let args = match self.spread(args, s, file) {
                    Ok(args) => args,
                    Err(lost) => return lost,
                };
                if let V::Undef | V::Null = f {
                    return self.lost(file, *line, "a function that is not defined is called");
                }
                self.placed(self.call(&f, args), file, *line)
            }
            E::New(line) => self.lost(file, *line, "\"new\" and regular expressions are not read"),
            E::Unary(op, a) => {
                let a = self.eval(a, s, file);
                if let V::Lost(r) = a {
                    return V::Lost(r);
                }
                match *op {
                    "!" => V::Bool(!a.truthy()),
                    "-" => V::Num(-a.number()),
                    "+" => V::Num(a.number()),
                    "typeof" => text(match a {
                        V::Num(_) => "number",
                        V::Str(_) => "string",
                        V::Bool(_) => "boolean",
                        V::Undef => "undefined",
                        V::Fun(..) | V::Lib(_) | V::Ease(_) => "function",
                        _ => "object",
                    }),
                    "await" => a,
                    _ => V::Undef,
                }
            }
            E::Binary(op, a, b) => {
                let a = self.eval(a, s, file);
                match *op {
                    "&&" => return if a.truthy() { self.eval(b, s, file) } else { a },
                    "||" => return if a.truthy() { a } else { self.eval(b, s, file) },
                    "??" => return if a.missing() { self.eval(b, s, file) } else { a },
                    _ => {}
                }
                let b = self.eval(b, s, file);
                if let V::Lost(r) = &a {
                    return V::Lost(r.clone());
                }
                if let V::Lost(r) = &b {
                    return V::Lost(r.clone());
                }
                match binary(op, &a, &b) {
                    V::Str(t) if !self.room(t.len(), MOST_TEXT) => much(),
                    v => v,
                }
            }
            E::Cond(c, a, b) => {
                let c = self.eval(c, s, file);
                if let V::Lost(r) = &c {
                    return V::Lost(r.clone());
                }
                self.eval(if c.truthy() { a } else { b }, s, file)
            }
            E::Assign(op, to, v) => {
                let v = self.eval(v, s, file);
                if let E::Ident(name, _) = &**to {
                    let v = if *op == "=" {
                        v
                    } else {
                        match binary(&op[..1], &self.eval(to, s, file), &v) {
                            V::Str(t) if !self.room(t.len(), MOST_TEXT) => much(),
                            v => v,
                        }
                    };
                    self.assign(s, name, v.clone());
                    return v;
                }
                V::Undef
            }
            E::Func(f) => V::Fun(f.clone(), s.clone(), file),
            E::Jsx(j) => self.element(j, s, file),
        }
    }

    fn placed(&self, v: V, file: usize, line: u32) -> V {
        match v {
            V::Lost(r) if !r.contains(':') => self.lost(file, line, r),
            v => v,
        }
    }

    fn element(&self, j: &Jsx, s: &Scope, file: usize) -> V {
        let tag = if j.tag.is_empty() {
            lib("Fragment")
        } else if j.tag.starts_with(|c: char| c.is_ascii_lowercase()) && !j.tag.contains('.') {
            text(&j.tag)
        } else {
            let mut parts = j.tag.split('.');
            let first = parts.next().unwrap_or("");
            let start = self.eval(&E::Ident(first.to_string(), j.line), s, file);
            parts.fold(start, |v, p| self.member(&v, p, file, j.line))
        };
        let mut props: Obj = vec![];
        for (name, e) in &j.attrs {
            let v = self.eval(e, s, file);
            if name == "..." {
                if let V::Obj(o) = v {
                    props.extend(o.iter().cloned());
                }
            } else {
                props.push((Rc::from(name.as_str()), v));
            }
        }
        let kids = match self.spread(&j.kids, s, file) {
            Ok(kids) => kids,
            Err(lost) => vec![lost],
        };
        if !kids.is_empty() {
            let kids: Vec<V> = kids.into_iter().map(|k| self.placed(k, file, j.line)).collect();
            let kids = if kids.len() == 1 { kids[0].clone() } else { V::Arr(Rc::new(kids)) };
            props.push((Rc::from("children"), kids));
        }
        let place = format!("{}:{}", self.files.get(file).map_or("", |f| f.name.as_str()), j.line);
        V::El(Rc::new(Element { tag, props, place: Rc::from(place) }))
    }

    fn member(&self, of: &V, name: &str, file: usize, line: u32) -> V {
        match of {
            V::Lost(r) => V::Lost(r.clone()),
            V::Obj(_) => get(of, name),
            V::Arr(a) if name == "length" => V::Num(a.len() as f64),
            V::Str(t) if name == "length" => V::Num(t.chars().count() as f64),
            V::Lib(l) => {
                if let Some(k) = l.strip_prefix("module:").and_then(|k| k.parse().ok()) {
                    return self.export(k, name, 0).unwrap_or(V::Undef);
                }
                match (&**l, name) {
                    ("React", _) => lib(name),
                    ("Math", "PI") => V::Num(std::f64::consts::PI),
                    ("Math", "E") => V::Num(std::f64::consts::E),
                    ("Easing", "linear") => V::Ease(Rc::new(Ease::Named("linear".into(), 0.0))),
                    ("Easing", "ease" | "quad" | "cubic" | "sin" | "circle" | "exp" | "bounce") => V::Ease(Rc::new(Ease::Named(name.into(), 0.0))),
                    _ => lib(&format!("{l}.{name}")),
                }
            }
            V::Undef | V::Null => self.lost(file, line, format!(".{name} is read from something that is not there")),
            _ => V::Undef,
        }
    }

    fn method(&self, of: &V, name: &str, args: &[V]) -> Option<V> {
        let first = || args.first().cloned().unwrap_or(V::Undef);
        let n = |i: usize, d: f64| args.get(i).filter(|v| !matches!(v, V::Undef)).map_or(d, V::number);
        let span = |len: usize| {
            let at = |x: f64| if x < 0.0 { (len as f64 + x).max(0.0) as usize } else { (x as usize).min(len) };
            let (a, b) = (at(n(0, 0.0)), at(n(1, len as f64)));
            a..b.max(a)
        };
        let list = |v: Vec<V>| Some(self.items(v));
        match of {
            V::Lost(r) => Some(V::Lost(r.clone())),
            V::Arr(a) => {
                let f = first();
                let each = |i: usize, v: &V| self.call(&f, vec![v.clone(), V::Num(i as f64), of.clone()]);
                match name {
                    "map" => list(a.iter().enumerate().map(|(i, v)| each(i, v)).collect()),
                    "flatMap" => {
                        let mut out = vec![];
                        for (i, v) in a.iter().enumerate() {
                            match each(i, v) {
                                V::Arr(x) if out.len() + x.len() <= MOST_LIST => out.extend(x.iter().cloned()),
                                V::Arr(_) => return Some(much()),
                                x => out.push(x),
                            }
                        }
                        list(out)
                    }
                    "forEach" => {
                        a.iter().enumerate().for_each(|(i, v)| {
                            each(i, v);
                        });
                        Some(V::Undef)
                    }
                    "filter" => list(a.iter().enumerate().filter(|(i, v)| each(*i, v).truthy()).map(|x| x.1.clone()).collect()),
                    "find" => Some(a.iter().enumerate().find(|(i, v)| each(*i, v).truthy()).map_or(V::Undef, |x| x.1.clone())),
                    "findIndex" => Some(V::Num(a.iter().enumerate().find(|(i, v)| each(*i, v).truthy()).map_or(-1.0, |x| x.0 as f64))),
                    "some" => Some(V::Bool(a.iter().enumerate().any(|(i, v)| each(i, v).truthy()))),
                    "every" => Some(V::Bool(a.iter().enumerate().all(|(i, v)| each(i, v).truthy()))),
                    "reduce" => {
                        let mut all = a.iter().enumerate();
                        let start = args.get(1).cloned().or_else(|| all.next().map(|x| x.1.clone())).unwrap_or(V::Undef);
                        Some(all.fold(start, |sum, (i, v)| self.call(&f, vec![sum, v.clone(), V::Num(i as f64)])))
                    }
                    "join" => {
                        let between = args.first().map_or(",".into(), V::string);
                        let mut out = String::new();
                        for (i, x) in a.iter().enumerate() {
                            if i > 0 {
                                out += &between;
                            }
                            x.write(&mut out, 0);
                            if out.len() > MOST_TEXT {
                                return Some(much());
                            }
                        }
                        Some(self.words(out))
                    }
                    "slice" => list(a[span(a.len())].to_vec()),
                    "concat" => {
                        let mut out = (**a).clone();
                        for x in args {
                            match x {
                                V::Arr(b) if out.len() + b.len() <= MOST_LIST => out.extend(b.iter().cloned()),
                                V::Arr(_) => return Some(much()),
                                x => out.push(x.clone()),
                            }
                        }
                        list(out)
                    }
                    "reverse" => list(a.iter().rev().cloned().collect()),
                    "includes" => Some(V::Bool(a.iter().any(|v| binary("===", v, &first()).truthy()))),
                    "indexOf" => Some(V::Num(a.iter().position(|v| binary("===", v, &first()).truthy()).map_or(-1.0, |i| i as f64))),
                    "at" => {
                        let i = n(0, 0.0);
                        let i = if i < 0.0 { a.len() as f64 + i } else { i };
                        Some(a.get(i as usize).cloned().unwrap_or(V::Undef))
                    }
                    "fill" => list(vec![first(); a.len()]),
                    _ => None,
                }
            }
            V::Str(t) => {
                let chars: Vec<char> = t.chars().collect();
                let s = |i: usize| args.get(i).map_or(String::new(), V::string);
                Some(match name {
                    "slice" => text(chars[span(chars.len())].iter().collect::<String>()),
                    "substring" => {
                        let (a, b) = (n(0, 0.0).max(0.0) as usize, n(1, chars.len() as f64).max(0.0) as usize);
                        let (a, b) = (a.min(chars.len()), b.min(chars.len()));
                        text(chars[a.min(b)..a.max(b)].iter().collect::<String>())
                    }
                    "split" => {
                        let sep = s(0);
                        let parts = if sep.is_empty() { chars.len() } else { t.matches(&sep).count() + 1 };
                        if parts > MOST_LIST {
                            much()
                        } else {
                            self.items(if sep.is_empty() { chars.iter().map(|c| text(c.to_string())).collect() } else { t.split(&sep).map(text).collect() })
                        }
                    }
                    "toUpperCase" => text(t.to_uppercase()),
                    "toLowerCase" => text(t.to_lowercase()),
                    "trim" => text(t.trim()),
                    "repeat" => {
                        let times = n(0, 0.0).clamp(0.0, MOST_TEXT as f64) as usize;
                        if t.len().saturating_mul(times) > MOST_TEXT { much() } else { self.words(t.repeat(times)) }
                    }
                    "padStart" | "padEnd" => {
                        let want = n(0, 0.0).clamp(0.0, 10_000.0) as usize;
                        let with = if args.len() > 1 { s(1) } else { " ".into() };
                        let fill: String = with.chars().cycle().take(want.saturating_sub(chars.len())).collect();
                        self.words(if name == "padStart" { format!("{fill}{t}") } else { format!("{t}{fill}") })
                    }
                    "replace" if matches!(args.first(), Some(V::Str(_))) => self.words(t.replacen(&s(0), &s(1), 1)),
                    "replaceAll" if matches!(args.first(), Some(V::Str(_))) => {
                        let (what, with) = (s(0), s(1));
                        if t.matches(&what).count().saturating_mul(with.len()).saturating_add(t.len()) > MOST_TEXT { much() } else { self.words(t.replace(&what, &with)) }
                    }
                    "includes" => V::Bool(t.contains(&s(0))),
                    "startsWith" => V::Bool(t.starts_with(&s(0))),
                    "endsWith" => V::Bool(t.ends_with(&s(0))),
                    "indexOf" => V::Num(t.find(&s(0)).map_or(-1.0, |k| t[..k].chars().count() as f64)),
                    "charAt" => text(chars.get(n(0, 0.0) as usize).map_or(String::new(), |c| c.to_string())),
                    "charCodeAt" => V::Num(chars.get(n(0, 0.0) as usize).map_or(f64::NAN, |c| f64::from(u32::from(*c)))),
                    "concat" => self.words(format!("{t}{}", s(0))),
                    "toString" => text(t),
                    _ => return None,
                })
            }
            V::Num(x) => Some(match name {
                "toFixed" => text(format!("{:.*}", n(0, 0.0).clamp(0.0, 12.0) as usize, x)),
                "toString" => text(shown(*x)),
                "toLocaleString" => {
                    let whole = shown(x.abs());
                    let (int, rest) = whole.split_once('.').map_or((whole.as_str(), String::new()), |a| (a.0, format!(".{}", &a.1[..a.1.len().min(3)])));
                    let mut out = String::new();
                    for (i, c) in int.chars().enumerate() {
                        if i > 0 && (int.len() - i) % 3 == 0 {
                            out.push(',');
                        }
                        out.push(c);
                    }
                    text(format!("{}{out}{rest}", if *x < 0.0 { "-" } else { "" }))
                }
                _ => return None,
            }),
            _ => None,
        }
    }

    fn builtin(&self, name: &str, args: Vec<V>) -> V {
        let first = || args.first().cloned().unwrap_or(V::Undef);
        let x = first().number();
        let y = args.get(1).map_or(f64::NAN, V::number);
        let clock = self.clock.get();
        if let Some(r) = args.iter().find_map(|a| if let V::Lost(r) = a { Some(r.clone()) } else { None }) {
            return V::Lost(r);
        }
        if let Some(m) = name.strip_prefix("Math.") {
            let all = || args.iter().map(V::number);
            return V::Num(match m {
                "abs" => x.abs(),
                "sin" => x.sin(),
                "cos" => x.cos(),
                "tan" => x.tan(),
                "atan" => x.atan(),
                "atan2" => x.atan2(y),
                "asin" => x.asin(),
                "acos" => x.acos(),
                "floor" => x.floor(),
                "ceil" => x.ceil(),
                "round" => (x + 0.5).floor(),
                "trunc" => x.trunc(),
                "sqrt" => x.sqrt(),
                "pow" => x.powf(y),
                "exp" => x.exp(),
                "log" => x.ln(),
                "sign" => if x == 0.0 { 0.0 } else { x.signum() },
                "min" => all().fold(f64::INFINITY, f64::min),
                "max" => all().fold(f64::NEG_INFINITY, f64::max),
                "hypot" => all().map(|v| v * v).sum::<f64>().sqrt(),
                "random" => return V::Lost(Rc::from("Math.random() gives other numbers each time")),
                _ => return V::Lost(Rc::from(format!("Math.{m} is not read"))),
            });
        }
        if let Some(kind) = name.strip_prefix("Easing.") {
            let ease = match kind {
                "bezier" => Ease::Bezier([x, y, args.get(2).map_or(0.0, V::number), args.get(3).map_or(1.0, V::number)]),
                "in" => Ease::In(first()),
                "out" => Ease::Out(first()),
                "inOut" => Ease::InOut(first()),
                "back" => Ease::Named("back".into(), if x.is_nan() { 1.70158 } else { x }),
                "poly" => Ease::Named("poly".into(), x),
                "elastic" => Ease::Named("elastic".into(), if x.is_nan() { 1.0 } else { x }),
                _ => return V::Lost(Rc::from(format!("Easing.{kind} is not read"))),
            };
            return V::Ease(Rc::new(ease));
        }
        if let Some(font) = name.strip_prefix("font:") {
            let font = font.strip_suffix(".loadFont").unwrap_or(font);
            let mut family = String::new();
            for (i, c) in font.chars().enumerate() {
                let before = font.chars().nth(i.wrapping_sub(1));
                let next = font.chars().nth(i + 1);
                if c.is_uppercase() && before.is_some_and(|b| b.is_lowercase() || b.is_uppercase() && next.is_some_and(char::is_lowercase)) || c.is_ascii_digit() && before.is_some_and(char::is_alphabetic) {
                    family.push(' ');
                }
                family.push(c);
            }
            return object(vec![("fontFamily", text(family.replace("Jet Brains", "JetBrains")))]);
        }
        match name {
            "useCurrentFrame" => V::Num(clock.frame),
            "useVideoConfig" => object(vec![("fps", V::Num(clock.fps)), ("width", V::Num(clock.width)), ("height", V::Num(clock.height)), ("durationInFrames", V::Num(clock.long)), ("id", text("film"))]),
            "interpolate" => self.interpolate(&args),
            "interpolateColors" => {
                let (V::Arr(from), V::Arr(to)) = (args.get(1).cloned().unwrap_or(V::Undef), args.get(2).cloned().unwrap_or(V::Undef)) else { return V::Lost(Rc::from("interpolateColors without two lists")) };
                let from: Vec<f64> = from.iter().map(V::number).collect();
                let to: Vec<Option<[f64; 4]>> = to.iter().map(|c| colour(&c.string())).collect();
                if from.len() < 2 || from.len() != to.len() || to.iter().any(Option::is_none) {
                    return V::Lost(Rc::from("interpolateColors with colours that are not read"));
                }
                let (i, p) = interpolate_numbers(x, &from, "clamp", "clamp");
                let (a, b) = (to[i].unwrap_or_default(), to[i + 1].unwrap_or_default());
                let c: Vec<f64> = (0..4).map(|k| a[k] + (b[k] - a[k]) * p).collect();
                text(format!("rgba({}, {}, {}, {})", c[0].round(), c[1].round(), c[2].round(), shown(c[3])))
            }
            "spring" => self.spring(&first()),
            "measureSpring" => {
                let (m, d, k) = weights(&get(&first(), "config"));
                V::Num(spring_frames(clock.fps, m, d, k))
            }
            "random" => {
                self.note("random() gives other numbers here than in Remotion");
                let mut h: u64 = 0xcbf29ce484222325;
                for b in first().string().bytes() {
                    h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
                h = (h ^ (h >> 29)).wrapping_mul(0xbf58476d1ce4e5b9);
                V::Num((h >> 11) as f64 / (1u64 << 53) as f64)
            }
            "staticFile" => text(format!("public/{}", first().string().trim_start_matches('/'))),
            "useMemo" => self.call(&first(), vec![]),
            "useCallback" => first(),
            "useRef" => object(vec![("current", first())]),
            "useState" => {
                let v = match first() {
                    f @ V::Fun(..) => self.call(&f, vec![]),
                    v => v,
                };
                V::Arr(Rc::new(vec![v, lib("nothing")]))
            }
            "useEffect" | "useLayoutEffect" | "continueRender" | "cancelRender" | "nothing" => V::Undef,
            "delayRender" => V::Num(0.0),
            "linearTiming" => {
                let o = first();
                object(vec![("frames", get(&o, "durationInFrames")), ("easing", get(&o, "easing"))])
            }
            "springTiming" => {
                let o = first();
                let (m, d, k) = weights(&get(&o, "config"));
                let long = get(&o, "durationInFrames");
                object(vec![("frames", if long.missing() { V::Num(spring_frames(clock.fps, m, d, k)) } else { long })])
            }
            n if n.starts_with("present:") => {
                let o = first();
                object(vec![("kind", text(&n[8..])), ("direction", get(&o, "direction"))])
            }
            "Array" => V::Arr(Rc::new(if args.len() == 1 { vec![V::Undef; x.clamp(0.0, 10_000.0) as usize] } else { args.to_vec() })),
            "Array.from" => {
                let src = first();
                let items: Vec<V> = match &src {
                    V::Arr(a) => (**a).clone(),
                    V::Str(s) => s.chars().map(|c| text(c.to_string())).collect(),
                    o => vec![V::Undef; get(o, "length").number().clamp(0.0, 10_000.0) as usize],
                };
                match args.get(1) {
                    Some(f) => V::Arr(Rc::new(items.into_iter().enumerate().map(|(i, v)| self.call(f, vec![v, V::Num(i as f64)])).collect())),
                    None => V::Arr(Rc::new(items)),
                }
            }
            "Array.isArray" => V::Bool(matches!(first(), V::Arr(_))),
            "Object.keys" | "Object.values" | "Object.entries" => {
                let V::Obj(o) = first() else { return V::Arr(Rc::new(vec![])) };
                V::Arr(Rc::new(o.iter().map(|(k, v)| match name {
                    "Object.keys" => text(k),
                    "Object.values" => v.clone(),
                    _ => V::Arr(Rc::new(vec![text(k), v.clone()])),
                }).collect()))
            }
            "Object.assign" => {
                let all = || args.iter().filter_map(|a| if let V::Obj(o) = a { Some(o) } else { None });
                if !self.room(all().map(|o| o.len()).sum(), MOST_LIST) {
                    return much();
                }
                V::Obj(Rc::new(all().flat_map(|o| o.iter().cloned()).collect()))
            }
            "String" => self.words(first().string()),
            "Number" | "parseFloat" => V::Num(x),
            "parseInt" => V::Num(x.trunc()),
            "Boolean" => V::Bool(first().truthy()),
            "isNaN" | "Number.isNaN" => V::Bool(x.is_nan()),
            "Number.isFinite" => V::Bool(x.is_finite()),
            "Number.isInteger" => V::Bool(x.is_finite() && x.fract() == 0.0),
            "memo" | "React.memo" | "forwardRef" => first(),
            "loadFont" => {
                let family = get(&first(), "family");
                object(vec![("fontFamily", family)])
            }
            _ => V::Lost(Rc::from(format!("{name}() is not read"))),
        }
    }

    fn interpolate(&self, args: &[V]) -> V {
        let x = args.first().map_or(f64::NAN, V::number);
        let (Some(V::Arr(from)), Some(V::Arr(to))) = (args.get(1), args.get(2)) else { return V::Lost(Rc::from("interpolate without two lists")) };
        if let Some(r) = from.iter().chain(to.iter()).find_map(|a| if let V::Lost(r) = a { Some(r.clone()) } else { None }) {
            return V::Lost(r);
        }
        let from: Vec<f64> = from.iter().map(V::number).collect();
        let to: Vec<f64> = to.iter().map(V::number).collect();
        if x.is_nan() || from.len() < 2 || from.len() != to.len() || from.iter().chain(&to).any(|v| v.is_nan()) {
            return V::Lost(Rc::from("interpolate with values that are not numbers"));
        }
        let o = args.get(3).cloned().unwrap_or(V::Undef);
        let side = |k: &str| match get(&o, k) {
            V::Str(s) => s.to_string(),
            _ => "extend".into(),
        };
        let (left, right) = (side("extrapolateLeft"), side("extrapolateRight"));
        if x < from[0] && left == "identity" || x > from[from.len() - 1] && right == "identity" {
            return V::Num(x);
        }
        let (i, mut p) = interpolate_numbers(x, &from, &left, &right);
        if let V::Ease(e) = get(&o, "easing") {
            p = self.ease(&e, p);
        }
        V::Num(to[i] + (to[i + 1] - to[i]) * p)
    }

    fn spring(&self, o: &V) -> V {
        let clock = self.clock.get();
        let frame = get(o, "frame");
        if let V::Lost(r) = frame {
            return V::Lost(r);
        }
        let n = |k: &str, d: f64| {
            let v = get(o, k);
            if v.missing() { d } else { v.number() }
        };
        let config = get(o, "config");
        let (mass, damping, stiffness) = weights(&config);
        let fps = n("fps", clock.fps).clamp(1.0, 240.0);
        let mut f = frame.number() - n("delay", 0.0);
        let long = n("durationInFrames", 0.0);
        if long > 0.0 {
            f *= spring_frames(fps, mass, damping, stiffness) / long;
        }
        let mut p = spring_at(f / fps, mass, damping, stiffness);
        if get(&config, "overshootClamping").truthy() {
            p = p.min(1.0);
        }
        let (a, b) = (n("from", 0.0), n("to", 1.0));
        V::Num(a + (b - a) * p)
    }
}

fn weights(config: &V) -> (f64, f64, f64) {
    let n = |k: &str, d: f64| {
        let v = get(config, k);
        if v.missing() { d } else { v.number() }
    };
    (n("mass", 1.0).max(0.01), n("damping", 10.0).max(0.01), n("stiffness", 100.0).max(0.01))
}

fn binary(op: &str, a: &V, b: &V) -> V {
    let (x, y) = (a.number(), b.number());
    let words = matches!(a, V::Str(_)) || matches!(b, V::Str(_));
    let same = || match (a, b) {
        (V::Str(a), V::Str(b)) => a == b,
        (V::Num(a), V::Num(b)) => a == b,
        (V::Bool(a), V::Bool(b)) => a == b,
        (V::Null, V::Null) | (V::Undef, V::Undef) => true,
        _ => false,
    };
    let order = || match (a, b) {
        (V::Str(a), V::Str(b)) => a.partial_cmp(b),
        _ => x.partial_cmp(&y),
    };
    match op {
        "+" if words => text(format!("{}{}", a.string(), b.string())),
        "+" => V::Num(x + y),
        "-" => V::Num(x - y),
        "*" => V::Num(x * y),
        "/" => V::Num(x / y),
        "%" => V::Num(x % y),
        "**" => V::Num(x.powf(y)),
        "===" => V::Bool(same()),
        "!==" => V::Bool(!same()),
        "==" => V::Bool(same() || a.missing() && b.missing()),
        "!=" => V::Bool(!(same() || a.missing() && b.missing())),
        "<" => V::Bool(order().is_some_and(|o| o.is_lt())),
        ">" => V::Bool(order().is_some_and(|o| o.is_gt())),
        "<=" => V::Bool(order().is_some_and(|o| o.is_le())),
        ">=" => V::Bool(order().is_some_and(|o| o.is_ge())),
        "|" => V::Num(f64::from((x as i64 as i32) | (y as i64 as i32))),
        "&" => V::Num(f64::from((x as i64 as i32) & (y as i64 as i32))),
        "^" => V::Num(f64::from((x as i64 as i32) ^ (y as i64 as i32))),
        "<<" => V::Num(f64::from((x as i64 as i32).wrapping_shl(y as u32))),
        ">>" => V::Num(f64::from((x as i64 as i32).wrapping_shr(y as u32))),
        _ => V::Undef,
    }
}
