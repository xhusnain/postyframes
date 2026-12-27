use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn run(args: &[&str]) -> (Option<i32>, String, f64) {
    let t = std::time::Instant::now();
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(args).current_dir(root()).output().unwrap();
    (o.status.code(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), t.elapsed().as_secs_f64())
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pf-probe-{name}"));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap();
    let v: Vec<f64> = s.rsplit_once(") ").unwrap().1.split_whitespace().skip(13).take(2).map(|v| v.parse().unwrap()).collect();
    (v[0] + v[1]) / 100.0
}

#[test]
fn probe_1_check_time() {
    for n in 0..3 {
        let before = cpu();
        let (code, _, s) = run(&["check", "templates/recipe-in-four-steps/film.html"]);
        println!("PROBE CPU check {n}: wall {s:.1} s processor {:.1} s code {code:?}", cpu() - before);
    }
    for n in 0..2 {
        let (code, text, s) = run(&["check", "templates/recipe-in-four-steps/film.html"]);
        println!("PROBE check run {n}: {s:.1} s code {code:?}\n{text}");
    }
    for c in ["check", "motion", "facts"] {
        let (code, text, s) = run(&[c, "templates/recipe-in-four-steps/film.html"]);
        let mut h = 0xcbf29ce484222325u64;
        text.bytes().for_each(|b| h = (h ^ b as u64).wrapping_mul(0x100000001b3));
        println!("PROBE {c}: {s:.1} s code {code:?} bytes {} hash {h:016x}", text.len());
    }
}

#[test]
fn probe_2_olive_oil() {
    let d = folder("olive");
    for f in std::fs::read_dir(root().join("templates/recipe-in-four-steps")).unwrap().flatten().filter(|f| f.path().is_file()) {
        std::fs::copy(f.path(), d.join(f.file_name())).unwrap();
    }
    std::fs::create_dir_all(root().join("seen")).unwrap();
    let film = d.join("film.html");
    let out = root().join("seen/olive.png");
    let (code, text, _) = run(&["still", film.to_str().unwrap(), "--at", "3.9", "--big", "-o", out.to_str().unwrap(), "--set", "ingredients=2 tbsp: Olive oil; 500 ml: Chicken stock; 4: Eier; 1: Peach"]);
    println!("PROBE olive: {code:?}\n{text}");
}

#[test]
fn probe_3_long_brief() {
    let d = folder("brief");
    let prose: String = (0..60).map(|i| format!("The team wants viewers to feel that order number {i} matters to somebody who waits for it at home. ")).collect();
    let b = d.join("brief.md");
    let f = d.join("f.html");
    std::fs::write(&b, format!("# Film 1: T\nSquare, 4 seconds.\nWords in order: \"Hello\"\n{prose}\nMovement: the ball drops.\n")).unwrap();
    std::fs::write(&f, "<film width=\"400\" height=\"400\"><scene duration=\"4s\"><h1>Hello</h1><div id=\"ball\" motion=\"fall\" style=\"position:absolute; left:200px; top:100px; width:90px; height:90px; background:#333\"></div></scene></film>").unwrap();
    let (code, text, _) = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]);
    println!("PROBE brief: {code:?} brief {} bytes, answer {} bytes, {} lines\n{}", std::fs::metadata(&b).unwrap().len(), text.len(), text.lines().count(), text.chars().take(2500).collect::<String>());
}

#[test]
fn probe_4_body() {
    let d = folder("body");
    std::fs::create_dir_all(root().join("seen")).unwrap();
    let cuts = "-1.3 0.3 0.3, -0.5 1.1 0.9, 0.4 1 1.2 0.2, 1.3 0 0 0.3";
    let film = format!("<film width=\"640\" height=\"360\" fps=\"10\"><scene duration=\"2s\"><world light=\"soft\" camera=\"2 3 7\" look=\"0 0.8 0\"><mesh shape=\"plane\" size=\"12\" color=\"#ddd\"/><mesh shape=\"body\" cuts=\"{cuts}\" pos=\"-2.2 1 0\" color=\"#c33\" glass=\"water\"/><mesh shape=\"body\" cuts=\"{cuts}\" pos=\"0.4 1 0\" size=\"{{0.5+t*0.4}}\" color=\"#3a6\" surface=\"wood\"/><mesh shape=\"body\" cuts=\"0 0 0, 0.6 1 1, 1.2 0 0\" round=\"0\" pos=\"2 1 0\" turn=\"0 0 90\" color=\"#36c\" glass=\"1\"/></world></scene></film>");
    let f = d.join("f.html");
    std::fs::write(&f, film).unwrap();
    let (code, text, _) = run(&["check", f.to_str().unwrap()]);
    println!("PROBE body check: {code:?}\n{text}");
    let out = root().join("seen/body.png");
    let (code, text, s) = run(&["still", f.to_str().unwrap(), "--at", "1.5", "--big", "-o", out.to_str().unwrap()]);
    println!("PROBE body still: {code:?} {s:.1} s\n{text}");
    let many: Vec<String> = (0..4000).map(|i| format!("{} 1 1", i as f32 * 0.001)).collect();
    std::fs::write(&f, format!("<film width=\"320\" height=\"180\" fps=\"10\"><scene duration=\"1s\"><world><mesh shape=\"body\" detail=\"256\" cuts=\"{}\"/></world></scene></film>", many.join(", "))).unwrap();
    let (code, text, s) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", d.join("m.png").to_str().unwrap()]);
    println!("PROBE body 4000 cuts: {code:?} {s:.1} s\n{}", text.chars().take(600).collect::<String>());
}
