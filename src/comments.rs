use crate::film::Film;
use crate::review;
use serde_json::{Value, json};
use std::path::Path;

const MOST: usize = 200;
const NAME: usize = 60;
const LARGE: u64 = 1 << 20;

pub fn mark(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())[..6].iter().map(|b| format!("{b:02x}")).collect()
}

fn read(what: &str) -> Result<Value, String> {
    let wrong = |m: &str| format!("{m}. Give the whole link that the person sent back (with the part after #c=), or the file the page saved, like film-comments.json");
    let text = match what.split_once("#c=") {
        Some((_, code)) => {
            let code: String = code.split(['&', ' ']).next().unwrap_or("").trim().to_string();
            let bytes = crate::lottie::base64(&code).filter(|b| !b.is_empty()).ok_or_else(|| wrong("the comments in this link can't be read, it was probably cut"))?;
            String::from_utf8(bytes).map_err(|_| wrong("the comments in this link can't be read, it was probably cut"))?
        }
        None if what.starts_with("http://") || what.starts_with("https://") => return Err(wrong("this link holds no comments")),
        None => {
            let size = std::fs::metadata(what).map_err(|e| wrong(&format!("can't read {what}: {e}")))?.len();
            if size > LARGE {
                return Err(wrong(&format!("{what} is too large for comments")));
            }
            std::fs::read_to_string(what).map_err(|e| wrong(&format!("can't read {what}: {e}")))?
        }
    };
    let all: Value = serde_json::from_str(&text).map_err(|_| wrong("these comments can't be read, they were probably cut"))?;
    if all["postyframes"] != "comments" || !all["notes"].is_array() {
        return Err(wrong("these are not comments of a PostyFrames page"));
    }
    Ok(all)
}

pub fn add(path: &Path, film: &Film, what: &str) -> Result<String, String> {
    let all = read(what)?;
    let side = |i: usize, own: f64| all["size"][i].as_f64().filter(|v| *v >= 1.0).map_or(1.0, |v| own / v);
    let (wide, high) = (side(0, film.w as f64), side(1, film.h as f64));
    let have: Vec<Value> = review::read(path)?.and_then(|v| v["notes"].as_array().cloned()).unwrap_or_default();
    let list = all["notes"].as_array().map_or(&[][..], |l| l);
    let (mut new, mut old, mut bad) = (vec![], 0, vec![]);
    for (i, n) in list.iter().take(MOST).enumerate() {
        let text = review::clean(n["text"].as_str().unwrap_or(""));
        let by = review::line(&review::clean(n["by"].as_str().unwrap_or("")), NAME);
        let at = n["at"].as_f64().unwrap_or(-1.0);
        if have.iter().any(|h| h["text"] == text.as_str() && h["by"].as_str().unwrap_or("") == by && h["sent"].as_f64().is_some_and(|t| (t - at).abs() < 0.002)) {
            old += 1;
            continue;
        }
        let mut ask = json!({"text": text, "t": at, "by": by, "sent": at});
        if let (Some(x), Some(y)) = (n["x"].as_f64(), n["y"].as_f64()) {
            let (x, y) = (x * wide, y * high);
            ask["x"] = json!(x);
            ask["y"] = json!(y);
            if let Some(s) = review::under(film, review::spots(film, at.clamp(0.0, film.dur - 0.001)), x, y).first() {
                ask["key"] = json!(s.key);
            }
        }
        match review::add(path, Some(film), &ask) {
            Ok(n) => new.push(n),
            Err((_, m)) => bad.push(format!("comment {} was left out: {m}", i + 1)),
        }
    }
    let mut out = vec![format!("{} taken over{}", crate::stale::count(new.len(), "new comment"), if old > 0 { format!(", {old} here already") } else { String::new() })];
    if list.len() > MOST {
        bad.push(format!("only the first {MOST} of {} were read", list.len()));
    }
    out.extend(bad);
    let now = std::fs::read_to_string(path).map(|t| mark(&t)).unwrap_or_default();
    if !new.is_empty() && all["film"].as_str().is_some_and(|f| !f.is_empty() && f != now) {
        out.push("The film has changed since this page was made. What stands under each point is told as it is now".into());
    }
    Ok(out.join("\n"))
}
