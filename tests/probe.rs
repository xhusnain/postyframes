use std::path::PathBuf;
use std::process::Command;

#[test]
fn probe_every_copied_film() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut films = vec![];
    for d in ["styles", "templates", "examples"] {
        let mut left = vec![root.join(d)];
        while let Some(p) = left.pop() {
            if p.is_dir() {
                left.extend(std::fs::read_dir(p).unwrap().flatten().map(|f| f.path()).filter(|p| !p.ends_with(".postyframes")));
            } else if p.extension().is_some_and(|e| e == "html") && std::fs::read_to_string(&p).unwrap().contains("<film") {
                films.push(p);
            }
        }
    }
    films.sort();
    for f in films {
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["check", f.to_str().unwrap()]).output().unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        let name = f.strip_prefix(&root).unwrap().display().to_string();
        let found: Vec<&str> = text.lines().filter(|l| l.starts_with("warning") || l.starts_with("error") || l.contains(" errors, ")).collect();
        for l in found {
            println!("PROBE {name}: {l}");
        }
    }
}
