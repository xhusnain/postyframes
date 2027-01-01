use serde_json::{Value, json};
use std::collections::HashMap;

const MESHOPT: &str = "EXT_meshopt_compression";
const SMALL: &str = "KHR_mesh_quantization";
const WEBP: &str = "EXT_texture_webp";
const MOST: usize = 1 << 29;

fn whole(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok())
}

fn uses(doc: &Value, name: &str) -> bool {
    doc["extensionsUsed"].as_array().is_some_and(|a| a.iter().any(|x| x == name))
}

fn zigzag(v: u8) -> u8 {
    if v & 1 != 0 { !(v >> 1) } else { v >> 1 }
}

fn group(data: &mut &[u8], mode: u8) -> Option<[u8; 16]> {
    let mut out = [0u8; 16];
    if mode == 0 {
        return Some(out);
    }
    if mode == 3 {
        let (now, rest) = data.split_at_checked(16)?;
        out.copy_from_slice(now);
        *data = rest;
        return Some(out);
    }
    let bits = if mode == 1 { 2 } else { 4 };
    let (packed, rest) = data.split_at_checked(2 * bits)?;
    let full = (1u8 << bits) - 1;
    let each = 8 / bits;
    let mut more = rest.iter();
    for (i, o) in out.iter_mut().enumerate() {
        let v = packed[i / each] >> (8 - bits * (i % each + 1)) & full;
        *o = if v == full { *more.next()? } else { v };
    }
    *data = more.as_slice();
    Some(out)
}

fn attributes(data: &[u8], count: usize, stride: usize) -> Option<Vec<u8>> {
    if stride == 0 || stride > 256 || !stride.is_multiple_of(4) || data.first() != Some(&0xa0) || data.len() < 1 + stride.max(32) {
        return None;
    }
    let mut last = data[data.len() - stride..].to_vec();
    let mut rest = &data[1..data.len() - stride.max(32)];
    let most = ((8192 / stride) & !15).min(256);
    let mut out = vec![0u8; count * stride];
    for block in out.chunks_mut(most * stride) {
        let many = block.len() / stride;
        let groups = many.div_ceil(16);
        for (k, was) in last.iter_mut().enumerate() {
            let (head, after) = rest.split_at_checked(groups.div_ceil(4))?;
            rest = after;
            for g in 0..groups {
                for (i, d) in group(&mut rest, head[g / 4] >> (2 * (g % 4)) & 3)?.into_iter().enumerate() {
                    if let Some(o) = block.get_mut((g * 16 + i) * stride + k).filter(|_| g * 16 + i < many) {
                        *was = was.wrapping_add(zigzag(d));
                        *o = *was;
                    }
                }
            }
        }
    }
    rest.is_empty().then_some(out)
}

fn number(data: &mut &[u8]) -> Option<u32> {
    let mut out = 0u32;
    for i in 0..5 {
        let (b, rest) = data.split_first()?;
        *data = rest;
        out |= u32::from(b & 127).checked_shl(7 * i)?;
        if b & 128 == 0 {
            return Some(out);
        }
    }
    None
}

struct Recent<T: Copy, const N: usize>([T; N], usize);

impl<T: Copy, const N: usize> Recent<T, N> {
    fn push(&mut self, v: T) {
        self.0[self.1 % N] = v;
        self.1 += 1;
    }

    fn at(&self, back: usize) -> T {
        self.0[(self.1 + 2 * N - 1 - back) % N]
    }
}

fn triangles(data: &[u8], count: usize) -> Option<Vec<u32>> {
    if !count.is_multiple_of(3) || data.first() != Some(&0xe1) || data.len() < 17 + count / 3 {
        return None;
    }
    let (codes, rest) = data[1..data.len() - 16].split_at(count / 3);
    let table = &data[data.len() - 16..];
    let mut rest = rest;
    let (mut next, mut last) = (0u32, 0u32);
    let mut edges = Recent([(0u32, 0u32); 16], 0);
    let mut points = Recent([0u32; 16], 0);
    let mut out = Vec::with_capacity(count);
    let far = |rest: &mut &[u8], last: &mut u32| {
        let v = number(rest)?;
        *last = last.wrapping_add(if v & 1 != 0 { !(v >> 1) } else { v >> 1 });
        Some(*last)
    };
    let new = |next: &mut u32| {
        *next = next.wrapping_add(1);
        next.wrapping_sub(1)
    };
    for code in codes {
        let (x, y) = (code >> 4, code & 15);
        if x < 15 {
            let (a, b) = edges.at(x as usize);
            let c = match y {
                0 => new(&mut next),
                1..13 => points.at(y as usize),
                13 | 14 => {
                    last = if y == 13 { last.wrapping_sub(1) } else { last.wrapping_add(1) };
                    last
                }
                _ => far(&mut rest, &mut last)?,
            };
            edges.push((c, b));
            edges.push((a, c));
            if !(1..13).contains(&y) {
                points.push(c);
            }
            out.extend([a, b, c]);
            continue;
        }
        let pair = if y < 14 {
            table[y as usize]
        } else {
            let (b, after) = rest.split_first()?;
            rest = after;
            if *b == 0 {
                next = 0;
            }
            *b
        };
        let a = if y == 15 { far(&mut rest, &mut last)? } else { new(&mut next) };
        let before = Recent(points.0, points.1);
        let mut one = |z: u8| match z {
            0 => Some((new(&mut next), true)),
            15 if y >= 14 => Some((far(&mut rest, &mut last)?, true)),
            z => Some((before.at(z as usize - 1), false)),
        };
        let (b, c) = (one(pair >> 4)?, one(pair & 15)?);
        edges.push((b.0, a));
        edges.push((c.0, b.0));
        edges.push((a, c.0));
        points.push(a);
        for p in [b, c].into_iter().filter(|p| p.1) {
            points.push(p.0);
        }
        out.extend([a, b.0, c.0]);
    }
    rest.is_empty().then_some(out)
}

fn indices(data: &[u8], count: usize) -> Option<Vec<u32>> {
    if data.first() != Some(&0xd1) || data.len() < 5 + count {
        return None;
    }
    let mut rest = &data[1..data.len() - 4];
    let mut last = [0u32; 2];
    let out = (0..count).map(|_| {
        let v = number(&mut rest)?;
        let base = &mut last[(v & 1) as usize];
        *base = base.wrapping_add(if v & 2 != 0 { !(v >> 2) } else { v >> 2 });
        Some(*base)
    }).collect::<Option<Vec<_>>>()?;
    rest.is_empty().then_some(out)
}

fn round(v: f32, most: f32) -> f32 {
    (v * most).round().clamp(-most, most)
}

fn filtered(data: &mut [u8], name: &str, stride: usize) -> Option<()> {
    let short = |b: &[u8], i: usize| f32::from(i16::from_le_bytes([b[i * 2], b[i * 2 + 1]]));
    match name {
        "NONE" => {}
        "OCTAHEDRAL" if stride == 4 || stride == 8 => {
            for e in data.chunks_exact_mut(stride) {
                let v: [f32; 3] = std::array::from_fn(|i| if stride == 4 { f32::from(e[i] as i8) } else { short(e, i) });
                let (x, y) = (v[0] / v[2], v[1] / v[2]);
                let z = 1.0 - x.abs() - y.abs();
                let t = z.min(0.0);
                let (x, y) = (x - t.copysign(x), y - t.copysign(y));
                let long = (x * x + y * y + z * z).sqrt();
                for (i, v) in [x, y, z].into_iter().enumerate() {
                    if stride == 4 {
                        e[i] = round(v / long, 127.0) as i8 as u8;
                    } else {
                        e[i * 2..i * 2 + 2].copy_from_slice(&(round(v / long, 32767.0) as i16).to_le_bytes());
                    }
                }
            }
        }
        "QUATERNION" if stride == 8 => {
            for e in data.chunks_exact_mut(8) {
                let tail = i16::from_le_bytes([e[6], e[7]]);
                let one = f32::from(tail | 3) * 2.0_f32.sqrt();
                let [x, y, z]: [f32; 3] = std::array::from_fn(|i| short(e, i) / one);
                let w = (1.0 - x * x - y * y - z * z).max(0.0).sqrt();
                let most = (tail & 3) as usize;
                for (i, v) in [(1, x), (2, y), (3, z), (0, w)] {
                    let k = (most + i) % 4 * 2;
                    e[k..k + 2].copy_from_slice(&(round(v, 32767.0) as i16).to_le_bytes());
                }
            }
        }
        "EXPONENTIAL" if stride.is_multiple_of(4) => {
            for e in data.as_chunks_mut::<4>().0 {
                let v = i32::from_le_bytes(*e);
                *e = (2.0_f32.powi((v >> 24).clamp(-100, 100)) * (v << 8 >> 8) as f32).to_le_bytes();
            }
        }
        _ => return None,
    }
    Some(())
}

fn section<'a>(buffers: &'a [Vec<u8>], v: &Value) -> Option<&'a [u8]> {
    let from = whole(&v["byteOffset"]).unwrap_or(0);
    buffers.get(whole(&v["buffer"])?)?.get(from..from.checked_add(whole(&v["byteLength"])?)?)
}

fn view(buffers: &[Vec<u8>], v: &Value) -> Result<Vec<u8>, String> {
    let e = &v["extensions"][MESHOPT];
    if !e.is_object() {
        return section(buffers, v).map(<[u8]>::to_vec).ok_or("a part of it is missing".into());
    }
    let (count, stride) = whole(&e["count"]).zip(whole(&e["byteStride"])).filter(|(c, s)| c.checked_mul(*s).is_some_and(|n| n <= MOST)).ok_or("a packed part of it has no size")?;
    let data = section(buffers, e).ok_or("a packed part of it is missing")?;
    let wide = |all: Vec<u32>| match stride {
        2 => all.into_iter().map(|v| u16::try_from(v).ok().map(u16::to_le_bytes)).collect::<Option<Vec<_>>>().map(|v| v.concat()),
        4 => Some(all.into_iter().flat_map(u32::to_le_bytes).collect()),
        _ => None,
    };
    match e["mode"].as_str().unwrap_or("") {
        "ATTRIBUTES" => attributes(data, count, stride).and_then(|mut b| filtered(&mut b, e["filter"].as_str().unwrap_or("NONE"), stride).map(|()| b)),
        "TRIANGLES" => triangles(data, count).and_then(wide),
        "INDICES" => indices(data, count).and_then(wide),
        _ => None,
    }.ok_or("a part packed with meshopt is damaged or of a kind that is not known here".into())
}

fn size_of(kind: u64) -> usize {
    match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 }
}

fn value(b: &[u8], kind: u64, unit: bool) -> Option<f32> {
    let (v, most) = match kind {
        5120 => (f32::from(*b.first()? as i8), 127.0),
        5121 => (f32::from(*b.first()?), 255.0),
        5122 => (f32::from(i16::from_le_bytes(*b.first_chunk()?)), 32767.0),
        5123 => (f32::from(u16::from_le_bytes(*b.first_chunk()?)), 65535.0),
        5125 => (u32::from_le_bytes(*b.first_chunk()?) as f32, f32::MAX),
        _ => return b.first_chunk().map(|b| f32::from_le_bytes(*b)),
    };
    Some(if unit { (v / most).max(-1.0) } else { v })
}

fn floats(a: &Value, views: &[Value], parts: &[Vec<u8>]) -> Option<(Vec<f32>, usize)> {
    let wide = match a["type"].as_str()? { "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, _ => return None };
    let (kind, unit, count) = (a["componentType"].as_u64()?, a["normalized"] == true, whole(&a["count"])?);
    if count.checked_mul(wide * 4)? > MOST {
        return None;
    }
    let step = size_of(kind);
    let read = |v: &Value, from: usize, i: usize, k: usize, packed: bool| {
        let at = whole(&v["bufferView"])?;
        let stride = whole(&views.get(at)?["byteStride"]).filter(|_| !packed).unwrap_or(wide * step);
        value(parts.get(at)?.get(whole(&v["byteOffset"]).unwrap_or(0) + from + i * stride + k * step..)?, kind, unit)
    };
    let mut out = vec![0.0; count * wide];
    if a["bufferView"].is_u64() {
        for (n, o) in out.iter_mut().enumerate() {
            *o = read(a, 0, n / wide, n % wide, false)?;
        }
    }
    if let Some(s) = a["sparse"].as_object() {
        let (at, inner) = (&s["indices"], s["indices"]["componentType"].as_u64()?);
        let list = parts.get(whole(&at["bufferView"])?)?;
        for i in 0..whole(&s["count"])? {
            let b = list.get(whole(&at["byteOffset"]).unwrap_or(0) + i * size_of(inner)..)?;
            let n = match inner { 5121 => usize::from(*b.first()?), 5123 => usize::from(u16::from_le_bytes(*b.first_chunk()?)), _ => usize::try_from(u32::from_le_bytes(*b.first_chunk()?)).ok()? };
            for k in 0..wide {
                *out.get_mut(n * wide + k)? = read(&s["values"], 0, i, k, true)?;
            }
        }
    }
    Some((out, wide))
}

fn shapes(doc: &Value) -> Vec<usize> {
    let mut out = vec![];
    for p in doc["meshes"].as_array().into_iter().flatten().flat_map(|m| m["primitives"].as_array().into_iter().flatten()) {
        for set in std::iter::once(&p["attributes"]).chain(p["targets"].as_array().into_iter().flatten()) {
            for (name, a) in set.as_object().into_iter().flatten() {
                if ["POSITION", "NORMAL", "TANGENT"].contains(&name.as_str()) || name.starts_with("TEXCOORD_") {
                    out.extend(whole(a));
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn plain(mut doc: Value, buffers: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let mut views = doc["bufferViews"].as_array().cloned().unwrap_or_default();
    let mut parts = views.iter().map(|v| view(buffers, v)).collect::<Result<Vec<_>, _>>()?;
    for v in &mut views {
        if v["extensions"][MESHOPT].is_object() && v["byteStride"].is_null() && v["extensions"][MESHOPT]["mode"] == "ATTRIBUTES" {
            v["byteStride"] = v["extensions"][MESHOPT]["byteStride"].clone();
        }
    }
    let mut made: HashMap<usize, Value> = HashMap::new();
    for i in shapes(&doc) {
        let a = &doc["accessors"][i];
        if a["componentType"] == 5126 || !a.is_object() {
            continue;
        }
        let (all, wide) = floats(a, &views, &parts).ok_or("the numbers of its shape can't be read")?;
        let ends = |f: fn(f32, f32) -> f32| (0..wide).map(|k| all.iter().skip(k).step_by(wide).copied().reduce(f).unwrap_or(0.0)).collect::<Vec<_>>();
        made.insert(i, json!({"bufferView": parts.len(), "componentType": 5126, "count": a["count"], "type": a["type"], "min": ends(f32::min), "max": ends(f32::max)}));
        views.push(json!({}));
        parts.push(all.into_iter().flat_map(f32::to_le_bytes).collect());
    }
    for (i, a) in made {
        doc["accessors"][i] = a;
    }
    for i in doc.get_mut("images").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(b) = whole(&i["bufferView"]).and_then(|v| parts.get_mut(v)) else { continue };
        if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
            let seen = image::load_from_memory_with_format(b, image::ImageFormat::WebP).map_err(|e| format!("its WebP picture can't be read: {e}"))?;
            let mut png = std::io::Cursor::new(vec![]);
            seen.write_with_encoder(image::codecs::png::PngEncoder::new_with_quality(&mut png, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::NoFilter)).map_err(|e| e.to_string())?;
            *b = png.into_inner();
        }
        i["mimeType"] = json!(if b.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" });
    }
    for t in doc.get_mut("textures").and_then(Value::as_array_mut).into_iter().flatten() {
        if t["source"].is_null() && t["extensions"][WEBP]["source"].is_u64() {
            t["source"] = t["extensions"][WEBP]["source"].clone();
        }
        if let Some(e) = t.get_mut("extensions").and_then(Value::as_object_mut) {
            e.remove(WEBP);
        }
    }
    let mut bin: Vec<u8> = vec![];
    let views: Vec<Value> = views.iter().zip(&parts).map(|(v, b)| {
        bin.resize(bin.len().next_multiple_of(4), 0);
        let mut now = json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": b.len()});
        if v["byteStride"].is_u64() {
            now["byteStride"] = v["byteStride"].clone();
        }
        bin.extend_from_slice(b);
        now
    }).collect();
    bin.resize(bin.len().next_multiple_of(4), 0);
    doc["bufferViews"] = Value::Array(views);
    doc["buffers"] = json!([{"byteLength": bin.len()}]);
    for key in ["extensionsUsed", "extensionsRequired"] {
        if let Some(a) = doc.get_mut(key).and_then(Value::as_array_mut) {
            a.retain(|x| ![MESHOPT, SMALL, WEBP].iter().any(|n| x == n));
            if a.is_empty() && let Some(d) = doc.as_object_mut() {
                d.remove(key);
            }
        }
    }
    let mut text = doc.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let long = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| "it is larger than 4 GB".to_string());
    Ok([b"glTF".as_slice(), &2u32.to_le_bytes(), &long(28 + text.len() + bin.len())?, &long(text.len())?, b"JSON", &text, &long(bin.len())?, b"BIN\0", &bin].concat())
}

fn halves(b: &[u8]) -> Option<(Value, &[u8])> {
    let long = |at: usize| b.get(at..at + 4).and_then(|v| v.first_chunk()).map(|v| u32::from_le_bytes(*v) as usize);
    if b.get(..4) != Some(b"glTF") || long(4) != Some(2) {
        return None;
    }
    let text = long(12)?;
    let doc = serde_json::from_slice(b.get(20..20usize.checked_add(text)?)?).ok()?;
    Some((doc, long(20 + text).and_then(|n| b.get(28 + text..(28 + text).checked_add(n)?)).unwrap_or(&[])))
}

pub fn packed(doc: &Value) -> bool {
    [MESHOPT, SMALL, WEBP].iter().any(|n| uses(doc, n))
}

pub fn opened(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let Some((doc, bin)) = halves(&bytes).filter(|h| packed(&h.0)) else { return Ok(bytes) };
    let mut buffers = vec![vec![]; doc["buffers"].as_array().map_or(0, Vec::len)];
    if let Some(b) = buffers.first_mut() {
        *b = bin.to_vec();
    }
    plain(doc, &buffers)
}

fn spoken(uri: &str) -> String {
    let mut out = vec![];
    let mut rest = uri.as_bytes();
    while let [first, more @ ..] = rest {
        let code = (*first == b'%').then(|| more.get(..2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(code.unwrap_or(*first));
        rest = if code.is_some() { &more[2..] } else { more };
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn gathered(text: &[u8], src: &str, fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    let mut doc: Value = serde_json::from_slice(text).map_err(|e| format!("it is no glTF: {e}"))?;
    let near = src.replace('\\', "/");
    let near = near.rsplit_once('/').map_or("", |p| p.0);
    let get = |u: &str| {
        if let Some((_, code)) = u.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
            return crate::lottie::base64(code).ok_or("a part inside its text is not proper base64".to_string());
        }
        if u.contains(':') {
            return Err(format!("its part \"{u}\" is an address. Put the file next to the model and write only its name"));
        }
        let u = spoken(u);
        fetch(&if near.is_empty() { u } else { format!("{near}/{u}") })
    };
    let mut buffers = doc["buffers"].as_array().into_iter().flatten().map(|b| b["uri"].as_str().map_or(Ok(vec![]), get)).collect::<Result<Vec<_>, _>>()?;
    let mut views = doc["bufferViews"].as_array().cloned().unwrap_or_default();
    for i in doc.get_mut("images").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(b) = i["uri"].as_str().map(get).transpose()? else { continue };
        views.push(json!({"buffer": buffers.len(), "byteLength": b.len()}));
        buffers.push(b);
        *i = json!({"bufferView": views.len() - 1, "mimeType": "image/jpeg"});
    }
    doc["bufferViews"] = Value::Array(views);
    plain(doc, &buffers)
}

pub fn why(said: &str) -> Option<String> {
    let names: Vec<&str> = said.split('"').skip(1).step_by(2).filter(|n| said.contains(&format!("\"{n}\": Unsupported extension"))).collect();
    (!names.is_empty()).then(|| format!("the file is not broken, but it is packed in a way that is not read here: {}. Open it in Blender and export it as .glb without compression, or take another version of it. WebP pictures, {SMALL} and {MESHOPT} are read", names.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_of_deltas_is_read_as_the_format_says() {
        let mut data: &[u8] = &[0x17, 0x5f, 0xf0, 0xbc, 0x77, 0xa9, 0x21, 0x00, 0x34, 0xb5];
        let all = group(&mut data, 2).unwrap().map(|v| zigzag(v) as i8);
        assert_eq!(all, [-1, -4, -3, 26, -91, 0, -6, 6, -4, -4, 5, -5, 1, -1, 0, 0]);
        assert!(data.is_empty());
    }

    #[test]
    fn numbers_of_any_length_are_read_and_a_cut_one_is_refused() {
        for (bytes, want) in [(&[0x7f][..], Some(0x7f)), (&[0x81, 0x04], Some(0x201)), (&[0xff, 0xa0, 0x05], Some(0x1_507f)), (&[0x80], None)] {
            let mut b = bytes;
            assert_eq!(number(&mut b), want, "{bytes:?}");
        }
    }

    #[test]
    fn two_triangles_that_share_an_edge_come_back() {
        let table = [0x00, 0x76, 0x87, 0x56, 0x67, 0x78, 0xa9, 0x86, 0x65, 0x89, 0x68, 0x98, 0x01, 0x69, 0, 0];
        let packed = [&[0xe1, 0xf0, 0x10][..], &table].concat();
        assert_eq!(triangles(&packed, 6).unwrap(), [0, 1, 2, 2, 1, 3]);
        assert!(triangles(&packed[..10], 6).is_none() && triangles(&packed, 9).is_none());
    }

    #[test]
    fn filters_give_back_unit_directions_and_numbers() {
        let mut north = [0i8, 0, 127, 9].map(|v| v as u8);
        filtered(&mut north, "OCTAHEDRAL", 4).unwrap();
        assert_eq!(north.map(|v| v as i8), [0, 0, 127, 9]);
        let mut half = ((-1i32) << 24 | 3).to_le_bytes();
        filtered(&mut half, "EXPONENTIAL", 4).unwrap();
        assert_eq!(f32::from_le_bytes(half), 1.5);
        let mut still = [0i16, 0, 0, 2047].map(i16::to_le_bytes).concat();
        filtered(&mut still, "QUATERNION", 8).unwrap();
        assert_eq!(still, [0i16, 0, 0, 32767].map(i16::to_le_bytes).concat());
    }

    fn model(image: &str, parts: &[&[u8]]) -> Vec<u8> {
        let mut bin: Vec<u8> = vec![];
        let views: Vec<Value> = parts.iter().map(|p| {
            bin.resize(bin.len().next_multiple_of(4), 0);
            bin.extend_from_slice(p);
            json!({"buffer": 0, "byteOffset": bin.len() - p.len(), "byteLength": p.len()})
        }).collect();
        let mut doc = json!({
            "asset": {"version": "2.0"}, "extensionsUsed": [SMALL, WEBP, MESHOPT], "extensionsRequired": [SMALL, WEBP, MESHOPT],
            "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "indices": 2, "material": 0}]}],
            "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
            "textures": [{"extensions": {WEBP: {"source": 0}}}],
            "images": [serde_json::from_str::<Value>(image).unwrap()],
            "buffers": [{"byteLength": bin.len()}, {"byteLength": 6, "extensions": {MESHOPT: {"fallback": true}}}],
            "accessors": [
                {"bufferView": 0, "componentType": 5122, "normalized": true, "count": 3, "type": "VEC3"},
                {"bufferView": 1, "componentType": 5121, "normalized": true, "count": 3, "type": "VEC2"},
                {"bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR"}],
            "bufferViews": views,
        });
        doc["bufferViews"][0]["byteStride"] = json!(8);
        doc["bufferViews"][1]["byteStride"] = json!(4);
        let packed = doc["bufferViews"][2].clone();
        doc["bufferViews"][2] = json!({"buffer": 1, "byteLength": 6, "extensions": {MESHOPT: {"buffer": 0, "byteOffset": packed["byteOffset"], "byteLength": packed["byteLength"], "byteStride": 2, "count": 3, "mode": "TRIANGLES"}}});
        let mut text = doc.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        bin.resize(bin.len().next_multiple_of(4), 0);
        let long = |n: usize| (n as u32).to_le_bytes();
        [b"glTF".as_slice(), &long(2), &long(28 + text.len() + bin.len()), &long(text.len()), b"JSON", &text, &long(bin.len()), b"BIN\0", &bin].concat()
    }

    #[test]
    fn a_model_made_small_for_the_web_opens_with_its_shape_and_picture() {
        let places = [[-32767i16, 0, 0, 0], [32767, 0, 0, 0], [0, 16384, 0, 0]].concat().into_iter().flat_map(i16::to_le_bytes).collect::<Vec<_>>();
        let on = [0u8, 255, 0, 0, 255, 255, 0, 0, 128, 0, 0, 0];
        let corner = [&[0xe1, 0xf0][..], &[0; 16]].concat();
        let mut webp = std::io::Cursor::new(vec![]);
        image::RgbImage::from_pixel(4, 4, image::Rgb([200, 30, 40])).write_to(&mut webp, image::ImageFormat::WebP).unwrap();
        let glb = model(r#"{"bufferView": 3, "mimeType": "image/webp"}"#, &[&places, &on, &corner, webp.get_ref()]);
        assert!(gltf::import_slice(&glb).is_err());
        let (doc, buffers, images) = gltf::import_slice(opened(glb.clone()).unwrap()).unwrap();
        let shape = doc.meshes().next().unwrap().primitives().next().unwrap();
        let read = shape.reader(|b| Some(&buffers[b.index()].0));
        let at: Vec<[f32; 3]> = read.read_positions().unwrap().collect();
        assert!(at[0] == [-1.0, 0.0, 0.0] && at[1] == [1.0, 0.0, 0.0] && (at[2][1] - 0.5).abs() < 1e-4, "{at:?}");
        assert_eq!(read.read_indices().unwrap().into_u32().collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(read.read_tex_coords(0).unwrap().into_f32().next().unwrap(), [0.0, 1.0]);
        assert_eq!(images[0].pixels[..3], [200, 30, 40]);
        for cut in (20..glb.len()).step_by(7) {
            let mut bad = glb.clone();
            bad[cut] ^= 0x5a;
            let _ = opened(bad);
            let _ = opened(glb[..cut].to_vec());
        }
    }

    #[test]
    fn a_part_of_a_model_is_named_by_its_place_next_to_the_model() {
        let text = br#"{"buffers": [{"uri": "a%20b.bin", "byteLength": 3}, {"uri": "data:application/octet-stream;base64,AQID", "byteLength": 3}], "images": [{"uri": "../skin.png"}]}"#;
        let asked = std::cell::RefCell::new(vec![]);
        gathered(text, "models/car.gltf", &|u| { asked.borrow_mut().push(u.to_string()); Ok(vec![1, 2, 3]) }).unwrap();
        assert_eq!(*asked.borrow(), ["models/a b.bin", "models/../skin.png"]);
        let bare = gathered(br#"{"asset": {"version": "2.0"}}"#, "car.gltf", &|_| Ok(vec![])).unwrap();
        assert!(gltf::import_slice(bare).is_ok());
        let e = gathered(br#"{"images": [{"uri": "file:///etc/hosts"}]}"#, "car.gltf", &|_| Ok(vec![])).unwrap_err();
        assert!(e.contains("is an address"), "{e}");
    }

    #[test]
    fn a_way_of_packing_that_is_not_read_is_named_without_calling_the_file_broken() {
        let said = why("invalid glTF: extensionsRequired[0] = \"KHR_draco_mesh_compression\": Unsupported extension; ").unwrap();
        assert!(said.contains("not broken") && said.contains("KHR_draco_mesh_compression") && said.contains("Blender"), "{said}");
        assert!(why("invalid glTF: textures[0].source: Missing data").is_none());
    }
}
