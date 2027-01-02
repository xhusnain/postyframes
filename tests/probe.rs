#[test]
fn probe_time_of_the_backdrop() {
    let mut out = String::new();
    for round in 0..3 {
        for way in ["PF_NONE", "PF_ROUGH", "PF_FINE"] {
            let o = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["check", "tests/probe_city.html"]).env(way, "1").output().unwrap();
            let text = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
            out += &format!("TIME {round} {way} {}\n", text.lines().find(|l| l.contains("checked in")).unwrap_or(""));
        }
    }
    panic!("{out}");
}
