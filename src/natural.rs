const OWN: &str = "sun f6b52c e8901f|moon f1ecd6 d3ccb0|star f9c83a e39b1c|cloud ffffff dfe6ee|raindrop 4aa3e0 2b7ab8|mountain 7f8fa3 5f6f84|snowflake d5ecfa a7cfe8|tree 3f9a57 7a5238|sapling 57a85a 6f8f3f|plant 4f9d57 b8683f|leaf 4f9d57 39793f|bush 4f9a57 37733f|tuft 7fb34a 4f8234|flower e86f8a 4f9d57|mushroom d8402f a82b1f|hedgehog 8a5a3b c08a5e|rabbit b79a80 957a62|fox e07a32 b4561c|sheep f7f1e6 cfc4b2|cow faf6ef e8b6a8|horse a8683c 7d4826|puppy d9a066 9c6236|dog c98a52 8a5a34|cat e39a4f b46f2c|bee f5b92e 3a2a1c|bone f4ead6 d9cbae|fence 9c825f 6f5a44|bench b0713f 7a4d2b|treasurechest a8693a 7d4a26|violin b5622a 7e3d17|guitar c98a44 8a5426|table b98252 865a35|loaf d99a4e b0702c|burger d9953f 7a4326|pizza f2b544 d8452f|apple d8402f 4f9d57|noodles f2cc6b d8402f|thermometer e4452e c2301c|heart e8425a c42a44|trafficlight 2f3b44 1f282f|streetlamp 39444d f9cf6a|lightbulb f9cf4a 9aa4ad|coin f2b632 c98a18|medal f2b632 d8402f|trophy f2b632 c98a18|broom d9a856 a8693a|pencil f2b632 e86f8a|basket c9924f 96652f|suitcase a8623a 70401f|friededgg ffffff f6b52c|cheese d9952a f4bf45|carrot ee7f2d 4f9d57|tomato d8402f 4f9d57|banana c9962a f6ca3c|orange f08a24 4f9d57|lemon 5fa657 f7d23e|strawberry dc3546 4f9d57|pear 7d9437 a9bf4a|avocado 4f7d3c a9c46a|croissant b0702c d99a4e|icecube a7d3ee 6fb0d8|sandwich d9a55a 5fa657|pancakes d99a4e b5651f|pumpkin ea7a2a 4f8a3f|acorn a8693a 6f4526|ladder b98252 865a35|plank c08f5a 8a6138|campfire ee7a2c f6c13c|cactus 4f9d57 e86f8a|sunflower 4f9d57 f6bd2e|tulip e0506f 4f9d57|palm 3f9a57 c9a24a|basketball e57a2e b4561c|solarpanel 2f5fa8 f6b52c|duck ec8a2c f6ca3c|hen fbf6ea d8402f|bear 8a5a3b c08a5e|elephant 9aa5b1 6f7b88|owl 9c6b43 e9a53a|turtle 5f9a50 9cc069|frog 6cb04a 4d8a35|snail b9794a e9c79a|whale 3f7fb5 2c5f8c|squirrel c4703a 8a4a24|octopus d5577e a33b60|tooth ffffff dfe6ee|football ffffff dfe6ee|tractor d8402f f6b52c|penguin 2a3440 f09a2c";

const SYMBOLS: [&str; 6] = ["leaf", "flower", "star", "heart", "medal", "trophy"];

pub fn rgb(hex: &str) -> Option<[f64; 3]> {
    let h = hex.trim_start_matches('#');
    let one = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).map(|v| v as f64 / 255.0);
    Some([one(0)?, one(2)?, one(4)?])
}

pub fn lab([r, g, b]: [f64; 3]) -> [f64; 3] {
    let f = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (f(r), f(g), f(b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s]
}

fn apart(a: &str, b: &str) -> f64 {
    let Some((a, b)) = rgb(a).map(lab).zip(rgb(b).map(lab)) else { return f64::MAX };
    (((a[0] - b[0]) * 0.6).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn near<'a>(own: &'a str, palette: &[&'a str]) -> &'a str {
    palette.iter().copied().map(|p| (apart(own, p), p)).filter(|p| p.0 < 0.085).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(own, |p| p.1)
}

pub fn natural(name: &str, colors: &str, palette: &[&str]) -> String {
    let Some((main, second)) = OWN.split('|').filter_map(|o| o.strip_prefix(name)?.strip_prefix(' ')?.split_once(' ')).find(|o| o.0 != "-") else { return colors.to_string() };
    let rest: Vec<&str> = colors.split_whitespace().skip(2).collect();
    let (a, mut b) = (near(main, palette), near(second, palette));
    if a == main && SYMBOLS.contains(&name) {
        return colors.to_string();
    }
    if a.trim_start_matches('#') == b.trim_start_matches('#') {
        b = second;
    }
    format!("#{} #{} {}", a.trim_start_matches('#'), b.trim_start_matches('#'), rest.join(" "))
}

const SEEN: f64 = 0.075;

fn stands_out(own: &str, grounds: &[String]) -> Option<String> {
    let least = |c: &str| grounds.iter().map(|g| apart(c, g)).fold(f64::MAX, f64::min);
    if least(own) >= SEEN {
        return None;
    }
    let c = rgb(own)?;
    let tints = (1..=14).flat_map(|k| [1.0, 0.0].map(|to: f64| (k as f64 * 0.05 * if to > 0.5 { 1.0 } else { 0.8 }, to)));
    let all: Vec<String> = tints.map(|(part, to)| c.map(|v| ((v + (to - v) * part) * 255.0).round() as u8)).map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")).collect();
    all.iter().find(|c| least(c) >= SEEN).or(all.iter().max_by(|a, b| least(a).total_cmp(&least(b)))).filter(|c| least(c) > least(own)).cloned()
}

pub fn clear_of_ground(film: &str) -> String {
    let Some(at) = film.find("id=\"grounds\"") else { return film.to_string() };
    let svg = &film[at..film[at..].find("</svg>").map_or(film.len(), |e| at + e)];
    let mut grounds: Vec<String> = svg.split("fill=\"").skip(1).filter_map(|f| f.split('"').next()).filter(|c| rgb(c).is_some()).map(str::to_string).collect();
    grounds.extend(film.split("background: #").nth(1).and_then(|b| b.get(..6)).filter(|c| rgb(c).is_some()).map(|c| format!("#{c}")));
    let mut out = film.to_string();
    for tag in film.split("<thing ").skip(1).filter_map(|t| t.split('>').next()) {
        let Some(colors) = crate::things::value(tag, "colors") else { continue };
        let new: Vec<String> = colors.split_whitespace().enumerate().map(|(i, c)| if i < 2 { stands_out(c, &grounds).unwrap_or(c.to_string()) } else { c.to_string() }).collect();
        out = out.replace(&format!("colors=\"{colors}\""), &format!("colors=\"{}\"", new.join(" ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_in_the_colour_of_its_ground_is_made_lighter_or_darker_until_it_shows() {
        let film = |c: &str| format!("film {{ background: #f2a516 }}<svg id=\"grounds\"><circle fill=\"#f6c363\"/><circle fill=\"#f2a516\"/></svg><thing name=\"bee\" colors=\"{c} #1c1c24\"/>");
        let new = clear_of_ground(&film("#f2a516 #6b4223 #fff8ee"));
        let main = new.split("colors=\"").nth(1).unwrap().split(' ').next().unwrap().to_string();
        assert!(["#f2a516", "#f6c363"].iter().all(|g| apart(&main, g) >= SEEN), "{main}");
        assert!(new.contains(" #6b4223 #fff8ee #1c1c24"));
        assert_eq!(clear_of_ground(&film("#2f8f5b #6b4223 #fff8ee")), film("#2f8f5b #6b4223 #fff8ee"));
    }

    #[test]
    fn a_thing_takes_the_palette_colour_nearest_to_its_own() {
        let street = ["#e4572e", "#2f8f5b", "#fbf6ea", "#1e2a32"];
        let given = "#2f8f5b #e4572e #fff8ee #1e2a32";
        assert_eq!(natural("tree", given, &street).split(' ').next(), Some("#2f8f5b"));
        assert_eq!(natural("thermometer", given, &street).split(' ').next(), Some("#e4572e"));
        assert_eq!(natural("sun", given, &street), "#f6b52c #e8901f #fff8ee #1e2a32");
        assert_eq!(natural("hedgehog", given, &["#25365c", "#6e8b3d", "#8a5a3b"]).split(' ').next(), Some("#8a5a3b"));
        assert_eq!(natural("leaf", given, &["#fff1d6", "#7a3e2b"]), given);
        assert_eq!(natural("mug", given, &street), given);
    }
}
