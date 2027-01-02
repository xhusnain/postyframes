#[test]
fn probe_places_rough_and_fine() {
    let mut out = String::new();
    for name in ["meadow", "forest", "city"] {
        for (cam, shot) in [("fov=\"34\" camera=\"0 3 12\" look=\"0 3 0\"", ""), ("fov=\"34\"", "<shot on=\"car\" move=\"approach\" by=\"24\" angle=\"-28\" height=\"9\" clear=\"top 28%\" fill=\"0.95\"/>")] {
            let film = format!("<film width=\"1080\" height=\"1920\" fps=\"30\"><scene duration=\"6s\" style=\"padding: 0px\"><world light=\"day\" {cam} style=\"position: absolute; inset: 0px\"><set name=\"{name}\"/><thing name=\"car\" id=\"car\" pos=\"0 0 0\"/>{shot}</world></scene></film>");
            let f = std::env::temp_dir().join(format!("pb-{name}.html"));
            std::fs::write(&f, film).unwrap();
            for way in ["PB_NONE", "PB_ROUGH", "PB_FINE"] {
                let o = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("check").arg(&f).env(way, "1").output().unwrap();
                let err = String::from_utf8_lossy(&o.stderr).into_owned();
                let text = String::from_utf8_lossy(&o.stdout).into_owned() + &err;
                let ms: Vec<f64> = err.lines().filter_map(|l| l.split("BACK ").nth(1)?.trim().parse().ok()).collect();
                let warned: Vec<&str> = text.lines().filter(|l| l.starts_with("warning hollow") || l.starts_with("warning lopsided") || l.starts_with("error")).map(|l| &l[..l.len().min(110)]).collect();
                out += &format!("PLACE {name} {} {way} calls {} total {:.0} ms max {:.1} warned {:?}\n", if shot.is_empty() { "camera" } else { "shot" }, ms.len(), ms.iter().sum::<f64>(), ms.iter().copied().fold(0.0, f64::max), warned);
            }
        }
    }
    panic!("{out}");
}
