const TEXTS: [&str; 2] = [include_str!("../assets/shelf.txt"), include_str!("../assets/shelf-more.txt")];

pub struct Piece {
    pub name: &'static str,
    pub kind: &'static str,
    pub when: &'static str,
    pub code: &'static str,
}

pub const KINDS: [(&str, &str); 9] = [
    ("title", "openings and headlines"),
    ("name bar", "over a clip of a person: names, places, spoken words"),
    ("callout", "point at a detail, set two numbers against each other"),
    ("data", "charts that move"),
    ("app", "phones, search fields, terminals, posts"),
    ("change", "from one scene to the next"),
    ("verb", "the picture does what the line says: pack, drive, pour, open"),
    ("shop", "a price, a day, a card, a bag, what customers say"),
    ("end", "the last picture"),
];

const STAGE: &str = "<scene id=\"over-NAME\" duration=\"4s\" style=\"padding: 0px; background: linear-gradient(160deg, #6f8d98, #2b3840)\">\n  <svg decorative viewBox=\"0 0 1000 1000\" style=\"position: absolute; left: calc(50vw - 50fu); bottom: 0px; width: 100fu; height: 100fu\"><circle cx=\"500\" cy=\"{430 + 6*sin(t)}\" r=\"130\" fill=\"#d9a27c\"/><path d=\"M240 1000C240 700 360 610 500 610C640 610 760 700 760 1000Z\" fill=\"#c9d2d4\"/></svg>\n";

pub fn all() -> impl Iterator<Item = Piece> {
    TEXTS.into_iter().flat_map(|t| t.split("\n= ")).filter_map(|b| {
        let (head, code) = b.trim_start_matches("= ").split_once('\n')?;
        let mut h = head.splitn(3, " | ");
        Some(Piece { name: h.next()?, kind: h.next()?, when: h.next()?, code: code.trim() })
    })
}

pub fn one(name: &str) -> Option<Piece> {
    all().find(|p| p.name == name)
}

fn kind(word: &str) -> Option<&'static str> {
    let w = word.to_lowercase();
    let w = match w.trim_end_matches('s') {
        "lower third" | "lowerthird" | "name" | "namebar" | "lower-third" | "caption" => "name bar",
        "chart" | "graph" | "diagram" => "data",
        "transition" | "wipe" => "change",
        "ending" | "outro" | "cta" | "close" => "end",
        "intro" | "opening" | "headline" => "title",
        "ui" | "screen" | "phone" => "app",
        "action" | "doing" => "verb",
        "offer" | "sale" | "price" | "discount" | "review" => "shop",
        x => x,
    };
    KINDS.iter().map(|k| k.0).find(|k| *k == w)
}

pub fn found(words: &str) -> Vec<Piece> {
    if let Some(k) = kind(words) {
        return all().filter(|p| p.kind == k).collect();
    }
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
    all().filter(|p| words.iter().all(|w| p.name.contains(w.as_str()) || p.when.to_lowercase().contains(w.as_str()))).collect()
}

pub fn film(words: &str) -> Option<String> {
    let pieces = if let Some(p) = one(words) { vec![p] } else { found(words) };
    if pieces.is_empty() {
        return None;
    }
    let scenes: Vec<String> = pieces.iter().map(|p| if p.code.starts_with("<scene") { p.code.to_string() } else { format!("{}{}\n</scene>", STAGE.replace("NAME", p.name), p.code) }).collect();
    Some(format!("<film width=\"1080\" height=\"1920\" fps=\"30\">\n{}\n</film>", scenes.join("\n")))
}

pub fn list(pieces: &[Piece]) -> String {
    pieces.iter().map(|p| format!("  {:<16} {}\n", p.name, p.when)).collect()
}

const ACTS: [(&str, &[&str], &[&str]); 12] = [
    ("verb-pack", &["pack", "packs", "packed", "packing", "wrapped"], &["box", "boxes", "parcel", "carton", "cartons"]),
    ("verb-load", &["load", "loads", "loaded", "loading"], &["van", "truck", "lorry"]),
    ("verb-drive", &["drive", "drives", "driving", "way", "delivery"], &["van", "truck", "lorry"]),
    ("verb-unpack", &["unpack", "unpacks", "unpacked", "unpacking"], &["box", "boxes", "shelf", "shelves"]),
    ("verb-deliver", &["door", "doorstep", "delivered", "delivers", "deliver", "delivery"], &["parcel", "parcels", "package", "packages", "box", "boxes", "doorstep", "doormat", "courier"]),
    ("verb-clean", &["wash", "washed", "washes", "clean", "cleaned", "shine", "spotless"], &["foam", "soap", "suds", "bubbles", "sponge", "dirt", "grime", "mud", "dirty"]),
    ("verb-open", &["open", "opens", "opening"], &["shop", "store", "shutter", "awning", "storefront", "cafe", "bakery"]),
    ("verb-pour", &["pour", "poured", "pours", "brew", "brewed", "refill", "sip"], &["cup", "glass", "jug", "mug", "tumbler", "pitcher"]),
    ("verb-book", &["book", "booked", "reserve", "slot"], &["calendar", "day", "date", "slot"]),
    ("verb-bake", &["bake", "baked", "bakes", "baking"], &["oven", "loaf", "loaves", "bread", "bun", "buns", "dough", "rolls"]),
    ("verb-light", &["light", "lights", "lit"], &["lamp", "lampshade", "bulb", "room"]),
    ("verb-save", &["save", "saves", "saved", "savings", "saving"], &["coin", "coins", "jar", "piggy"]),
];

fn has(text: &str, words: &[&str]) -> bool {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| words.contains(&w))
}

pub fn acts(line: &str, seen: &str) -> Option<&'static str> {
    ACTS.iter().find(|a| has(line, a.1) && has(seen, a.2)).map(|a| a.0)
}

pub fn acted(lines: &[String], seen: &str) -> String {
    let found: Vec<String> = lines.iter().filter_map(|l| acts(l, seen).map(|n| format!("\"{l}\": {n}"))).collect();
    if found.is_empty() {
        return String::new();
    }
    format!("  Ready scenes that act a line out, where the drawing only stands there: {}. `postyframes scene {}` prints one: put it in a scene of its own, with your words and colours\n", found.join(", "), found[0].rsplit(' ').next().unwrap_or_default())
}
