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
    let text = greets(text).replace("late of ", "late with ");
    let text = text.replace("A plate with ", "").replace("a plate with ", "").replace("the plate with ", "the ").replace("The plate with ", "The ");
    TWO.iter().fold(text, |t, (two, one)| {
        let first = two[..1].to_uppercase() + &two[1..];
        t.replace(two, one).replace(&first, one)
    })
}

fn stands_for_itself(name: &str, words: &[&str], text: &str) -> bool {
    let low = text.to_lowercase();
    let all: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if OTHER.iter().any(|(n, near)| *n == name && near.split(' ').any(|k| all.contains(&k))) {
        return false;
    }
    low.split(['.', ',', ';', ':', '!', '?', '(', ')', '"']).any(|clause| {
        let all: Vec<&str> = clause.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        all.iter().enumerate().any(|(i, w)| {
            let one = [Some(*w), w.strip_suffix("es"), w.strip_suffix('s')];
            if !words.iter().any(|k| one.contains(&Some(k))) {
                return false;
            }
            let counted = all[i.saturating_sub(3)..i].iter().any(|b| crate::meant::COUNTS.contains(b));
            let after = all.get(i + 1);
            let head = after.is_none_or(|n| NEXT.contains(n) || crate::plot::deed(n) || n.ends_with('s') || n.ends_with("ing") || n.ends_with("ly"));
            head && (counted && !after.is_some_and(|n| crate::meant::COUNTS.contains(n)) || !DOING.contains(&name))
        })
    })
}

pub fn for_brief(text: &str) -> Vec<(&'static str, &'static str, &'static str)> {
    crate::things::all().into_iter().filter_map(|(name, also, body)| {
        let Some((same, _)) = also.split_once('~') else { return Some((name, also, body)) };
        let words: Vec<&str> = std::iter::once(name).chain(same.split_whitespace()).collect();
        stands_for_itself(name, &words, text).then_some((name, same.trim(), body))
    }).collect()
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
