const ALL: &str = include_str!("../assets/recipes.txt");
const MOST: usize = 4;
pub const GAIT: [&str; 11] = ["walk", "walks", "walking", "run", "runs", "running", "trot", "trots", "trotting", "stroll", "strolls"];
const STAYS: [&str; 16] = ["sit", "sits", "sitting", "lie", "lies", "lying", "sleep", "sleeps", "sleeping", "asleep", "man", "woman", "person", "people", "boy", "girl"];
const PAST: [&str; 6] = ["past", "to", "by", "around", "toward", "towards"];

pub struct Recipe {
    words: Vec<&'static str>,
    pub goes: bool,
    pub size: Option<[f64; 3]>,
    pub what: &'static str,
    pub code: &'static str,
}

fn all() -> Vec<Recipe> {
    ALL.lines()
        .filter_map(|l| {
            let mut p = l.splitn(4, " | ");
            let mut words: Vec<&str> = p.next()?.split(' ').collect();
            let goes = words.contains(&"+goes");
            words.retain(|w| *w != "+goes");
            let size: Vec<f64> = p.next()?.split(' ').filter_map(|v| v.parse().ok()).collect();
            Some(Recipe { words, goes, size: size.try_into().ok(), what: p.next()?, code: p.next()? })
        })
        .collect()
}

pub fn walks(brief: &str, animal: &str) -> bool {
    let Some(names) = all().into_iter().find(|r| r.goes && r.words.contains(&animal)).map(|r| r.words) else { return false };
    let low = brief.to_lowercase();
    let (mut there, mut stays, mut it) = (false, false, false);
    for clause in low.split(['.', ',', ';', ':', '!', '?', '(', ')', '"', '\n']) {
        let said: Vec<&str> = clause.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        if let Some(i) = said.iter().position(|w| names.contains(w)) {
            there = true;
            let before = &said[i.saturating_sub(3)..i];
            if before.iter().any(|w| GAIT.contains(w)) && !before.iter().any(|w| PAST.contains(w)) {
                return true;
            }
            match said[i + 1..].iter().find(|w| GAIT.contains(w) || STAYS.contains(w)) {
                Some(w) if GAIT.contains(w) => return true,
                Some(_) => stays = true,
                None => {}
            }
        } else if there && said.iter().take(2).any(|w| *w == "it") {
            it |= said.iter().any(|w| GAIT.contains(w));
        }
    }
    it && !stays
}

pub fn thing(said: &[String]) -> Option<(String, Recipe)> {
    let all = all();
    let (word, k) = said.iter().find_map(|w| Some((w.clone(), all.iter().position(|r| r.size.is_some() && r.words.contains(&w.as_str()))?)))?;
    all.into_iter().nth(k).map(|r| (word, r))
}

pub fn named(asked: &str) -> String {
    let low = asked.to_lowercase();
    let said: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "that" && !GAIT.contains(w)).collect();
    let Some(last) = said.last() else { return String::new() };
    let still = |r: &Recipe| if r.goes { " For one that sits or lies, take an object instead." } else { "" };
    all().iter().filter(|r| r.size.is_some() && r.words.contains(last)).map(|r| format!("Ready recipe, copy it into the <world> and change the numbers: {}.{}\n{}\n", r.what, still(r), r.code)).collect()
}

pub fn told(brief: &str, film: &str) -> String {
    let low = brief.to_lowercase();
    let said: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut found: Vec<(usize, &str, Recipe)> = all()
        .into_iter()
        .filter_map(|r| {
            let (at, word) = said.iter().enumerate().find(|(_, w)| r.words.contains(w))?;
            if r.goes && !walks(brief, word) {
                return None;
            }
            let name = r.code.split("name=\"").nth(1).and_then(|n| n.split('"').next());
            let there = film.contains(r.code) || name.is_some_and(|n| film.contains(&format!("name=\"{n}\""))) || ["<flame", "<steam", "<mood", "shape=\"sea\"", "shape=\"mountain\""].iter().any(|k| r.code.contains(k) && film.contains(k));
            (!there).then_some((at, *word, r))
        })
        .collect();
    found.sort_by_key(|f| f.0);
    if found.is_empty() {
        return String::new();
    }
    let lines: String = found.iter().take(MOST).map(|(_, w, r)| format!("  {w}: {}. {}\n", r.what, r.code)).collect();
    format!("Ready in the engine for words of this brief, copy and change the numbers:\n{lines}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brief_gets_the_recipes_of_its_own_words_only() {
        let amber = told("A lump of amber lies on a cloth. An insect glows inside.", "");
        assert!(amber.contains("  amber: ") && amber.contains("glass/>") && !amber.contains("mountain"), "{amber}");
        assert_eq!(told("A shoe turns on a table.", ""), "");
        assert_eq!(told("The city sleeps.", "<set name=\"city\"/>"), "");
        assert_eq!(told("Amber, ice, a bottle, a mountain, a city and a candle.", "").lines().count(), 1 + MOST);
        assert!(all().len() == ALL.lines().count());
    }

    #[test]
    fn the_snake_has_a_long_tail_with_a_fine_point_that_goes_through_the_same_bends() {
        let (_, snake) = thing(&["snake".to_string()]).unwrap();
        let said = |name: &str| snake.code.split(name).nth(1).unwrap().split('"').next().unwrap();
        let width: Vec<f64> = snake.code.split("<mesh shape=\"strand\"").nth(1).unwrap().split("size=\"").nth(1).unwrap().split('"').next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
        assert!(width[0] <= 0.01 && width[..5].windows(2).all(|w| w[0] < w[1]), "{width:?}");
        let path: Vec<&str> = said("path=\"").split(", ").collect();
        let xs: Vec<f64> = path[..path.len() - 1].iter().map(|p| p.split(' ').next().unwrap().parse().unwrap()).collect();
        assert!(xs[0] <= -2.8 && path.len() == 10);
        for (x, p) in xs.iter().zip(&path) {
            let phase: f64 = p.split("3*t*0.22 ").nth(1).unwrap().split(')').next().unwrap().replace(' ', "").parse().unwrap();
            assert!((phase - 3.0 * x).abs() < 0.02, "{p}");
        }
        assert!(snake.size.unwrap()[0] > 5.0);
    }

    #[test]
    fn a_dog_that_walks_is_told_apart_from_a_dog_that_stays() {
        for brief in ["A brown dog walks over a meadow.", "Our puppy comes running.", "A walking dog in the park.", "A woman walks her brown dog.", "A dog stands in a field. Then it trots to the ball."] {
            assert!(walks(brief, "dog") || walks(brief, "puppy"), "{brief}");
        }
        for brief in ["A dog sits beside a chair.", "A man walks past a sitting dog.", "A man walks past a dog.", "A dog lies by the fire while it snows.", "A dog watches a man walk by.", "A dog sits. It walks nowhere.", "A dog wags its tail."] {
            assert!(!walks(brief, "dog"), "{brief}");
        }
        assert!(!walks("A snake walks.", "snake"));
        assert!(told("A dog sits beside a chair.", "").is_empty() && told("A dog walks home.", "").contains("  dog: "));
    }

    fn formula(code: &str, t: f64) -> f64 {
        crate::formula::read(code.trim_matches(['{', '}']), &crate::formula::Names::new(), false).unwrap().at(&crate::formula::Now { t, u: 0.0, slots: &[] })
    }

    #[test]
    fn the_paws_of_the_walking_dog_and_cat_do_not_slide_and_lift_one_after_another() {
        for (name, paw, ground) in [("dog", "0.23 0.14 0.18", 0.07001), ("cat", "0.19 0.12 0.15", 0.06001)] {
        let (_, dog) = thing(&[name.to_string()]).unwrap();
        assert!(dog.goes);
        let group = dog.code.split("<group pos=\"").nth(1).unwrap().split_once(" 0 0\"").unwrap().0;
        let paws: Vec<(&str, &str)> = dog.code.split(&format!("size=\"{paw}\" pos=\"")).skip(1).map(|p| {
            let (x, rest) = p.split_once("} {").unwrap();
            (x.strip_prefix('{').unwrap(), rest.split_once('}').unwrap().0)
        }).collect();
        assert_eq!(paws.len(), 2);
        let mut lifts = vec![];
        for (leg, (x, y)) in [(0, paws[0]), (1, paws[1])].into_iter().flat_map(|(front, p)| [(front, p), (2 + front, p)]) {
            let side = (leg / 2).to_string();
            let (x, y) = (x.replace("s/2", &format!("{side}/2")), y.replace("s/2", &format!("{side}/2")));
            let at = |k: usize| k as f64 / 120.0;
            let (mut stood, mut up) = (0, None);
            for k in 1..=144 {
                let down = formula(&y, at(k)) < ground;
                let was = formula(&y, at(k - 1)) < ground;
                if down && was {
                    let place = |t: f64| formula(group, t) + formula(&x, t);
                    assert!((place(at(k)) - place(at(k - 1))).abs() < 1e-4, "leg {leg} slides at {}", at(k));
                    stood += 1;
                } else if was {
                    up = Some(at(k));
                }
            }
            assert!(stood > 90 && stood < 110, "leg {leg}: {stood}");
            lifts.push((up.unwrap(), leg));
        }
        lifts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let order: Vec<usize> = lifts.iter().map(|l| l.1).collect();
        let first = order.iter().position(|l| *l == 0).unwrap();
        assert_eq!((0..4).map(|k| order[(first + k) % 4]).collect::<Vec<_>>(), [0, 1, 2, 3], "left hind, left front, right hind, right front");
        assert!(lifts.windows(2).all(|w| (w[1].0 - w[0].0 - 0.3).abs() < 0.02), "{lifts:?}");
        }
    }

    #[test]
    fn a_recipe_that_is_a_thing_takes_the_empty_place() {
        let words = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        let (word, r) = thing(&words("a lump of amber near the sea")).unwrap();
        assert!(word == "amber" && r.size == Some([2.3, 1.9, 1.5]) && told("a lump of amber", r.code).is_empty());
        assert!(thing(&words("the city by the sea")).is_none());
    }
}
