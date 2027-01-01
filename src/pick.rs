const TWO: [(&str, &str); 14] = [("hot air balloon", "hotairballoon"), ("hot-air balloon", "hotairballoon"), ("solar panel", "solarpanel"), ("wind turbine", "windturbine"), ("watering can", "wateringcan"), ("paint roller", "paintroller"), ("milk carton", "milkcarton"), ("speech bubble", "speechbubble"), ("ice cube", "icecube"), ("fried egg", "friededgg"), ("frying pan", "fryingpan"), ("map pin", "mappin"), ("rubber stamp", "rubberstamp"), ("palm tree", "palm")];
const DOING: [&str; 13] = ["saw", "bear", "iron", "duck", "hammer", "stamp", "bridge", "plug", "pan", "anchor", "orange", "gear", "drum"];
const OTHER: [(&str, &str); 14] = [
    ("plate", "number license licence name steel metal base copper"), ("palm", "hand hands palms fingers of"), ("needle", "gauge dial compass pine meter record vinyl speedometer"),
    ("crane", "bird birds paper origami feather feathers nest"), ("tablet", "pill pills medicine vitamin chocolate stone"), ("drum", "washing laundry oil"), ("pan", "camera"), ("fork", "road path trail"),
    ("button", "tap taps click clicks press presses app screen phone page website"), ("plug", "sink bath"), ("gear", "camping hiking sports"), ("stamp", "letter envelope postage post"), ("bridge", "nose guitar violin"), ("kite", "bird"),
];
const NEXT: [&str; 24] = ["and", "or", "with", "on", "in", "of", "at", "to", "from", "by", "for", "into", "over", "under", "that", "which", "who", "as", "is", "are", "then", "while", "beside", "next"];

const ALIVE: [&str; 20] = ["robot", "bear", "penguin", "frog", "owl", "duck", "hen", "elephant", "squirrel", "octopus", "turtle", "snail", "rabbit", "hedgehog", "fox", "dog", "puppy", "cat", "cow", "sheep"];

pub fn greets(text: &str) -> String {
    ALIVE.iter().fold(text.to_string(), |t, who| t.replace(&format!("{who} waves"), &format!("{who} nods")))
}

pub fn joined(text: &str) -> String {
    let text = greets(text).replace("late of ", "late with ").replace("zebra crossing", "crossing").replace("Zebra crossing", "Crossing");
    let text = text.replace("A plate with ", "").replace("a plate with ", "").replace("the plate with ", "the ").replace("The plate with ", "The ");
    swapped(TWO.iter().fold(text, |t, (two, one)| {
        let first = two[..1].to_uppercase() + &two[1..];
        t.replace(two, one).replace(&first, one)
    }))
}

const LOOKS: [&str; 20] = ["old", "open", "closed", "red", "green", "blue", "light", "orange", "yellow", "black", "white", "brown", "purple", "pink", "grey", "full", "new", "small", "hot", "cold"];
const WHERE: &str = "station school hospital beach desert island stadium village city office factory hotel bank castle park camping cityscape sunrise sunset national-park post-office convenience-store department-store desert-island office-building building-construction beach-with-umbrella houses house-with-garden night-with-stars motorway railway-track stadium bridge-at-night snow-capped-mountain mount-fuji volcano fog foggy hole";

fn swapped(text: String) -> String {
    let own: Vec<&str> = crate::things::all().iter().flat_map(|t| std::iter::once(t.0).chain(t.1.split_once('~').map_or("", |s| s.0).split_whitespace())).collect();
    let known = |w: &str| own.iter().any(|o| *o == w || w.strip_suffix('s') == Some(o) || w.strip_suffix("es") == Some(o));
    let place = |name: &str| WHERE.split(' ').any(|p| p == name);
    let mut text = text;
    for (two, name) in crate::drawn::phrases() {
        let low = text.to_lowercase();
        let first = two.split(' ').next().unwrap_or("");
        if low.len() != text.len() || place(name) || two != "hot dog" && LOOKS.contains(&first) || !low.contains(&two) {
            continue;
        }
        let Some(at) = low.match_indices(&two).map(|m| m.0).find(|i| !low[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '-') && !low[i + two.len()..].trim_start_matches('s').starts_with(|c: char| c.is_alphanumeric() || c == '-')) else { continue };
        text.replace_range(at..at + two.len(), name);
    }
    for t in crate::drawn::all().iter().filter(|t| !place(t.0)) {
        for w in crate::drawn::words(t) {
            let low = text.to_lowercase();
            if !low.contains(&w) || low.len() != text.len() || known(&w) || w == t.0 {
                continue;
            }
            if !clear(&[w.as_str()], text.as_str(), crate::drawn::does(&w)) {
                continue;
            }
            let Some(at) = low.match_indices(w.as_str()).map(|m| m.0).find(|i| {
                let rest = &low[i + w.len()..];
                let rest = rest.strip_prefix("es").or(rest.strip_prefix('s')).unwrap_or(rest);
                !low[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '-') && !rest.starts_with(|c: char| c.is_alphanumeric() || c == '-')
            }) else { continue };
            text.replace_range(at..at + w.len(), t.0);
        }
    }
    text
}

fn stands_for_itself(name: &str, words: &[&str], text: &str) -> bool {
    let low = text.to_lowercase();
    let all: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if OTHER.iter().any(|(n, near)| *n == name && near.split(' ').any(|k| all.contains(&k))) {
        return false;
    }
    clear(words, text, DOING.contains(&name))
}

fn clear(words: &[&str], text: &str, doing: bool) -> bool {
    let low = text.to_lowercase();
    low.split(['.', ',', ';', ':', '!', '?', '(', ')', '"']).any(|clause| {
        let all: Vec<&str> = clause.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        all.iter().enumerate().any(|(i, w)| {
            let one = [Some(*w), w.strip_suffix("es"), w.strip_suffix('s')];
            if !words.iter().any(|k| one.contains(&Some(k))) {
                return false;
            }
            let counted = all[i.saturating_sub(3)..i].iter().any(|b| crate::meant::COUNTS.contains(b));
            let looks = doing && i > 0 && ["glows", "turns", "shines", "is", "gets", "becomes", "looks"].contains(&all[i - 1]);
            if looks {
                return false;
            }
            let after = all.get(i + 1);
            let many = !words.contains(w) && w.ends_with('s');
            let several = all[i.saturating_sub(3)..i].iter().any(|b| ["two", "three", "four", "five", "six", "ten", "many", "several", "some"].contains(b));
            if doing && many && !several && i > 0 && !LOOKS.contains(&all[i - 1]) && !crate::meant::COUNTS.contains(&all[i - 1]) {
                return false;
            }
            let head = many || after.is_none_or(|n| NEXT.contains(n) || crate::plot::deed(n) || n.ends_with('s') || n.ends_with("ing") || n.ends_with("ly"));
            head && (counted && !after.is_some_and(|n| crate::meant::COUNTS.contains(n)) || !doing)
        })
    })
}

pub fn for_brief(text: &str) -> Vec<(&'static str, &'static str, &'static str)> {
    let low = text.to_lowercase();
    let tokens: Vec<&str> = low.split(|c: char| !c.is_alphanumeric() && c != '-').collect();
    let round = ["ring of ", "rings of "].iter().any(|k| low.contains(k));
    let more = crate::drawn::all().iter().filter(|t| !(round && t.0 == "ring") && !WHERE.split(' ').any(|p| p == t.0) && tokens.iter().any(|w| *w == t.0 || w.strip_suffix('s') == Some(t.0) || w.strip_suffix("es") == Some(t.0)) && (t.0.contains('-') || clear(&[t.0], text, crate::drawn::does(t.0)))).map(|t| (t.0, "", t.2));
    crate::things::all().into_iter().filter_map(|(name, also, body)| {
        let Some((same, _)) = also.split_once('~') else { return Some((name, also, body)) };
        let words: Vec<&str> = std::iter::once(name).chain(same.split_whitespace()).collect();
        stands_for_itself(name, &words, text).then_some((name, same.trim(), body))
    }).chain(more).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_picks_a_drawing_only_where_it_means_that_thing() {
        let has = |text: &str, name: &str| for_brief(&joined(text)).iter().any(|t| t.0 == name);
        for (text, name) in [
            ("An orange rolls into the bowl.", "orange"), ("A hand saw cuts the board.", "saw"), ("Two tomatoes fall.", "tomato"), ("A coat button rolls away.", "button"),
            ("Solar panels shine on the roof.", "solarpanel"), ("The hot air balloon rises.", "hotairballoon"), ("A robot waves hello.", "robot"), ("A white plate lands on the table.", "plate"), ("A yellow crane lifts a beam.", "crane"),
        ] {
            assert!(has(text, name), "{text}");
        }
        for (text, name) in [
            ("An orange car drives past.", "orange"), ("The sign glows orange.", "orange"), ("The man saw the sea.", "saw"), ("A finger taps the button.", "button"), ("The number plate shines.", "plate"),
            ("The palm of a hand opens.", "palm"), ("The needle of the gauge climbs.", "needle"), ("The camera pans to the left.", "pan"), ("A plate of noodles steams.", "plate"), ("A paper crane flies.", "crane"), ("Football boots stand there.", "tent"), ("A summer garden.", "sunflower"), ("A glass of lemon juice.", "lemon"),
        ] {
            assert!(!has(text, name), "{text}");
        }
    }

    #[test]
    fn a_word_our_library_lacks_takes_the_second_one() {
        let has = |text: &str, name: &str| for_brief(&joined(text)).iter().any(|t| t.0 == name);
        for (text, name) in [("A giraffe bends down.", "giraffe"), ("Two bees land on it.", "bee"), ("A birthday cake slides in.", "birthday-cake"), ("Two dice roll.", "game-die"), ("A microscope lights up.", "microscope"), ("A goose runs by.", "goose")] {
            assert!(has(text, name), "{text} {}", joined(text));
        }
        for (text, name) in [("The bus leaves the station.", "station"), ("A ring of light grows.", "ring"), ("They ring the door.", "ring"), ("The flag waves.", "water-wave"), ("Scroll down the list.", "scroll"), ("Fire up the engine.", "fire"), ("She picks a card.", "pick")] {
            assert!(!has(text, name), "{text} {}", joined(text));
        }
    }

    #[test]
    fn a_creature_that_waves_is_no_sea() {
        assert_eq!(greets("A robot waves and the waves roll in."), "A robot nods and the waves roll in.");
    }

    #[test]
    fn what_was_drawn_before_is_still_known_to_every_brief() {
        let all = for_brief("");
        assert!(crate::things::all().iter().filter(|t| !t.1.contains('~')).all(|t| all.contains(t)));
        assert!(all.len() > 90 && crate::things::all().len() > all.len() + 90);
    }
}
