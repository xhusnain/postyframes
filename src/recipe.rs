const ALL: &str = include_str!("../assets/recipes.txt");
const MOST: usize = 4;

struct Recipe {
    words: Vec<&'static str>,
    what: &'static str,
    code: &'static str,
}

fn all() -> Vec<Recipe> {
    ALL.lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, " | ");
            Some(Recipe { words: p.next()?.split(' ').collect(), what: p.next()?, code: p.next()? })
        })
        .collect()
}

pub fn told(brief: &str, film: &str) -> String {
    let low = brief.to_lowercase();
    let said: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut found: Vec<(usize, &str, Recipe)> = all()
        .into_iter()
        .filter_map(|r| {
            let (at, word) = said.iter().enumerate().find(|(_, w)| r.words.contains(w))?;
            let name = r.code.split("name=\"").nth(1).and_then(|n| n.split('"').next());
            let there = name.is_some_and(|n| film.contains(&format!("name=\"{n}\""))) || ["<flame", "<steam", "<mood", "shape=\"sea\"", "shape=\"mountain\""].iter().any(|k| r.code.contains(k) && film.contains(k));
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
}
