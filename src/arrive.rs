mod eval;
mod figma;
mod frames;
mod page;
mod react;
mod tsx;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
};

#[derive(Default)]
struct Report {
    lost: Vec<String>,
    seen: BTreeSet<String>,
    changed: BTreeMap<String, usize>,
}

impl Report {
    fn lose(&mut self, what: impl Into<String>) {
        let what = what.into();
        if self.seen.insert(what.clone()) {
            self.lost.push(what);
        }
    }

    fn change(&mut self, what: impl Into<String>) {
        *self.changed.entry(what.into()).or_default() += 1;
    }

    fn said(&self, most: usize) -> String {
        let mut out = String::new();
        if !self.changed.is_empty() {
            let all: Vec<String> = self.changed.iter().map(|(k, n)| if *n > 1 { format!("{k} ({n}×)") } else { k.clone() }).collect();
            out += &format!("Changed to fit: {}.\n", all.join("; "));
        }
        if !self.lost.is_empty() {
            out += "Not brought over:\n";
            for l in self.lost.iter().take(most) {
                out += &format!("- {l}\n");
            }
            if self.lost.len() > most {
                out += &format!("- and {} more\n", self.lost.len() - most);
            }
        }
        out
    }
}

fn pointer(file: &Path) -> bool {
    let mut first = [0; 40];
    std::fs::File::open(file).and_then(|mut f| std::io::Read::read(&mut f, &mut first)).is_ok_and(|n| first[..n].starts_with(b"version https://git-lfs"))
}

fn steady(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

struct Home {
    from: PathBuf,
    to: PathBuf,
    taken: BTreeSet<String>,
}

impl Home {
    fn new(from: &Path, out: &Path) -> Home {
        let folder = |p: &Path| p.parent().filter(|d| !d.as_os_str().is_empty()).map_or(PathBuf::from("."), Path::to_path_buf);
        Home { from: from.to_path_buf(), to: folder(out), taken: BTreeSet::new() }
    }

    fn inside(&self, base: &str, src: &str) -> Option<String> {
        let src = src.split(['?', '#']).next().unwrap_or("").replace('\\', "/");
        if src.is_empty() || src.contains(':') || src.starts_with("//") {
            return None;
        }
        let tries = [if src.starts_with('/') { src.trim_start_matches('/').to_string() } else { format!("{base}{src}") }, src.trim_start_matches("./").to_string()];
        let root = self.from.canonicalize().ok()?;
        tries.iter().find_map(|t| {
            let rel = steady(Path::new(t));
            if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
                return None;
            }
            let real = self.from.join(&rel).canonicalize().ok()?;
            (real.is_file() && real.starts_with(&root)).then(|| rel.to_string_lossy().replace('\\', "/"))
        })
    }

    fn take(&mut self, base: &str, src: &str) -> Option<String> {
        let rel = self.inside(base, src)?;
        self.taken.insert(rel.clone());
        Some(rel)
    }

    fn copy(&self, report: &mut Report) -> Result<usize, String> {
        let (Ok(a), Ok(b)) = (self.from.canonicalize(), self.to.canonicalize()) else { return Ok(0) };
        if a == b {
            return Ok(0);
        }
        let mut n = 0;
        for rel in &self.taken {
            let to = self.to.join(rel);
            if to.exists() {
                if std::fs::read(&to).ok() != std::fs::read(self.from.join(rel)).ok() {
                    report.lose(format!("{rel}: another file of this name is already beside the film. It was kept, so the film uses it"));
                }
                continue;
            }
            crate::film::room_for(&to)?;
            std::fs::copy(self.from.join(rel), &to).map_err(|e| format!("can't copy {rel}: {e}"))?;
            n += 1;
        }
        Ok(n)
    }
}

enum Kind {
    Frames(PathBuf),
    React(PathBuf),
    Figma(figma::Design),
}

fn kind(file: &Path) -> Option<Kind> {
    let page = |p: &Path| std::fs::read_to_string(p).is_ok_and(|t| t.contains("data-composition-id") && !t.contains("<film"));
    if file.is_dir() {
        let index = file.join("index.html");
        if page(&index) {
            return Some(Kind::Frames(index));
        }
        if react::project(file) {
            return Some(Kind::React(file.to_path_buf()));
        }
        return figma::found(file).map(Kind::Figma);
    }
    if file.is_file() && file.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsx") || e.eq_ignore_ascii_case("jsx")) {
        return Some(Kind::React(file.to_path_buf()));
    }
    if let Some(design) = figma::found(file) {
        return Some(Kind::Figma(design));
    }
    let html = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
    (html && page(file)).then(|| Kind::Frames(file.to_path_buf()))
}

pub fn is(file: &str) -> bool {
    kind(Path::new(file)).is_some()
}

pub fn start(file: &Path, out: Option<&str>, size: Option<(u32, u32)>) -> Result<String, String> {
    let to = PathBuf::from(out.unwrap_or("film.html"));
    if to.exists() {
        return Err(format!("{} is already there. Give another name with -o, or remove it first", to.display()));
    }
    if size.is_some() {
        return Err("a project comes in at its own size. Leave --size out".into());
    }
    match kind(file) {
        Some(Kind::Frames(index)) => frames::start(&index, &to),
        Some(Kind::React(at)) => deep(|| react::start(&at, &to)),
        Some(Kind::Figma(design)) => figma::start(&design, &to),
        None => Err(format!("{} is not a project that can be brought in", file.display())),
    }
}

fn deep<T: Send>(job: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| match std::thread::Builder::new().stack_size(512 << 20).spawn_scoped(s, job).map(|t| t.join()) {
        Ok(Ok(made)) => made,
        Ok(Err(why)) => std::panic::resume_unwind(why),
        Err(why) => panic!("no room to read the project: {why}"),
    })
}

fn cure(film: String, path: &Path, report: &mut Report) -> (String, Option<String>) {
    let mut film = film;
    for _ in 0..40 {
        let (read, problems) = match crate::film::read(&film, path) {
            Ok(both) => both,
            Err(e) => return (film, Some(e)),
        };
        let was = film.clone();
        for p in problems.iter().filter(|p| p.error) {
            if p.place.contains("<script") {
                let number = |t: &str, after: &str| t.split_once(after).and_then(|x| x.1.split(|c: char| !c.is_ascii_digit()).next()?.parse::<usize>().ok());
                let Some(line) = number(&p.text, "film line ").or_else(|| number(&p.place, "at line ")) else { continue };
                if let Some((next, who)) = frames::silenced(&film, line) {
                    let why = p.text.split(". ").next().unwrap_or(&p.text);
                    report.lose(format!("{who} does not run: {why}"));
                    film = next;
                }
                break;
            } else if p.code == "font" {
                let Some(family) = p.text.split('"').nth(1) else { continue };
                let mono = ["mono", "code", "courier", "consol", "menlo"].iter().any(|w| family.to_lowercase().contains(w));
                let other = if mono { "monospace" } else { "sans-serif" };
                let next = frames::renamed(&film, family, other);
                if next != film {
                    let how = crate::fonts::named(family).map_or("put its .ttf or .otf file into a \"fonts\" folder beside the film".into(), |c| c.replacen("P", "p", 1));
                    report.lose(format!("font \"{family}\": {other} stands in. For the real one {how}"));
                    film = next;
                }
            } else if p.code == "style" {
                let name = p.text.split(':').next().unwrap_or("").trim();
                let name = name.split_once('"').map_or(name, |x| x.1.split('"').next().unwrap_or(""));
                let name = if p.text.contains("translateZ") { "transform" } else { name };
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
                    continue;
                }
                let gone = p.text.split('"').nth(1).is_some_and(|v| v != name && was.contains(v) && !film.contains(v));
                if gone {
                    report.lose(format!("CSS {}", p.text.split(". ").next().unwrap_or(&p.text)));
                } else if let Some((next, who)) = frames::dropped(&film, &p.place, &p.text, name) {
                    report.lose(format!("CSS {}", p.text.split(". ").next().unwrap_or(&p.text)));
                    if let Some(who) = who {
                        report.lose(format!("{who} does not run: it sets that value"));
                    }
                    film = next;
                }
            }
        }
        if film == was {
            for p in problems.iter().chain(&read.notes).filter(|p| !p.error && p.text.contains("the font \"") && p.text.contains(" was not found, so ")) {
                let Some(family) = p.text.split_once("the font \"").and_then(|x| x.1.split('"').next()) else { continue };
                let other = p.text.split_once(" was not found, so ").and_then(|x| x.1.split(" is used").next()).unwrap_or("another font");
                report.lose(format!("font \"{family}\": {other} stands in. For the real one put its .ttf or .otf file into a \"fonts\" folder beside the film"));
            }
            let left: Vec<String> = problems.iter().filter(|p| p.error).map(|p| format!("{} {}: {}", p.code, p.place, p.text)).collect();
            return (film, (!left.is_empty()).then(|| format!("{} errors are left, the first: {}", left.len(), left[0])));
        }
    }
    (film, None)
}
