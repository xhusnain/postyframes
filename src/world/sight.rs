use super::{V3, World, keep::{Grid, Twist}};
use std::collections::BTreeMap;

const CELLS: f32 = 90.0;
const WIDEST: f32 = 4.0;

pub struct Sight {
    pub open: f32,
    pub outside: f32,
    pub under: Vec<(usize, f32)>,
    pub behind: Vec<(String, f32)>,
    pub size: [f32; 2],
}

impl World {
    pub fn seen_of(&self, prop: usize, t: f64, lids: &[Vec<[f32; 4]>]) -> Option<Sight> {
        self.looked(prop, t, lids, true)
    }

    fn looked(&self, prop: usize, t: f64, lids: &[Vec<[f32; 4]>], quick: bool) -> Option<Sight> {
        let own = &self.props.get(prop)?.who;
        let tw = Twist::default();
        let v = self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, &tw);
        let fades = self.fades_by(t, &tw);
        let mine: Vec<bool> = (0..self.things.len()).map(|k| own.contains(&k) && fades[k] > 0.05).collect();
        let body = self.set_of(t, false, Some(&mine));
        let ahead: Vec<V3> = body.iter().flat_map(|l| l.p).collect();
        let zone = World::frame_of(&v, &ahead).map_or([-1.0, -1.0, 2.0, 2.0], |f| f.0);
        let zone = [zone[0].max(-WIDEST), zone[1].max(-WIDEST), zone[2].min(1.0 + WIDEST), zone[3].min(1.0 + WIDEST)];
        if ahead.is_empty() || zone[2] <= zone[0] || zone[3] <= zone[1] {
            return None;
        }
        let cell = ((zone[2] - zone[0]) * self.wide).max(zone[3] - zone[1]) / CELLS;
        let cell = [cell / self.wide, cell];
        let n = [0, 1].map(|i| ((zone[i + 2] - zone[i]) / cell[i]).ceil().max(1.0) as usize);
        let many = n[0] * n[1];
        let blank = || Grid { at: [zone[0], zone[1]], cell, n, inside: vec![], who: vec![0; many], near: vec![0.0; many], veil: vec![(0.0, 0); many] };
        let (mut me, mut rest) = (blank(), blank());
        body.iter().for_each(|l| me.lay(&v, l.p, 1, 1.0));
        let at = self.at_all(t);
        let far = ahead.iter().map(|p| World::frame_of(&v, &[*p]).map_or(f32::MAX, |f| f.1)).fold(0.0, f32::max);
        let clear = |k: usize| quick && self.rests(k) && World::frame_of(&v, &self.corners(k, t, &at)).is_some_and(|(b, near)| {
            near > far || (0..2).any(|c| b[c + 2] < zone[c] - cell[c] || b[c] > zone[c + 2] + cell[c])
        });
        let others: Vec<bool> = (0..self.things.len()).map(|k| {
            let th = &self.things[k];
            !own.contains(&k) && fades[k] > 0.5 && th.emit.is_none() && th.flame.is_none() && !th.soft && !clear(k)
        }).collect();
        for l in self.set_of(t, false, Some(&others)).iter() {
            let mat = self.things[l.who].mesh.mats.get(l.mat as usize).or(self.things[l.who].mesh.mats.first());
            rest.lay(&v, l.p, l.who as u32 + 1, mat.map_or(1.0, |m| m.alpha) * fades[l.who]);
        }
        let all = me.who.iter().filter(|w| **w > 0).count();
        if all == 0 {
            return None;
        }
        let (mut open, mut outside) = (0usize, 0usize);
        let (mut under, mut behind) = (BTreeMap::<usize, usize>::new(), BTreeMap::<usize, usize>::new());
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for i in (0..many).filter(|i| me.who[*i] > 0) {
            let p = [zone[0] + ((i % n[0]) as f32 + 0.5) * cell[0], zone[1] + ((i / n[0]) as f32 + 0.5) * cell[1]];
            if p.iter().any(|c| !(0.0..=1.0).contains(c)) {
                outside += 1;
            } else if let Some(k) = lids.iter().position(|b| b.iter().any(|b| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3])) {
                *under.entry(k).or_default() += 1;
            } else if rest.who[i] > 0 && rest.near[i] > me.near[i] * 1.002 {
                *behind.entry(rest.who[i] as usize - 1).or_default() += 1;
            } else {
                open += 1;
                (0..2).for_each(|c| (low[c], high[c]) = (low[c].min(p[c] - cell[c] / 2.0), high[c].max(p[c] + cell[c] / 2.0)));
            }
        }
        let share = |c: usize| c as f32 / all as f32;
        let mut named: BTreeMap<String, f32> = BTreeMap::new();
        for (k, c) in behind {
            let name = self.props.iter().filter(|p| p.named && p.who.contains(&k)).max_by_key(|p| p.who.len()).map_or_else(|| self.told(&[k], false), |p| p.name.clone());
            *named.entry(name).or_default() += share(c);
        }
        let mut behind: Vec<(String, f32)> = named.into_iter().collect();
        behind.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut under: Vec<(usize, f32)> = under.into_iter().map(|(k, c)| (k, share(c))).collect();
        under.sort_by(|a, b| b.1.total_cmp(&a.1));
        Some(Sight { open: share(open), outside: share(outside), under, behind, size: if open > 0 { [0, 1].map(|c| high[c].min(1.0) - low[c].max(0.0)) } else { [0.0; 2] } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_cover_a_thing_is_left_out_and_the_answer_stays_the_same() {
        let text = r##"<world light="day" camera="{t} 1.5 7" look="0 0.5 0">
            <mesh shape="plane" size="40 1 40" color="#88aa88"/>
            <mesh id="ball" shape="sphere" size="1" pos="{t - 1} 0.5 0" color="#cc3322"/>
            <mesh id="post" shape="box" size="0.4 3 0.4" pos="0.6 1.5 2" color="#555555"/>
            <mesh shape="box" size="9 5 1" pos="0 2.5 -6" color="#bbbbbb"/>
            <mesh shape="box" size="1 5 20" pos="-5 2.5 0" color="#bbbbbb"/>
            <mesh shape="box" size="1 1 1" pos="{2 - t} 0.5 3" color="#3344cc"/>
            <mesh shape="box" size="3 1 30" pos="0 -0.52 0" turn="0 20 0" color="#999999"/>
        </world>"##.replace("/>", "></mesh>");
        let page = scraper::Html::parse_fragment(&text);
        let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        let w = super::super::read(e, std::path::Path::new("."), 4.0, (400, 400, 30.0), &[]).unwrap();
        let ball = w.props.iter().position(|p| p.name.contains("ball")).unwrap();
        let mut hidden = 0;
        for k in 0..16 {
            let of = |quick: bool| w.looked(ball, k as f64 / 4.0, &[], quick).map(|s| (s.open, s.outside, s.behind, s.size));
            let (a, b) = (of(true), of(false));
            assert_eq!(a, b, "{k}");
            hidden += a.is_some_and(|a| !a.2.is_empty()) as usize;
        }
        assert!(hidden > 2, "{hidden}");
    }
}
