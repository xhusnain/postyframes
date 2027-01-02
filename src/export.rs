use crate::beat::MARK;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, MutexGuard},
};

#[derive(Default)]
struct Now {
    child: Option<Child>,
    busy: bool,
    stopped: bool,
    line: String,
    fail: String,
    out: Option<PathBuf>,
    ready: bool,
}

#[derive(Default, Clone)]
pub struct Export(Arc<Mutex<Now>>);

fn free(film: &Path) -> PathBuf {
    let stem = film.file_stem().map_or("film".into(), |s| s.to_string_lossy().to_string());
    (1..).map(|n| film.with_file_name(if n == 1 { format!("{stem}.mp4") } else { format!("{stem}-{n}.mp4") })).find(|p| !p.exists()).unwrap_or_else(|| film.with_extension("mp4"))
}

impl Export {
    fn hold(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn told(&self) -> Value {
        let n = self.hold();
        let size = n.out.as_ref().filter(|_| n.ready).and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
        json!({"busy": n.busy, "line": n.line, "error": n.fail, "ready": size.is_some(), "size": size, "name": n.out.as_ref().and_then(|p| p.file_name()).map(|f| f.to_string_lossy()), "path": n.out.as_ref().map(|p| p.to_string_lossy())})
    }

    pub fn video(&self) -> Option<(String, Vec<u8>)> {
        let p = Some(self.hold()).filter(|n| n.ready)?.out.clone()?;
        Some((p.file_name()?.to_string_lossy().to_string(), std::fs::read(p).ok()?))
    }

    pub fn stop(&self) {
        let mut n = self.hold();
        n.stopped = n.busy;
        if let Some(c) = n.child.as_mut() {
            let _ = c.kill();
        }
    }

    pub fn start(&self, film: &Path, size: Option<(u32, u32)>) -> Result<(), String> {
        let mut n = self.hold();
        if n.busy {
            return Ok(());
        }
        let film = std::fs::canonicalize(film).map_err(|e| format!("the film can't be opened: {e}"))?;
        let out = n.out.clone().unwrap_or_else(|| free(&film));
        let mut c = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        c.arg("render").arg(&film).arg("-o").arg(&out).env("PF_BEAT", "0.5").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        if let Some((w, h)) = size {
            c.arg("--size").arg(format!("{w}x{h}"));
        }
        let mut child = c.spawn().map_err(|e| format!("the export could not be started: {e}"))?;
        let pipe = child.stderr.take();
        *n = Now { child: Some(child), busy: true, out: Some(out), ..Now::default() };
        drop(n);
        let me = self.clone();
        std::thread::spawn(move || me.follow(pipe));
        Ok(())
    }

    fn follow(&self, pipe: Option<impl Read>) {
        let mut last = String::new();
        for l in pipe.into_iter().flat_map(|p| BufReader::new(p).split(b'\n')).map_while(Result::ok) {
            let l = String::from_utf8_lossy(&l).trim().to_string();
            match l.strip_prefix(MARK) {
                Some(t) => self.hold().line = t.to_string(),
                None if !l.is_empty() && !crate::render::passing(&l) => last = l,
                None => {}
            }
        }
        let child = self.hold().child.take();
        let good = child.is_some_and(|mut c| c.wait().is_ok_and(|s| s.success()));
        let mut n = self.hold();
        n.busy = false;
        n.ready = good && !n.stopped;
        if !good {
            n.fail = if n.stopped { "Stopped. Nothing was exported".into() } else if last.is_empty() { "The export stopped without a word. Try again: it goes on from what is finished".into() } else { last };
        }
    }
}
