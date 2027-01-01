const ALL: &str = include_str!("../assets/recipes.txt");
const MOST: usize = 4;

pub struct Recipe {
    words: Vec<&'static str>,
    pub size: Option<[f64; 3]>,
    pub what: &'static str,
    pub code: &'static str,
}

fn all() -> Vec<Recipe> {
    ALL.lines()
        .filter_map(|l| {
            let mut p = l.splitn(4, " | ");
            let words = p.next()?.split(' ').collect();
            let size: Vec<f64> = p.next()?.split(' ').filter_map(|v| v.parse().ok()).collect();
            Some(Recipe { words, size: size.try_into().ok(), what: p.next()?, code: p.next()? })
        })
        .collect()
}

pub fn thing(said: &[String]) -> Option<(String, Recipe)> {
    let all = all();
    let (word, k) = said.iter().find_map(|w| Some((w.clone(), all.iter().position(|r| r.size.is_some() && r.words.contains(&w.as_str()))?)))?;
    all.into_iter().nth(k).map(|r| (word, r))
}

pub fn told(brief: &str, film: &str) -> String {
    let low = brief.to_lowercase();
    let said: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut found: Vec<(usize, &str, Recipe)> = all()
        .into_iter()
        .filter_map(|r| {
            let (at, word) = said.iter().enumerate().find(|(_, w)| r.words.contains(w))?;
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
    fn a_recipe_that_is_a_thing_takes_the_empty_place() {
        let words = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        let (word, r) = thing(&words("a lump of amber near the sea")).unwrap();
        assert!(word == "amber" && r.size == Some([2.3, 1.9, 1.5]) && told("a lump of amber", r.code).is_empty());
        assert!(thing(&words("the city by the sea")).is_none());
    }
}
