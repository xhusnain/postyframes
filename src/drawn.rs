use std::{collections::BTreeMap, sync::LazyLock};

pub type Thing = (&'static str, &'static str, &'static str);

static ALL: LazyLock<Vec<Thing>> = LazyLock::new(|| crate::things::list(include_str!("../assets/drawn.txt")));
static NAMES: LazyLock<BTreeMap<&'static str, usize>> = LazyLock::new(|| ALL.iter().enumerate().map(|(i, t)| (t.0, i)).collect());

const SAME: &str = "airplane plane aeroplane jet|automobile car|honeybee bee bumblebee|lady-beetle ladybird ladybug|hot-beverage tea|bouquet flowers|wrapped-gift present gift|soccer-ball football|motor-boat motorboat|passenger-ship cruise-ship ocean-liner|ship vessel freighter|ferry ferryboat|locomotive steam-train steam-engine|high-speed-train bullet-train|sport-utility-vehicle suv jeep|delivery-truck lorry truck van|articulated-lorry tanker|pickup-truck pickup|taxi cab|fire-engine firetruck fire-truck|shopping-cart trolley shopping-trolley|shopping-bags shopping-bag|hot-pepper chilli chili|ear-of-corn corn sweetcorn maize|french-fries fries chips|doughnut donut|ice-cream sundae|soft-ice-cream ice-cream-cone gelato|cup-with-straw soda milkshake|bubble-tea boba|beer-mug beer pint|wine-glass wine|cocktail-glass cocktail|glass-of-milk milk|honey-pot honey|bread loaf|baguette-bread baguette|cheese-wedge cheese|cut-of-meat steak|poultry-leg drumstick|fried-shrimp prawn|spaghetti pasta noodles|steaming-bowl ramen noodle-soup|pot-of-food stew|cooking frying-pan|green-salad salad|leafy-green lettuce|candy sweet sweets|chocolate-bar chocolate|birthday-cake cake|shortcake cheesecake|peanuts peanut|chestnut conker|coconut coconuts|pea-pod peas|ginger-root ginger|brown-mushroom mushrooms|seedling sprout seedlings|potted-plant houseplant|deciduous-tree oak|evergreen-tree pine spruce|fallen-leaf autumn-leaves|sheaf-of-rice wheat grain|four-leaf-clover clover shamrock|spouting-whale whales|tropical-fish goldfish|blowfish pufferfish|ewe sheep lamb|ram rams|ox bull|water-buffalo buffalo|two-hump-camel camels|t-rex dinosaur|sauropod dinosaurs|hippopotamus hippo|rhinoceros rhino|baby-chick chick|hatching-chick chicks|rooster cockerel|dove pigeon|spider-web cobweb|paw-prints paw-print|nest-with-eggs nest|crocodile alligator|bug caterpillar|light-bulb lightbulb bulb|hourglass-not-done hourglass sand-timer|mantelpiece-clock clock|alarm-clock alarm|desktop-computer computer monitor|computer-mouse mousepad|mobile-phone smartphone|telephone-receiver handset|floppy-disk disk|e-mail email|musical-notes notes music|microphone mic|studio-microphone podcast-microphone|headphone headphones earphones|musical-keyboard synthesizer|clapper-board clapperboard clapper|movie-camera film-camera|video-camera camcorder|film-projector projector|framed-picture painting|artist-palette palette|paintbrush paintbrushes|magnifying-glass-tilted-left magnifying-glass magnifier|locked padlock lock|old-key keys|nut-and-bolt bolt nut|hammer-and-wrench tools|balance-scale scales|test-tube test-tubes|syringe vaccine|adhesive-bandage plaster bandage|running-shoe trainer trainers|hiking-boot boot boots|high-heeled-shoe heels|billed-cap cap|womans-hat sunhat|top-hat hat|lab-coat coat-white|necktie tie|socks sock|gloves mittens|handbag purse-bag|luggage suitcase|credit-card bank-card|money-bag money|money-with-wings cash|dollar-banknote banknote banknotes|gem-stone diamond gem jewel|ring engagement-ring wedding-ring|crown tiara|teddy-bear teddy|party-popper confetti-popper|fireworks firework|jack-o-lantern halloween-pumpkin|puzzle-piece jigsaw|game-die dice|chess-pawn chess|video-game gamepad controller|bullseye target dartboard|boxing-glove boxing-gloves|tennis tennis-ball|american-football rugby-ball|ice-skate ice-skates|roller-skate roller-skates|skis ski|sled sledge|fishing-pole fishing-rod|flying-disc frisbee|goal-net goal|books bookshelf-books stack-of-books|open-book book|closed-book hardback|notebook-with-decorative-cover journal|spiral-calendar planner|roll-of-paper toilet-paper|page-facing-up page sheet-of-paper|memo note|inbox-tray inbox|postbox letterbox mailbox|package parcel|scroll parchment|globe-showing-europe-africa globe earth planet-earth|world-map map-of-the-world|ringed-planet saturn planet|satellite satellites|flying-saucer ufo|shooting-star meteor|milky-way galaxy|crescent-moon crescent|full-moon moonlight|cloud-with-lightning-and-rain storm thunderstorm|cloud-with-rain rain-cloud|cloud-with-snow snow-cloud|sun-behind-cloud partly-cloudy|high-voltage lightning lightning-bolt|water-wave wave|droplet water-drop|drop-of-blood blood|fire flame bonfire|mount-fuji volcano-peak|snow-capped-mountain snowy-mountain|desert-island island|beach-with-umbrella beach|national-park valley|cityscape skyline city|houses village|house-with-garden cottage|office-building office skyscraper|building-construction construction-site|hospital clinic|school schoolhouse|convenience-store corner-shop|bank bank-building|factory factories|castle fortress|stadium arena|ferris-wheel big-wheel|roller-coaster rollercoaster|carousel-horse carousel merry-go-round|circus-tent circus|fuel-pump petrol-pump gas-pump|railway-track rails railway|motorway highway|bridge-at-night suspension-bridge|couch-and-lamp sofa couch|bathtub bath|toilet lavatory|shower shower-head|lotion-bottle shampoo|sponge sponges|wastebasket bin waste-bin trash-can|safety-pin safety-pins|thread thread-spool|yarn wool ball-of-wool|red-heart heart-red|footprints footprint|flexed-biceps biceps muscle|handshake shaking-hands|waving-hand wave-hand|raised-hand open-hand|folded-hands praying-hands|clapping-hands applause";

const VERBS: &str = "bat ring seal duck fly park rose label lock locked fire ship bank school post pen nose ear eye foot leg mouth hook link memo mirror razor shield shower sponge coat ice lime light mate melon metro mouse package page pick pie pig pool present ram rat rock sake salt scroll seat ski slide sled smell spade squid station swan sweet tie top train tram wave wheel wing wood worm zzz hole hut fog foggy oil olive one purse program picture note notes music target goal map flame storm beach city office village island planet tools cash money flowers plaster nut bolt chips jet cab van cap boot tea page keys blood bath bull chick bulb cold cooking camping construction bowling boxing wedding circus controller alarm clock computer monitor case shot label drop corn honey milk rain grain sprout gem crescent moonlight applause inbox parcel tunnel sweets knot chains cyclone comet dizzy bubbles sparkles firecracker crown leaf heart target";

fn names(t: &Thing) -> Vec<String> {
    let plain = |w: &str| w.replace('-', " ");
    let more = SAME.split('|').find_map(|g| g.split_once(' ').filter(|g| g.0 == t.0)).map_or("", |g| g.1);
    std::iter::once(t.0).chain(more.split_whitespace()).map(plain).collect()
}

pub fn all() -> &'static [Thing] {
    &ALL
}

pub fn one(name: &str) -> Option<Thing> {
    NAMES.get(name).map(|i| ALL[*i])
}

pub fn search(words: &str) -> Vec<&'static str> {
    let words: Vec<String> = words.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(str::to_string).collect();
    let mut out: Vec<(usize, &str)> = ALL.iter().filter_map(|t| {
        let own = names(t);
        let near = |w: &String| {
            let one = w.strip_suffix('s').unwrap_or(w);
            if own.iter().any(|n| n == w || n == one) { 3 } else if own.iter().any(|n| n.split(' ').any(|p| p == w || p == one)) { 2 } else { t.1.split(' ').any(|a| a == w || a == one) as usize }
        };
        Some((words.iter().map(near).sum::<usize>(), t.0)).filter(|f| f.0 > 0)
    }).collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.0));
    out.into_iter().map(|f| f.1).collect()
}

pub fn phrases() -> Vec<(String, &'static str)> {
    let mut out: Vec<(String, &str)> = ALL.iter().flat_map(|t| names(t).into_iter().filter(|n| n.contains(' ')).map(|n| (n, t.0))).collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
    out
}

pub fn words(t: &Thing) -> Vec<String> {
    names(t).into_iter().filter(|n| !n.contains(' ')).chain([t.0.replace('-', "")]).collect()
}

pub fn does(word: &str) -> bool {
    VERBS.split(' ').any(|v| v == word)
}

fn inks(body: &str) -> Vec<&str> {
    let mut out: Vec<&str> = vec![];
    for (i, _) in body.match_indices("=\"#") {
        let Some(c) = body[i + 2..].split('"').next() else { continue };
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

pub fn painted(body: &str, colors: &str) -> String {
    let given: Vec<([f64; 3], [f64; 3])> = colors.split_whitespace().filter_map(|c| {
        let c = crate::style::color(c).ok()?.components;
        let c = [c[0] as f64, c[1] as f64, c[2] as f64];
        Some((c, crate::natural::lab(c)))
    }).collect();
    if given.is_empty() {
        return body.to_string();
    }
    let mut out = body.to_string();
    for ink in inks(body) {
        let Some(was) = crate::natural::rgb(ink) else { continue };
        let own = crate::natural::lab(was);
        let far = |p: &[f64; 3]| ((p[0] - own[0]) * 1.4).powi(2) + (p[1] - own[1]).powi(2) + (p[2] - own[2]).powi(2);
        let Some((rgb, lab)) = given.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))) else { continue };
        let lift = (own[0] - lab[0]) * 0.55;
        let to: Vec<u8> = rgb.iter().map(|v| ((if lift > 0.0 { v + (1.0 - v) * lift.min(1.0) } else { v * (1.0 + lift).max(0.0) }).clamp(0.0, 1.0) * 255.0).round() as u8).collect();
        out = out.replace(&format!("\"{ink}\""), &format!("\"#{:02x}{:02x}{:02x}\"", to[0], to[1], to[2]));
    }
    out
}

pub fn own_colours(film: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(film.len()), film);
    while let Some(i) = rest.find("<thing ") {
        let end = rest[i..].find('>').map_or(rest.len(), |e| i + e + 1);
        let tag = &rest[i..end];
        out += &rest[..i];
        let solid = out.rfind("<world").is_some_and(|w| out.rfind("</world>").is_none_or(|e| e < w));
        let drawn = !solid && crate::things::value(&tag[6..], "name").is_some_and(|n| one(n).is_some());
        match crate::things::value(&tag[6..], "colors").filter(|_| drawn) {
            Some(c) => out += &tag.replacen(&format!(" colors=\"{c}\""), "", 1),
            None => out += tag,
        }
        rest = &rest[end..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_second_name_belongs_to_a_drawing_and_no_name_is_taken_twice() {
        for g in SAME.split('|') {
            assert!(one(g.split(' ').next().unwrap()).is_some(), "{g}");
        }
        let own: Vec<&str> = crate::things::all().iter().map(|t| t.0).collect();
        assert!(ALL.len() > 800 && ALL.iter().all(|t| !own.contains(&t.0)));
    }

    #[test]
    fn a_word_finds_its_drawing_first() {
        for (word, name) in [("giraffe", "giraffe"), ("bees", "honeybee"), ("birthday cake", "birthday-cake"), ("sofa", "couch-and-lamp"), ("dice", "game-die")] {
            assert_eq!(search(word).first(), Some(&name), "{word}");
        }
        assert!(search("qqqq").is_empty());
    }

    #[test]
    fn the_colours_of_a_film_replace_those_of_a_drawing() {
        let body = one("giraffe").unwrap().2;
        let new = painted(body, "#1f6f8b #f5b841 #fff4e0 #2a1c14");
        assert!(new != body && inks(&new).len() > 1 && new.len().abs_diff(body.len()) < 60);
        assert_eq!(painted(body, ""), body);
        let film = own_colours("<thing name=\"giraffe\" x=\"1\" colors=\"#fff #000\"/><thing name=\"cat\" colors=\"#fff\"/>");
        assert_eq!(film, "<thing name=\"giraffe\" x=\"1\"/><thing name=\"cat\" colors=\"#fff\"/>");
        let solid = "<world light=\"soft\"><thing name=\"bicycle\" colors=\"#1f5fa8 #6b4128\"/></world>";
        assert!(one("bicycle").is_some());
        assert_eq!(own_colours(&format!("{solid}<thing name=\"bicycle\" colors=\"#fff\"/>")), format!("{solid}<thing name=\"bicycle\"/>"));
    }
}
