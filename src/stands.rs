#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Where {
    On,
    Behind,
    Front,
    Above,
    Beside,
    Under,
    Inside,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tie {
    pub who: usize,
    pub how: Where,
    pub to: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: [f64; 3],
    pub size: [f64; 3],
}

const MOVES: &[&str] = &[
    "jumps", "flies", "goes", "runs", "walks", "drives", "rides", "drops", "drop", "falls", "slides", "moves", "rolls", "lands", "puts", "put", "climbs", "sails", "comes", "lifts", "pours", "steps", "hops", "leaps", "flows", "swings", "pops", "throws", "carries", "pulls", "pushes", "glides", "swims", "floats", "passes", "circles", "turns", "spins", "disappears", "appears", "hides", "shines", "grows", "rises",
];
const GROWS: [&str; 7] = ["grows", "grow", "growing", "sprouts", "blooms", "rises", "comes"];
const POTS: [&str; 4] = ["pot", "flowerpot", "planter", "vase"];
const PARTS: [&str; 9] = ["when", "while", "then", "until", "as", "after", "before", "once", "where"];

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn side(all: &[String], i: usize) -> Option<(Where, usize)> {
    let is = |k: usize, w: &str| all.get(k).is_some_and(|x| x == w);
    Some(match all[i].as_str() {
        "behind" => (Where::Behind, i + 1),
        "above" if i == 0 || !is(i - 1, "from") => (Where::Above, i + 1),
        "beside" | "alongside" => (Where::Beside, i + 1),
        "next" if is(i + 1, "to") => (Where::Beside, i + 2),
        "under" | "beneath" | "underneath" | "below" => (Where::Under, i + 1),
        "in" if is(i + 1, "front") && is(i + 2, "of") => (Where::Front, i + 3),
        "on" if is(i + 1, "top") && is(i + 2, "of") => (Where::On, i + 3),
        "on" => (Where::On, i + 1),
        "out" if is(i + 1, "of") => (Where::Inside, i + 2),
        "in" | "inside" | "from" if (i + 1..i + 4).any(|k| POTS.iter().any(|p| is(k, p))) => (Where::Inside, i + 1),
        _ => return None,
    })
}

pub fn told(text: &str, named: &dyn Fn(&[String], usize) -> Vec<usize>) -> Vec<Tie> {
    let mut out: Vec<Tie> = vec![];
    for sentence in text.split(['.', ';', '\n', '!', '?']) {
        let (mut all, mut cuts) = (vec![], vec![0]);
        for part in sentence.split([',', ':']) {
            cuts.push(all.len());
            all.extend(words(part));
        }
        cuts.extend((0..all.len()).filter(|i| PARTS.contains(&all[*i].as_str())));
        let hits: Vec<(usize, Vec<usize>)> = (0..all.len()).map(|i| (i, named(&all, i))).filter(|h| !h.1.is_empty()).collect();
        for i in 0..all.len() {
            let Some((how, from)) = side(&all, i) else { continue };
            let start = cuts.iter().copied().filter(|c| *c <= i).max().unwrap_or(0);
            let end = cuts.iter().copied().filter(|c| *c > i).min().unwrap_or(all.len());
            let before: Vec<&(usize, Vec<usize>)> = hits.iter().filter(|h| h.0 >= start && h.0 < i).collect();
            let object = (from..end.min(from + 6)).take_while(|k| side(&all, *k).is_none()).find_map(|k| hits.iter().find(|h| h.0 == k));
            let it = all.get(from).is_some_and(|w| ["it", "them"].contains(&w.as_str()));
            let who: Vec<&(usize, Vec<usize>)> = match before.last() {
                Some(last) if how == Where::Inside && all[last.0 + 1..i].iter().any(|w| GROWS.contains(&w.as_str())) => vec![*last],
                Some(last) if all[i] == "out" || all[last.0 + 1..i].iter().any(|w| MOVES.contains(&w.as_str())) => continue,
                Some(last) => {
                    let with = !it && before.len() > 1 && all[before[before.len() - 2].0..last.0].iter().any(|w| w == "with");
                    before[before.len() - if with { 2 } else { 1 }..].to_vec()
                }
                None => object.and_then(|o| hits.iter().find(|h| h.0 > o.0 && h.0 < end && h.1 != o.1)).into_iter().collect(),
            };
            let Some(first) = who.first() else { continue };
            let to = if it { hits.iter().rev().find(|h| h.0 < first.0 && h.1 != first.1).or(hits.iter().rev().find(|h| h.0 < first.0)) } else { object };
            let Some(to) = to.map(|h| h.1[0]) else { continue };
            for w in who.iter().flat_map(|h| h.1.iter().copied()) {
                if w != to && out.iter().all(|t| t.who != w) && !leads(&out, to, w) {
                    out.push(Tie { who: w, how, to });
                }
            }
        }
    }
    out
}

fn leads(ties: &[Tie], from: usize, to: usize) -> bool {
    let mut at = from;
    for _ in 0..=ties.len() {
        match ties.iter().find(|t| t.who == at) {
            Some(t) if t.to == to => return true,
            Some(t) => at = t.to,
            None => return false,
        }
    }
    true
}

pub fn around(ties: &[Tie], fixed: usize) -> Vec<Tie> {
    let turned = ties.iter().map(|t| match t.how {
        _ if t.who != fixed => Some(*t),
        Where::Behind => Some(Tie { who: t.to, how: Where::Front, to: fixed }),
        Where::Front => Some(Tie { who: t.to, how: Where::Behind, to: fixed }),
        Where::Beside => Some(Tie { who: t.to, how: Where::Beside, to: fixed }),
        _ => None,
    });
    let mut out: Vec<Tie> = vec![];
    for t in turned.flatten() {
        if t.who != t.to && out.iter().all(|o| o.who != t.who) && !leads(&out, t.to, t.who) {
            out.push(t);
        }
    }
    out
}

pub fn put(spots: &mut [Spot], ties: &[Tie], deep: Option<f64>) {
    let mut open: Vec<Tie> = ties.to_vec();
    let mut done: Vec<Tie> = vec![];
    while let Some(n) = open.iter().position(|t| open.iter().all(|o| o.who != t.to)) {
        let t = open.remove(n);
        let (a, b) = (spots[t.who].size, spots[t.to]);
        let nth = done.iter().filter(|d| d.to == t.to && d.how == t.how).count();
        let to_right = if nth % 2 == 0 { 1.0 } else { -1.0 };
        let apart = (a[0] + b.size[0]) / 2.0;
        let space = (a[2] + b.size[2]) / 2.0 + 0.35;
        let near = |z: f64| deep.map_or(z, |d| z.clamp(-((d - a[2]) / 2.0).max(0.0), ((d - a[2]) / 2.0).max(0.0)));
        let lean = |small: f64, large: f64| if large > small * 1.3 { b.size[0].max(a[0]) * 0.22 } else { apart * 0.84 };
        let spot = |to_right: f64| match t.how {
            Where::Behind => [b.at[0] + to_right * lean(b.size[1], a[1]), 0.0, near(b.at[2] - space)],
            Where::Front => [b.at[0] + to_right * lean(a[1], b.size[1]), 0.0, near(b.at[2] + space)],
            Where::Beside => [b.at[0] + to_right * (apart + 0.3), b.at[1], b.at[2]],
            Where::Above => [b.at[0] + to_right * nth as f64 * 0.3 * b.size[0], b.at[1] + b.size[1] + 0.45, b.at[2]],
            Where::On => [b.at[0] + to_right * nth.div_ceil(2) as f64 * 0.3 * b.size[0], b.at[1] + b.size[1], b.at[2]],
            Where::Inside => [b.at[0] + to_right * nth.div_ceil(2) as f64 * 0.25 * b.size[0], b.at[1] + b.size[1] * 0.86, b.at[2]],
            Where::Under => [b.at[0] + to_right * (0.2 + 0.15 * (nth / 2) as f64) * b.size[0], 0.0, b.at[2] + 0.25 * b.size[2]],
        };
        let others: Vec<Spot> = (0..spots.len()).filter(|i| *i != t.who && open.iter().all(|o| o.who != *i)).map(|i| spots[i]).collect();
        let hits = |p: [f64; 3]| others.iter().any(|o| (0..3).all(|c| {
            let (lo, hi) = if c == 1 { ((p[1], p[1] + a[1]), (o.at[1], o.at[1] + o.size[1])) } else { ((p[c] - a[c] / 2.0, p[c] + a[c] / 2.0), (o.at[c] - o.size[c] / 2.0, o.at[c] + o.size[c] / 2.0)) };
            lo.0 < hi.1 - 0.02 && lo.1 > hi.0 + 0.02
        }));
        let still = matches!(t.how, Where::On | Where::Above | Where::Under | Where::Inside);
        let mut tries = (0..40).flat_map(|k| [to_right, -to_right].map(|s| (s, k as f64 * 0.3))).map(|(s, more)| {
            let [x, y, z] = spot(s);
            [x + s * more, y, z]
        });
        spots[t.who].at = if still { spot(to_right) } else { tries.find(|p| !hits(*p)).unwrap_or(spot(to_right)) };
        done.push(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Where::*;

    fn read(text: &str, names: &[&str]) -> Vec<(String, Where, String)> {
        let named = |all: &[String], i: usize| names.iter().position(|n| all[i].strip_suffix('s').unwrap_or(&all[i]) == n.strip_suffix('s').unwrap_or(n)).into_iter().collect();
        told(text, &named).into_iter().map(|t| (names[t.who].to_string(), t.how, names[t.to].to_string())).collect()
    }

    #[test]
    fn where_things_stand_is_read_from_the_sentence() {
        let all = |v: &[(&str, Where, &str)]| v.iter().map(|t| (t.0.to_string(), t.1, t.2.to_string())).collect::<Vec<_>>();
        assert_eq!(read("A glass of cola stands next to the board and a carton of fries behind it.", &["glass", "board", "carton"]), all(&[("glass", Beside, "board"), ("carton", Behind, "board")]));
        assert_eq!(read("Behind the log is a tent with a campfire in front of it. An owl sits on a branch above the tent.", &["log", "tent", "campfire", "owl"]), all(&[("tent", Behind, "log"), ("campfire", Front, "tent"), ("owl", Above, "tent")]));
        assert_eq!(read("A shop counter has a register on it and a glass jar next to the register.", &["counter", "register", "jar"]), all(&[("register", On, "counter"), ("jar", Beside, "register")]));
        assert_eq!(read("A table with two chairs stands in front of the middle tree.", &["table", "chair", "tree"]), all(&[("table", Front, "tree"), ("chair", Front, "tree")]));
        assert_eq!(read("A bear sits next to the tower and a bed stands behind it.", &["bear", "tower", "bed"]), all(&[("bear", Beside, "tower"), ("bed", Behind, "tower")]));
        assert!(read("A ball rolls behind the box, the cat jumps on the table.", &["ball", "box", "cat", "table"]).is_empty());
        assert_eq!(read("A girl holds a can over a flower pot. Water falls into the pot, and then a sunflower grows out of it.", &["girl", "can", "pot", "sunflower"]), all(&[("sunflower", Inside, "pot")]));
        assert_eq!(read("A tulip stands in a clay pot and a cat sits in a box.", &["tulip", "pot", "cat", "box"]), all(&[("tulip", Inside, "pot")]));
        assert!(read("Two slices pop up out of the toaster.", &["slices", "toaster"]).is_empty());
        assert!(read("The camera looks from above at the cup.", &["cup"]).is_empty());
        assert_eq!(read("A cup stands behind a box. The box stands behind the cup.", &["cup", "box"]), all(&[("cup", Behind, "box")]));
    }

    #[test]
    fn things_get_the_places_they_are_told_and_never_the_same_one() {
        let one = Spot { at: [0.0; 3], size: [1.0, 1.0, 1.0] };
        let mut s = [one; 5];
        put(&mut s, &[Tie { who: 1, how: Behind, to: 0 }, Tie { who: 2, how: Behind, to: 0 }, Tie { who: 3, how: Front, to: 1 }, Tie { who: 4, how: Above, to: 2 }], None);
        assert!(s[1].at[2] < -1.0 && s[2].at[2] < -1.0 && s[1].at[0] * s[2].at[0] < 0.0, "{s:?}");
        assert!(s[3].at[2] > s[1].at[2] && s[4].at[1] > 1.0 && s[4].at[0] == s[2].at[0], "{s:?}");
        for (i, a) in s.iter().enumerate() {
            for b in &s[i + 1..] {
                assert!((0..3).any(|c| (a.at[c] - b.at[c]).abs() >= 0.98), "{s:?}");
            }
        }
        let mut tight = [one; 2];
        put(&mut tight, &[Tie { who: 1, how: Behind, to: 0 }], Some(1.6));
        assert!(tight[1].at[2] >= -0.31 && tight[1].at[0].abs() >= 0.98, "{tight:?}");
        let turned = around(&[Tie { who: 0, how: Front, to: 1 }], 0);
        assert_eq!(turned, [Tie { who: 1, how: Behind, to: 0 }]);
    }
}
