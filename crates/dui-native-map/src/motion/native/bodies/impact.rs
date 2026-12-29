//! One contact between two items of UIKit's physics, or an item and a boundary: when they
//! touch, how they push on each other, and how what lies in each other is pushed apart.
//! docs/en/platform-inventory.md says how this was measured.
use super::super::table::{FINAL, gap};
use super::super::{Read, table::Math};
use super::contacts::{self, Place};
use super::shapes::Pair;
use super::{Body, World};

/// The speed above which an item comes back from what it meets.
const BOUNCING: f64 = 100.;
/// Boundaries and shapes other than boxes and circles touch this far before their edge.
pub(super) const SKIN: f64 = 0.9;
/// How deep two of them may lie in each other before they are pushed apart.
const DEPTH: f64 = 0.45;
/// How exactly UIKit looks for the moment at which they touch.
const CLOSE: f64 = DEPTH / 4.;
/// The part of the depth that one push takes away, and the depth at which it is the last.
#[derive(Clone, Copy)]
pub(super) struct Push {
    share: f64,
    last: f64,
}
pub(super) const STOPPED: Push = Push {
    share: 0.75,
    last: 1.5 * DEPTH,
};
const LYING: Push = Push {
    share: 0.2,
    last: 3. * DEPTH,
};

pub(super) fn moved(body: &mut Body, seconds: f64) {
    body.x += body.speed[0] * seconds;
    body.y += body.speed[1] * seconds;
    body.angle += body.spin * seconds;
}

/// The room between an item and what it meets at which they touch (`reach`), at which a
/// fast item is stopped (`target`), and from which the depth counts (`skin`). `core` is how
/// much of it circles take.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    skin: f64,
    target: f64,
    core: f64,
    pub reach: f64,
}
pub(super) fn limits_of(item: &Body, other: Option<&Body>) -> Limits {
    let skin = item.shape.skin + other.map_or(SKIN, |other| other.shape.skin);
    let round = item.shape.is_round() || other.is_some_and(|other| other.shape.is_round());
    let target = skin - 3. * DEPTH;
    Limits {
        skin,
        target: if round { target } else { DEPTH.max(target) },
        core: item.shape.radius + other.map_or(0., |other| other.shape.radius),
        reach: if other.is_some() || round {
            skin
        } else {
            2. * SKIN
        },
    }
}

/// Between `from` and 1, where a room that shrinks evenly from `first` to `last` is
/// `target`. UIKit tries the middle before it draws the line, and takes what is close.
fn share_of(from: f64, [first, last]: Pair, target: f64) -> f64 {
    if ((first + last) / 2. - target).abs() < CLOSE {
        return (from + 1.) / 2.;
    }
    from + ((first - target) * (1. - from)) / (first - last)
}

/// What the two are made of together.
#[derive(Clone, Copy)]
pub(super) struct Matter {
    pub elasticity: f64,
    pub friction: f64,
}
/// Where the two are nearest: the room between them, the way there, the points where they
/// press on each other, each with its room, and the point where they push.
pub(super) struct Nearest {
    pub room: f64,
    pub normal: Pair,
    pub points: Vec<(Pair, f64)>,
    pub at: Option<Pair>,
}
/// The pushes that were found for a contact.
#[derive(Clone, Copy, Default)]
pub(super) struct Kept {
    pub press: f64,
    pub slide: f64,
    pub friction: f64,
    pub bounces: bool,
}

pub(super) struct Contact {
    pub item: usize,
    pub other: Option<usize>,
    pub place: Place,
    matter: Matter,
    limits: Limits,
    /// What can move, and on which side it is.
    sides: Vec<(usize, f64)>,
    /// Whether a fast item is stopped where they touch.
    pub stops: bool,
    kept: bool,
}
impl Contact {
    pub fn new(
        world: &World,
        item: usize,
        other: Option<usize>,
        place: Place,
        matter: Matter,
    ) -> Self {
        let limits = limits_of(&world[item], other.map(|other| &world[other]));
        let sides: Vec<_> = [(Some(item), -1.), (other, 1.)]
            .into_iter()
            .filter_map(|(body, side)| Some((body?, side)))
            .filter(|&(body, _)| !world[body].anchored)
            .collect();
        // Two that move are stopped only where gravity acts on one of them.
        let falls = sides.iter().any(|&(body, _)| world[body].falls);
        let stops = !sides.is_empty() && (sides.len() < 2 || falls) && limits.target < limits.reach;
        Self {
            item,
            other,
            place,
            matter,
            limits,
            sides,
            stops,
            kept: false,
        }
    }
    pub fn bodies(&self) -> impl Iterator<Item = usize> {
        self.sides.iter().map(|&(body, _)| body)
    }
    pub fn holds(&self, body: usize) -> bool {
        self.bodies().any(|one| one == body)
    }
    fn nearest(&self, math: Math, world: &World) -> Read<Nearest> {
        contacts::nearest(self, math, world, self.limits.reach)
    }
    pub fn touches(&self, math: Math, world: &World) -> Read<bool> {
        Ok(self.nearest(math, world)?.room < self.limits.reach)
    }
    pub fn begin(&mut self, math: Math, world: &World) -> Read<Option<Press>> {
        self.kept = self.touches(math, world)?;
        self.kept.then(|| self.impact(math, world)).transpose()
    }
    /// The pushes of one contact in a step.
    pub fn impact(&self, math: Math, world: &World) -> Read<Press> {
        let Nearest { normal, at, .. } = self.nearest(math, world)?;
        Ok(Press::new(self, world, normal, at))
    }
    pub fn check(&self, world: &World, press: &Press) -> Read<()> {
        contacts::checked(self, world, press.kept)
    }
    pub fn lying(&self, math: Math, world: &mut World) -> Read<bool> {
        Ok(!self.kept || self.apart(math, world, LYING)?)
    }
    /// Pushes once at every point, and tells whether that was the last push.
    pub fn apart(&self, math: Math, world: &mut World, push: Push) -> Read<bool> {
        let mut deepest = f64::NEG_INFINITY;
        for index in 0..self.nearest(math, world)?.points.len() {
            let Nearest { points, normal, .. } = self.nearest(math, world)?;
            let Some(&(at, room)) = points.get(index) else {
                return gap(FINAL);
            };
            let depth = self.limits.skin - room;
            if depth > DEPTH {
                self.push_at(world, at, normal, push.share * (depth - DEPTH));
            }
            deepest = deepest.max(depth);
        }
        Ok(deepest < push.last - 1e-6)
    }
    /// Pushes at one point, which also turns what does not have its middle behind it.
    fn push_at(&self, world: &mut World, at: Pair, normal: Pair, by: f64) {
        let lever = |body: &Body| (at[0] - body.x) * normal[1] - (at[1] - body.y) * normal[0];
        let force = by
            / self.sides.iter().fold(0., |sum, &(body, _)| {
                let body = &world[body];
                let lever = lever(body);
                sum + 1. / body.mass + lever * lever / body.inertia
            });
        for &(body, side) in &self.sides {
            let body = &mut world[body];
            let lever = lever(body);
            body.x += (side * force * normal[0]) / body.mass;
            body.y += (side * force * normal[1]) / body.mass;
            body.angle += (side * force * lever) / body.inertia;
        }
    }
    /// The share of a step, not before `from`, after which the two come to where they stop.
    /// The way there is that of the moment looked at, and is looked up again where the room
    /// is not yet that small.
    pub fn time_to(
        &self,
        math: Math,
        world: &mut World,
        seconds: f64,
        from: f64,
    ) -> Read<Option<f64>> {
        let Limits { target, core, .. } = self.limits;
        let mut at = from;
        for _ in 0..20 {
            self.bodies()
                .for_each(|body| moved(&mut world[body], (at - 1.) * seconds));
            let Nearest { room, normal, .. } = self.nearest(math, world)?;
            self.bodies()
                .for_each(|body| moved(&mut world[body], (1. - at) * seconds));
            let parting = self.sides.iter().fold(0., |sum, &(body, side)| {
                let [x, y] = world[body].speed;
                sum + side * (normal[0] * x + normal[1] * y)
            });
            let end = room + parting * (1. - at) * seconds;
            if room + core <= 0. {
                return Ok(None);
            }
            if room <= target + CLOSE {
                return Ok(Some(at));
            }
            if end >= target - CLOSE {
                return Ok(None);
            }
            at = share_of(at, [room, end], target);
        }
        Ok(None)
    }
}

/// The pushes of one contact, which are found in turns: first against the slide, then
/// against coming closer.
pub(super) struct Press {
    bodies: Vec<(usize, f64, Pair)>,
    normal: Pair,
    along: Pair,
    across: f64,
    slide: f64,
    back: f64,
    friction: f64,
    pub kept: Kept,
}
impl Press {
    /// How a point of a contact moves with each of the two and how hard they are to move
    /// there. Without a point they are taken as they do not turn.
    fn new(contact: &Contact, world: &World, normal: Pair, at: Option<Pair>) -> Self {
        let bodies = [(Some(contact.item), 1.), (contact.other, -1.)]
            .into_iter()
            .filter_map(|(body, side)| {
                let body = body?;
                let Body { x, y, .. } = &world[body];
                Some((body, side, at.map_or([0., 0.], |at| [at[0] - x, at[1] - y])))
            })
            .collect();
        let mut press = Self {
            bodies,
            normal,
            along: [-normal[1], normal[0]],
            across: 0.,
            slide: 0.,
            back: 0.,
            friction: contact.matter.friction,
            kept: Kept::default(),
        };
        press.across = press.ease(world, press.normal);
        press.slide = press.ease(world, press.along);
        let closing = press.speed(world, press.normal);
        if closing > BOUNCING {
            press.back = contact.matter.elasticity * closing;
        }
        press
    }
    fn speed(&self, world: &World, [x, y]: Pair) -> f64 {
        self.bodies.iter().fold(0., |sum, &(body, side, [u, v])| {
            let Body { speed, spin, .. } = &world[body];
            sum + side * ((speed[0] - spin * v) * x + (speed[1] + spin * u) * y)
        })
    }
    fn ease(&self, world: &World, [x, y]: Pair) -> f64 {
        self.bodies.iter().fold(0., |sum, &(body, _, [u, v])| {
            let Body { mass, inertia, .. } = &world[body];
            sum + 1. / mass + (u * y - v * x).powi(2) / inertia
        })
    }
    fn push(&self, world: &mut World, [x, y]: Pair, impulse: f64) {
        for &(body, side, [u, v]) in &self.bodies {
            let body = &mut world[body];
            let by = side * impulse;
            body.speed[0] += by * x / body.mass;
            body.speed[1] += by * y / body.mass;
            body.spin += by * (u * y - v * x) / body.inertia;
        }
    }
    pub fn turn(&mut self, world: &mut World) {
        if self.across == 0. || self.across.is_nan() {
            return;
        }
        let Kept { press, slide, .. } = self.kept;
        let most = self.friction * press;
        let slid = most.min((-most).max(slide - self.speed(world, self.along) / self.slide));
        self.push(world, self.along, slid - slide);
        let pressed = (press + (self.speed(world, self.normal) + self.back) / self.across).max(0.);
        self.push(world, self.normal, press - pressed);
        self.kept = Kept {
            press: pressed,
            slide: slid,
            friction: self.friction,
            bounces: self.back > 0.,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_push_uses_the_lever_of_the_point() {
        let body = Body {
            mass: 2.,
            inertia: 6.,
            speed: [0., 2.],
            spin: 1.,
            ..Body::default()
        };
        let press = Press {
            bodies: vec![(0, 1., [3., 2.])],
            normal: [0., 1.],
            along: [-1., 0.],
            across: 0.,
            slide: 0.,
            back: 0.,
            friction: 0.,
            kept: Kept::default(),
        };
        let mut world = vec![body];
        assert_eq!(press.speed(&world, press.normal), 5.);
        assert_eq!(press.ease(&world, press.normal), 2.);
        press.push(&mut world, press.normal, -4.);
        assert_eq!((world[0].speed, world[0].spin), ([-0., 0.], -1.));
    }
}
