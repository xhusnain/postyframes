use std::process::Command;

fn run(args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output().unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}

#[test]
fn probe_city_draft() {
    let d = std::env::temp_dir().join(format!("pf-probe-city-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for (k, words) in [("bare", ""), ("words", "Words: \"The city stays up\"\n")] {
        let brief = d.join(format!("{k}.md"));
        std::fs::write(&brief, format!("# 3D\n\n## 1. night\nLength: 6 s. Size: 1080 x 1920.\nA red car stands in the city at night. The camera goes slowly around it.\n{words}")).unwrap();
        let film = d.join(format!("{k}.html"));
        println!("{}", run(&["start", brief.to_str().unwrap(), "--film", "1", "-o", film.to_str().unwrap()]));
        println!("FILMSTART {k}\n{}\nFILMEND", std::fs::read_to_string(&film).unwrap_or_default());
        println!("{}", run(&["check", film.to_str().unwrap()]));
        println!("{}", run(&["facts", film.to_str().unwrap(), "--at", "3"]));
    }
    panic!("probe");
}

#[test]
fn probe_inline_words() {
    let d = std::env::temp_dir().join(format!("pf-probe-inline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("frames")).unwrap();
    std::fs::create_dir_all(d.join("react/src")).unwrap();
    std::fs::write(d.join("frames/index.html"), r##"<html><head><style>body { margin: 0 } #root { width: 640px; height: 360px; background: #101820; color: #ffffff; position: relative } .say { position: absolute; left: 40px; top: 60px; width: 560px; font-size: 40px } .card { position: absolute; left: 40px; top: 200px; width: 560px; font-size: 40px; text-align: center } b { color: #ffd166 } span { color: #6ee7b7 }</style></head><body><div id="root" data-composition-id="main" data-width="640" data-height="360" data-duration="2"><div class="say">Get <b>20 <i>percent</i></b> off <span>today</span></div><div class="card">
  Get <b>20 <i>percent</i></b>
  off <span>today</span>
</div></div></body></html>"##).unwrap();
    std::fs::write(d.join("react/package.json"), r#"{"dependencies":{"remotion":"4.0.0"}}"#).unwrap();
    std::fs::write(d.join("react/src/Root.tsx"), r#"import {Composition} from "remotion";
import {Ad} from "./Ad";
export const Root: React.FC = () => <Composition id="Ad" component={Ad} width={640} height={360} fps={30} durationInFrames={60} />;
"#).unwrap();
    std::fs::write(d.join("react/src/Ad.tsx"), r##"import React from "react";
import {AbsoluteFill} from "remotion";
export const Ad: React.FC = () => <AbsoluteFill style={{backgroundColor: "#101820", color: "#ffffff", fontSize: 40, padding: 40}}>
  <div style={{width: 560}}>Get <b style={{color: "#ffd166"}}>20 <i>percent</i></b> off <span style={{color: "#6ee7b7"}}>today</span></div>
  <div style={{width: 560, textAlign: "center", marginTop: 80}}>
    Get <b>20 <i>percent</i></b>{" "}
    off <span>today</span>
  </div>
</AbsoluteFill>;
"##).unwrap();
    for k in ["frames", "react"] {
        let film = d.join(format!("{k}.html"));
        println!("{}", run(&["start", d.join(k).to_str().unwrap(), "-o", film.to_str().unwrap()]));
        println!("FILMSTART {k}\n{}\nFILMEND", std::fs::read_to_string(&film).unwrap_or_default());
        println!("{}", run(&["check", film.to_str().unwrap()]));
        println!("{}", run(&["facts", film.to_str().unwrap(), "--at", "1"]));
    }
    panic!("probe");
}
