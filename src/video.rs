use std::{fs, path::Path, process::Command};

const LADDER: [(u32, u32); 6] = [(2160, 16000), (1440, 9000), (1080, 6000), (720, 3000), (540, 2000), (360, 800)];
const SEGMENT: u32 = 6;
const KEY: u32 = 2;

struct Variant {
    folder: String,
    size: (u32, u32),
    peak: u64,
    average: u64,
    codec: String,
}

fn sizes((w, h): (u32, u32)) -> Vec<(u32, u32, u32)> {
    let short = w.min(h);
    let most = |side: u32| LADDER.iter().rev().find(|l| l.0 >= side).map_or(LADDER[0].1, |l| l.1);
    let even = |v: u32| ((v as f64 / 2.0).round() as u32 * 2).max(2);
    let lower = LADDER.iter().filter(|l| l.0 < short && l.0 <= 1080).map(|l| {
        let k = l.0 as f64 / short as f64;
        (even((w as f64 * k) as u32), even((h as f64 * k) as u32), l.1)
    });
    std::iter::once((w, h, most(short))).chain(lower).collect()
}

fn avc(init: &[u8]) -> Option<String> {
    let at = init.windows(4).position(|w| w == b"avcC")? + 5;
    let p = init.get(at..at + 3)?;
    Some(format!("avc1.{:02x}{:02x}{:02x}", p[0], p[1], p[2]))
}

fn rates(folder: &Path) -> Result<(u64, u64), String> {
    let list = fs::read_to_string(folder.join("index.m3u8")).map_err(|e| e.to_string())?;
    let (mut peak, mut bits, mut seconds, mut long) = (0.0f64, 0.0, 0.0, 0.0);
    for line in list.lines() {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            long = rest.trim_end_matches(',').parse::<f64>().map_err(|e| e.to_string())?;
        } else if !line.starts_with('#') && !line.is_empty() {
            let size = fs::metadata(folder.join(line)).map_err(|e| e.to_string())?.len() as f64 * 8.0;
            peak = peak.max(size / long.max(0.5));
            bits += size;
            seconds += long;
        }
    }
    if seconds <= 0.0 {
        return Err("a playlist has no segments".into());
    }
    let average = bits / seconds;
    Ok((peak.max(average).ceil() as u64, average.ceil() as u64))
}

fn master(variants: &[Variant], fps: u32, sound: bool) -> String {
    let mut out = String::from("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n");
    for v in variants {
        let audio = if sound { ",mp4a.40.2" } else { "" };
        out += &format!("#EXT-X-STREAM-INF:BANDWIDTH={},AVERAGE-BANDWIDTH={},RESOLUTION={}x{},FRAME-RATE={:.3},CODECS=\"{}{audio}\"\n{}/index.m3u8\n", v.peak, v.average, v.size.0, v.size.1, fps as f64, v.codec, v.folder);
    }
    out
}

pub fn stream(source: &Path, beside: &Path, name: &str, playlist: &Path, size: (u32, u32), fps: u32, sound: bool) -> Result<(), String> {
    let source = std::path::absolute(source).map_err(|e| e.to_string())?;
    let mut variants = vec![];
    for (w, h, most) in sizes(size) {
        let folder = format!("{name}-{}p", w.min(h));
        let to = beside.join(&folder);
        fs::create_dir_all(&to).map_err(|e| format!("can't make {}: {e}", to.display()))?;
        let (scale, cap, room, keys) = (format!("scale={w}:{h}:flags=bicubic,setsar=1"), format!("{most}k"), format!("{}k", most * 2), (fps * KEY).to_string());
        let mut run = Command::new("ffmpeg");
        run.current_dir(&to).args(["-hide_banner", "-loglevel", "error", "-y", "-i"]).arg(&source);
        run.args(["-map", "0:v", "-vf", &scale, "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-maxrate", &cap, "-bufsize", &room, "-profile:v", "high", "-pix_fmt", "yuv420p", "-g", &keys, "-keyint_min", &keys, "-sc_threshold", "0"]);
        run.args(["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv"]);
        if sound {
            run.args(["-map", "0:a", "-c:a", "aac", "-ac", "2", "-b:a", "128k"]);
        }
        run.args(["-f", "hls", "-hls_time", &SEGMENT.to_string(), "-hls_playlist_type", "vod", "-hls_segment_type", "fmp4", "-hls_flags", "independent_segments", "-hls_fmp4_init_filename", "init.mp4", "-hls_segment_filename"]);
        run.args(["part%04d.m4s", "index.m3u8"]);
        if !run.status().map_err(|e| e.to_string())?.success() {
            return Err("ffmpeg could not cut the film into segments. Is the disk full?".into());
        }
        let (peak, average) = rates(&to)?;
        let codec = fs::read(to.join("init.mp4")).ok().and_then(|d| avc(&d)).ok_or("the first segment has no H.264 description")?;
        variants.push(Variant { folder, size: (w, h), peak, average, codec });
    }
    fs::write(playlist, master(&variants, fps, sound)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_steps_down_from_the_size_of_the_film() {
        assert_eq!(sizes((1080, 1920)), [(1080, 1920, 6000), (720, 1280, 3000), (540, 960, 2000), (360, 640, 800)]);
        assert_eq!(sizes((2160, 3840)).len(), 5);
        assert_eq!(sizes((320, 568)), [(320, 568, 800)]);
        assert_eq!(avc(b"....avcC\x01\x64\x00\x28"), Some("avc1.640028".into()));
    }
}
