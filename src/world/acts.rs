use super::{Spin, V3, add, dot, mul, sub};
use super::trek::{Pose, arc, flat, mix, part, soft, toward, turn};

pub const WORDS: [(&str, Act); 6] = [("dive ", Act::Dive), ("fall ", Act::Fall), ("lie ", Act::Lie), ("kneel ", Act::Kneel), ("hang ", Act::Hang), ("swing ", Act::Swing)];
pub const ARRIVES: f32 = 0.68;
pub const REACH: f32 = 0.54;
pub const LEAP: f32 = 1.1;
const CROUCH: f32 = 0.24;
const HIP: f32 = 0.4;
const DOWN: f32 = 0.092;
const PALM: f32 = 0.045;
const PRONE: f32 = 84.0;
const BACK: f32 = -80.0;
pub const HELD: f32 = HIP + ARMS;
const ARMS: f32 = 0.65;
const SPAN: f32 = 0.42;
const SEAT: f32 = 28.0;
const G: f32 = 9.8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Stand,
    Sit,
    Dive,
    Fall,
    Lie,
    Kneel,
    Hang,
    Swing,
}

impl Act {
    pub fn whole(self) -> bool {
        !matches!(self, Act::Stand | Act::Sit)
    }

    pub fn tied(self) -> bool {
        matches!(self, Act::Hang | Act::Swing)
    }

    pub fn lasts(self, far: f32, drop: f32, tall: f32) -> f64 {
        let slow = (tall / 1.75).sqrt();
        (match self {
            Act::Dive => 0.95 * slow * (far / (0.9 * tall)).max(1.0).sqrt(),
            Act::Fall => (0.3 + (2.0 * drop.max(0.0) / G).sqrt() * 1.35).max(0.8 * slow),
            Act::Lie => 1.6 * slow,
            Act::Kneel => 0.7 * slow,
            Act::Hang => 0.7 * slow,
            _ => 0.02,
        }) as f64
    }
}

pub struct Body {
    hip: V3,
    spin: Spin,
    tall: f32,
}

impl Body {
    fn new(hip: V3, yaw: f32, tilt: f32, roll: f32, tall: f32) -> Body {
        Body { hip, spin: Spin::new([tilt, yaw, roll]), tall }
    }

    pub fn of(p: &Pose, tall: f32) -> Body {
        Body::new(add(p.at, [0.0, HIP * tall, 0.0]), p.yaw, p.tilt, p.roll, tall)
    }

    pub fn at(&self, v: V3) -> V3 {
        add(self.hip, self.spin.turn(mul(sub(v, [0.0, HIP, 0.0]), self.tall)))
    }

    pub fn pair(&self, v: V3) -> [V3; 2] {
        [self.at([-v[0], v[1], v[2]]), self.at(v)]
    }
}

fn above(mut p: V3, floor: f32) -> V3 {
    p[1] = p[1].max(floor);
    p
}

fn within(b: &Body, hands: [V3; 2]) -> [V3; 2] {
    let from = b.pair([0.108, 0.635, 0.0]);
    [0, 1].map(|i| {
        let d = sub(hands[i], from[i]);
        mix(from[i], hands[i], (SPAN * b.tall / dot(d, d).sqrt().max(1e-5)).min(1.0))
    })
}

fn both(a: [V3; 2], b: [V3; 2], k: f32) -> [V3; 2] {
    [mix(a[0], b[0], k), mix(a[1], b[1], k)]
}

fn pose(hip: V3, (yaw, tilt, roll, head): (f32, f32, f32, f32), feet: [V3; 2], hands: [V3; 2], tall: f32) -> Pose {
    Pose { at: sub(hip, [0.0, HIP * tall, 0.0]), yaw, feet, seated: 0.0, lift: 0.0, swing: 0.0, tilt, roll, head, hands: Some(hands), loose: 1.0 }
}

pub fn rest(act: Act, spot: V3, yaw: f32, tall: f32, hold: Option<[V3; 2]>) -> Pose {
    let floor = spot[1] + PALM * tall;
    match act {
        Act::Kneel => {
            let hip = add(spot, [0.0, 0.235 * tall, 0.0]);
            let foot = |x: f32, z: f32| add(spot, turn(yaw, mul([x, PALM, z], tall)));
            let b = Body::new(hip, yaw, 9.0, 0.0, tall);
            Pose { loose: 0.0, ..pose(hip, (yaw, 9.0, 0.0, 0.0), [foot(-0.075, -0.17), foot(0.08, 0.17)], within(&b, hold.unwrap_or(b.pair([0.15, 0.42, 0.2]))), tall) }
        }
        Act::Dive => {
            let hip = add(spot, [0.0, DOWN * tall, 0.0]);
            let b = Body::new(hip, yaw, PRONE, 0.0, tall);
            pose(hip, (yaw, PRONE, 0.0, -66.0), b.pair([0.075, 0.045, 0.0]).map(|f| above(f, floor)), within(&b, hold.unwrap_or(b.pair([0.08, 0.96, 0.03]).map(|h| above(h, floor)))), tall)
        }
        _ => {
            let hip = add(spot, [0.0, DOWN * tall, 0.0]);
            let b = Body::new(hip, yaw, BACK, 0.0, tall);
            let hands = if act == Act::Fall { [0.33, 0.62, -0.05] } else { [0.21, 0.36, -0.05] };
            pose(hip, (yaw, BACK, 0.0, 4.0), b.pair([0.1, 0.045, 0.0]).map(|f| above(f, floor)), b.pair(hands).map(|h| { let mut h = h; h[1] = floor; h }), tall)
        }
    }
}

fn hands_of(p: &Pose, tall: f32) -> [V3; 2] {
    p.hands.unwrap_or(Body::of(p, tall).pair([0.185, 0.37, 0.05]))
}

pub fn dives(a: &Pose, b: &Pose, u: f32, tall: f32) -> Pose {
    let hip = |p: &Pose| add(p.at, [0.0, HIP * tall, 0.0]);
    let (from, to) = (hip(a), hip(b));
    let far = flat(sub(to, from)).max(1e-4);
    let dir = { let d = sub(to, from); [d[0] / far, 0.0, d[2] / far] };
    let (ready, slide) = (0.1_f32.min(0.3 * far / tall) * tall, 0.07_f32.min(0.2 * far / tall) * tall);
    let (c, k, s) = (soft(part(u, 0.0, CROUCH)), part(u, CROUCH, ARRIVES), part(u, ARRIVES, 1.0));
    let yaw = toward(a.yaw, b.yaw, soft(part(u, 0.0, CROUCH * 0.8)));
    let along = ready * c + (far - ready - slide) * k + slide * (1.0 - (1.0 - s).powi(2));
    let low = from[1] - 0.08 * tall;
    let high = from[1] + (low - from[1]) * c + (to[1] - low) * k + (0.1 * tall + 0.05 * far) * 4.0 * k * (1.0 - k) + 0.018 * tall * arc(s * 1.6);
    let at = [from[0] + dir[0] * along, high, from[2] + dir[2] * along];
    let tilt = a.tilt + (38.0 - a.tilt) * c + (b.tilt + 6.0 - 38.0) * soft(k * 1.25) - 6.0 * soft(s * 2.0);
    let body = Body::new(at, yaw, tilt, 0.0, tall);
    let floor = to[1] - DOWN * tall + PALM * tall;
    let trail = [body.at([-0.07, 0.05, -0.05]), body.at([0.07, 0.07, 0.02])];
    let feet = [0, 1].map(|i| {
        let off = soft(part(k, 0.04 + 0.12 * i as f32, 0.42 + 0.12 * i as f32));
        above(mix(mix(a.feet[i], trail[i], off), b.feet[i], soft(s * 1.5)), floor.min(a.feet[i][1]))
    });
    let (back, front) = (body.pair([0.2, 0.44, -0.2]), body.pair([0.1, 0.94, 0.13]));
    let hold = hands_of(b, tall);
    let swung = both(both(hands_of(a, tall), back, c), front, soft(part(k, 0.0, 0.5)));
    let hands = within(&body, both(swung, hold, soft(part(k, 0.5, 1.0))).map(|h| above(h, floor.min(hold[0][1]))));
    Pose { loose: soft(k * 2.5), ..pose(at, (yaw, tilt, 0.0, a.head + (b.head - a.head) * soft(part(u, 0.1, 0.5))), feet, hands, tall) }
}

pub fn falls(a: &Pose, b: &Pose, u: f32, tall: f32, t: f64) -> Pose {
    let hip = |p: &Pose| add(p.at, [0.0, HIP * tall, 0.0]);
    let (from, to) = (hip(a), hip(b));
    let drop = from[1] - to[1];
    let deep = drop > 0.6 * tall || a.hands.is_some();
    let (k, s) = (part(u, 0.06, 0.82), part(u, 0.82, 1.0));
    let way = if deep { k } else { k * k * (1.6 - 0.6 * k) };
    let at = [from[0] + (to[0] - from[0]) * way, from[1] - drop * k * k + 0.03 * tall * arc(s), from[2] + (to[2] - from[2]) * way];
    let turned = soft(if deep { k } else { part(k, 0.05, 1.0) });
    let (tilt, roll, yaw) = (a.tilt + (b.tilt - a.tilt) * turned, a.roll * (1.0 - turned), toward(a.yaw, b.yaw, soft(k * 2.0)));
    let body = Body::new(at, yaw, tilt, roll, tall);
    let wild = (t * 13.0) as f32;
    let air = [body.at([-0.1, 0.12 + 0.05 * wild.sin(), 0.16 - 0.06 * wild.sin()]), body.at([0.1, 0.12 - 0.05 * wild.sin(), 0.16 + 0.06 * wild.sin()])];
    let floor = to[1] - DOWN * tall + PALM * tall;
    let off = soft(if deep { part(k, 0.0, 0.35) } else { part(k, 0.5, 0.95) });
    let feet = [0, 1].map(|i| above(mix(mix(a.feet[i], air[i], off), b.feet[i], soft(s)), floor.min(a.feet[i][1])));
    let reach = [body.at([-0.3, 0.72 + 0.1 * wild.cos(), 0.14]), body.at([0.3, 0.72 - 0.1 * wild.cos(), 0.14])];
    let hands = both(both(hands_of(a, tall), reach, soft(k * 3.0)), hands_of(b, tall), soft(part(u, 0.74, 0.96))).map(|h| above(h, floor));
    Pose { loose: off.max(soft(s)), ..pose(at, (yaw, tilt, roll, a.head + (b.head + 22.0 * arc(k) - a.head) * turned), feet, hands, tall) }
}

pub fn settles(act: Act, a: &Pose, b: &Pose, u: f32, tall: f32) -> Pose {
    let hip = |p: &Pose| add(p.at, [0.0, HIP * tall, 0.0]);
    let (sink, lean, legs) = if act == Act::Kneel { ((0.1, 1.0), (0.0, 1.0), (0.0, 0.55)) } else { ((0.0, 0.55), (0.42, 1.0), (0.45, 1.0)) };
    let of = |p: (f32, f32)| soft(part(u, p.0, p.1));
    let at = mix(hip(a), hip(b), of(sink));
    let bow = if act == Act::Kneel { 0.0 } else { 22.0 * arc(part(u, 0.0, 0.5)) };
    let tilt = a.tilt + (b.tilt - a.tilt) * of(lean) + bow;
    let yaw = toward(a.yaw, b.yaw, of(sink));
    let body = Body::new(at, yaw, tilt, a.roll * (1.0 - of(lean)), tall);
    let feet = [0, 1].map(|i| { let v = part(u, legs.0 + 0.1 * i as f32, legs.1 + 0.1 * i as f32); add(mix(a.feet[i], b.feet[i], soft(v)), [0.0, 0.03 * tall * arc(v), 0.0]) });
    let floor = hip(b)[1] - DOWN * tall + PALM * tall;
    let prop = body.pair([0.2, 0.44, if act == Act::Kneel { 0.1 } else { -0.16 }]).map(|h| above(h, floor));
    let hands = both(both(hands_of(a, tall), prop, soft(u * 2.5)), hands_of(b, tall), soft(part(u, 0.5, 1.0)));
    Pose { loose: if act == Act::Kneel { 0.0 } else { of(legs) }, ..pose(at, (yaw, tilt, 0.0, a.head + (b.head - a.head) * of(lean)), feet, hands, tall) }
}

pub fn rises(a: &Pose, b: &Pose, u: f32, tall: f32) -> Pose {
    let hip = |p: &Pose| add(p.at, [0.0, HIP * tall, 0.0]);
    let (from, to) = (hip(a), hip(b));
    let high = (from[1] - to[1]) / tall;
    let (gather, stand) = (soft(part(u, 0.0, 0.55)), soft(part(u, 0.4, 1.0)));
    let crouch = [to[0], to[1] + (high.max(-0.22) * tall), to[2]];
    let at = mix(mix(from, crouch, gather), to, stand);
    let bow = if high < -0.2 { 34.0 } else { 12.0 };
    let tilt = (a.tilt + (bow - a.tilt) * gather) * (1.0 - stand);
    let yaw = toward(a.yaw, b.yaw, stand);
    let body = Body::new(at, yaw, tilt, a.roll * (1.0 - gather), tall);
    let feet = [0, 1].map(|i| { let v = part(u, 0.06 + 0.12 * i as f32, 0.46 + 0.12 * i as f32); add(mix(a.feet[i], b.feet[i], soft(v)), [0.0, 0.045 * tall * arc(v), 0.0]) });
    let floor = to[1] - HIP * tall + PALM * tall;
    let push = body.pair([0.17, 0.42, 0.2]).map(|h| above(h, floor));
    let hands = both(both(hands_of(a, tall), push, gather), Body::of(b, tall).pair([0.185, 0.37, 0.05]), stand);
    Pose { loose: a.loose * (1.0 - gather), ..pose(at, (yaw, tilt, 0.0, a.head * (1.0 - gather)), feet, hands, tall) }
}

#[derive(Clone, Copy)]
pub struct Rope {
    hip: V3,
    pace: V3,
    long: f32,
    slack: f32,
    act: Act,
}

impl Rope {
    pub fn ties(act: Act, p: &Pose, pace: V3, hook: V3, tall: f32) -> Rope {
        let hip = add(p.at, [0.0, HIP * tall, 0.0]);
        let d = sub(hip, hook);
        let long = if act == Act::Hang { ARMS * tall } else { dot(d, d).sqrt().max(0.3 * tall) };
        Rope { hip, pace, long, slack: 0.0, act }
    }

    pub fn goes(&mut self, hook: V3, dt: f32) {
        for _ in 0..4 {
            let h = dt / 4.0;
            self.pace = mul(add(self.pace, [0.0, -G * h, 0.0]), 1.0 - 0.35 * h);
            let was = self.hip;
            let free = add(was, mul(self.pace, h));
            let d = sub(free, hook);
            let far = dot(d, d).sqrt().max(1e-5);
            let tight = self.act == Act::Hang || far > self.long;
            self.hip = if tight { add(hook, mul(d, self.long / far)) } else { free };
            if tight {
                let out = mul(d, 1.0 / far);
                let along = dot(self.pace, out);
                self.pace = if self.act == Act::Hang { mul(sub(self.hip, was), 1.0 / h) } else { sub(self.pace, mul(out, along.max(0.0))) };
            }
            let want = if tight { 0.0 } else { 1.0 };
            self.slack += (want - self.slack) * (h * 9.0).min(1.0);
        }
    }

    pub fn holds(&self, hook: V3, yaw: f32, tall: f32, t: f64) -> Pose {
        let d = sub(hook, self.hip);
        let up = mul(d, 1.0 / dot(d, d).sqrt().max(1e-5));
        let up = if self.act == Act::Hang { up } else { let m = mix(up, [0.0, 1.0, 0.0], 0.35 + 0.65 * self.slack); mul(m, 1.0 / dot(m, m).sqrt().max(1e-5)) };
        let own = turn(-yaw, up);
        let roll = (-own[0]).clamp(-1.0, 1.0).asin().to_degrees();
        let tilt = own[2].atan2(own[1]).to_degrees() - if self.act == Act::Swing { SEAT * (1.0 - 0.5 * self.slack) } else { 0.0 };
        let b = Body::new(self.hip, yaw, tilt, roll, tall);
        let kick = (t * 5.0) as f32;
        let drag = mul(self.pace, -0.03 * tall);
        let (feet, hands) = if self.act == Act::Hang {
            let side = turn(yaw, [0.07 * tall, 0.0, 0.0]);
            ([b.at([-0.055, 0.038, -0.05 + 0.03 * kick.sin()]), b.at([0.055, 0.042, -0.05 - 0.03 * kick.sin()])], [sub(hook, side), add(hook, side)])
        } else {
            let rope = |k: f32| add(self.hip, mul(mul(d, 1.0 / dot(d, d).sqrt().max(1e-5)), k * tall));
            let wild = (t * 12.0) as f32;
            let free = [b.at([-0.28, 0.75 + 0.08 * wild.sin(), 0.16]), b.at([0.28, 0.75 - 0.08 * wild.sin(), 0.16])];
            ([b.at([-0.09, 0.13 + 0.02 * kick.sin(), 0.2]), b.at([0.09, 0.12 - 0.02 * kick.sin(), 0.16])], both([rope(0.31), rope(0.4)], free, self.slack))
        };
        pose(self.hip, (yaw, tilt, roll, if self.act == Act::Hang { -12.0 } else { 10.0 }), feet.map(|f| add(f, drag)), hands, tall)
    }
}

pub fn hands_at(from: &Pose, now: &Pose, to: &Pose, k: f32, tall: f32) -> [V3; 2] {
    let was = from.hands.map(|h| { let d = sub(now.at, from.at); h.map(|h| add(h, mul(d, k.min(0.999)))) }).unwrap_or(hands_of(&Pose { hands: None, ..*now }, tall));
    within(&Body::of(now, tall), both(was, hands_of(to, tall), k))
}
