#[test]
fn probe_kept_scenery() {
    let mut films: Vec<(String, std::path::PathBuf)> = vec![("draft".into(), "tests/probe_city.html".into())];
    let mut add = |name: &str, cam: &str, inside: &str, shot: &str| {
        let film = format!("<film width=\"1080\" height=\"1920\" fps=\"30\"><scene duration=\"6s\" style=\"padding: 0px\"><world light=\"day\" {cam} style=\"position: absolute; inset: 0px\">{inside}<thing name=\"car\" id=\"car\" pos=\"0 0 0\"/>{shot}</world></scene></film>");
        let f = std::env::temp_dir().join(format!("pb-{name}.html"));
        std::fs::write(&f, film).unwrap();
        films.push((name.to_string(), f));
    };
    let still = "fov=\"34\" camera=\"0 3 12\" look=\"0 3 0\"";
    let shot = "<shot on=\"car\" move=\"approach\" by=\"24\" angle=\"-28\" height=\"9\" clear=\"top 28%\" fill=\"0.95\"/>";
    for set in ["city", "meadow", "forest"] {
        add(&format!("{set}-still"), still, &format!("<set name=\"{set}\"/>"), "");
        add(&format!("{set}-shot"), "fov=\"34\"", &format!("<set name=\"{set}\"/>"), shot);
    }
    add("sphere", still, "<group scenery=\"on\"><mesh shape=\"sphere\" size=\"3.8 3.8 3.8\" pos=\"0 3.4 -1\"/></group>", "");
    add("firs", still, "<group scenery=\"on\"><mesh shape=\"fir\" size=\"1.6 4.5 1.6\" pos=\"-1.3 1.6 -1\"/><mesh shape=\"fir\" size=\"1.6 5 1.6\" pos=\"0 1.6 -1\"/><mesh shape=\"fir\" size=\"1.6 4.5 1.6\" pos=\"1.3 1.6 -1\"/></group>", "");
    let mut out = String::new();
    for (name, f) in &films {
        for way in ["PB_SAME", "PB_NONE", "PB_OLD", "PB_FULL", "PB_STAGED", "PB_ROUGH", "PB_NONE", "PB_OLD", "PB_FULL", "PB_STAGED", "PB_ROUGH", "PB_NONE", "PB_OLD", "PB_FULL", "PB_STAGED", "PB_ROUGH"] {
            let o = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("check").arg(f).env(way, "1").output().unwrap();
            let err = String::from_utf8_lossy(&o.stderr).into_owned();
            let text = String::from_utf8_lossy(&o.stdout).into_owned() + &err;
            let ms: Vec<f64> = err.lines().filter_map(|l| l.split("BACK ").nth(1)?.trim().parse().ok()).collect();
            let (same, not) = (err.matches("SAME true").count(), err.matches("SAME false").count());
            let checked = text.split("checked in ").nth(1).and_then(|l| l.split(" ms").next()).unwrap_or("?");
            let warned: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix("warning ")).map(|l| l.split(' ').next().unwrap()).collect();
            out += &format!("PROBE {name} {way} check {checked} calls {} back {:.0} same {same} differ {not} {warned:?}\n", ms.len(), ms.iter().sum::<f64>());
        }
    }
    panic!("{out}");
}
