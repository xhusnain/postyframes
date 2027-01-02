use std::process::Command;

fn run(args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output().unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}

fn films(dir: &std::path::Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            films(&p, out);
        } else if p.extension().is_some_and(|x| x == "html") && std::fs::read_to_string(&p).unwrap().contains("<film") {
            out.push(p.to_string_lossy().into_owned());
        }
    }
}

#[test]
fn probe_codes_of_all_films() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = vec![];
    films(&root.join("examples"), &mut all);
    films(&root.join("templates"), &mut all);
    all.sort();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let said = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| loop {
                let Some(f) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) else { break };
                let name = f.trim_start_matches(env!("CARGO_MANIFEST_DIR"));
                let lines: Vec<String> = run(&["check", f]).lines().filter(|l| l.starts_with("error ") || l.starts_with("warning ")).map(|l| format!("CODE {name} | {}", l.chars().take(140).collect::<String>())).collect();
                said.lock().unwrap().push(format!("CODE {name} | found {}\n{}", lines.len(), lines.join("\n")));
            });
        }
    });
    let mut said = said.into_inner().unwrap();
    said.sort();
    println!("{}", said.join("\n"));
    panic!("probe of {} films", all.len());
}

#[test]
fn probe_city_draft() {
    let d = std::env::temp_dir().join(format!("pf-probe-city-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let brief = d.join("brief.md");
    std::fs::write(&brief, "A red car stands in the city at night. The camera goes slowly around it.\n").unwrap();
    let film = d.join("film.html");
    println!("{}", run(&["start", brief.to_str().unwrap(), "-o", film.to_str().unwrap()]));
    println!("FILMSTART\n{}\nFILMEND", std::fs::read_to_string(&film).unwrap());
    println!("{}", run(&["check", film.to_str().unwrap()]));
    panic!("probe");
}
