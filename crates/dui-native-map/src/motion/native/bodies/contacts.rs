//! What holds the items of UIKit's physics apart or together: attachments, boundaries and
//! other items. Everything here changes the speeds of the items for one step.
//! docs/en/platform-inventory.md says how the constants were measured.
use super::super::Read;
use super::super::table::{Known, Math, gap};
use super::super::value::hypot;
use super::impact::{Contact, Kept, Matter, Nearest, SKIN};
use super::shapes::{Pair, SAME, Side, side_of};
use super::{Body, World, turned};

const SLOP: f64 = 0.5;
const BOUNDARY_FRICTION: f64 = 0.2;

/// Keeps an item at its length from a fixed point or the middle of another item. With a
/// frequency it does so as a spring.
#[derive(Clone)]
pub(super) struct Joint {
    pub item: usize,
    pub other: Option<usize>,
    pub anchor: Pair,
    pub offset: Pair,
    pub length: f64,
    pub frequency: f64,
    pub damping: f64,
    pulled: f64,
    pull: Pull,
}
/// The line of an attachment in a step, and what its spring gives.
#[derive(Clone, Copy, Default)]
struct Pull {
    way: Pair,
    length: f64,
    lever: f64,
    ease: f64,
    soft: f64,
    back: f64,
}
pub(super) struct Spring {
    pub length: Option<f64>,
    pub frequency: f64,
    pub damping: f64,
}
impl Joint {
    pub fn new(
        math: Math,
        world: &World,
        item: usize,
        end: (Option<usize>, Pair),
        offset: Pair,
        spring: Spring,
    ) -> Self {
        let mut joint = Self {
            item,
            other: end.0,
            anchor: end.1,
            offset,
            length: 0.,
            frequency: spring.frequency,
            damping: spring.damping,
            pulled: 0.,
            pull: Pull::default(),
        };
        joint.length = spring
            .length
            .unwrap_or_else(|| joint.line(math, world).length);
        joint
    }
    fn line(&self, math: Math, world: &World) -> Pull {
        let item = &world[self.item];
        let arm = turned(math, self.offset, item.angle);
        let end = self
            .other
            .map_or(self.anchor, |other| [world[other].x, world[other].y]);
        let way = [end[0] - item.x - arm[0], end[1] - item.y - arm[1]];
        let length = hypot(&way);
        // Closer than this the line has no direction, and nothing pulls.
        let way = if length > SLOP {
            way.map(|part| part / length)
        } else {
            [0., 0.]
        };
        let lever = arm[0] * way[1] - arm[1] * way[0];
        let other = self.other.map_or(0., |other| 1. / world[other].mass);
        Pull {
            way,
            length,
            lever,
            ease: 1. / item.mass + lever * lever / item.inertia + other,
            soft: 0.,
            back: 0.,
        }
    }
    fn give(&self, world: &mut World, impulse: f64) {
        let Pull { way, lever, .. } = self.pull;
        let item = &mut world[self.item];
        item.speed[0] -= (impulse * way[0]) / item.mass;
        item.speed[1] -= (impulse * way[1]) / item.mass;
        item.spin -= (impulse * lever) / item.inertia;
        if let Some(other) = self.other {
            let other = &mut world[other];
            other.speed[0] += (impulse * way[0]) / other.mass;
            other.speed[1] += (impulse * way[1]) / other.mass;
        }
    }
    pub fn begin(&mut self, math: Math, world: &mut World, seconds: f64) {
        let mut pull = self.line(math, world);
        let turning = 2. * std::f64::consts::PI * self.frequency;
        let stiffness = turning * turning / pull.ease;
        if self.frequency != 0. {
            pull.soft =
                1. / (seconds * ((2. * self.damping * turning) / pull.ease + seconds * stiffness));
        }
        pull.back = (pull.length - self.length) * seconds * stiffness * pull.soft;
        self.pull = pull;
        self.give(world, self.pulled);
    }
    pub fn turn(&mut self, world: &mut World) {
        let Pull {
            way: [x, y],
            lever,
            ease,
            soft,
            back,
            ..
        } = self.pull;
        let along = |[u, v]: Pair| x * u + y * v;
        let item = &world[self.item];
        let away = self.other.map_or(0., |other| along(world[other].speed));
        let apart = away - (along(item.speed) + item.spin * lever);
        let more = -(apart + back + soft * self.pulled) / (ease + soft);
        self.give(world, more);
        self.pulled += more;
    }
    /// A rigid attachment also puts the item back on its circle.
    pub fn settle(&self, math: Math, world: &mut World) -> bool {
        if self.frequency != 0. {
            return true;
        }
        let Pull {
            way, length, lever, ..
        } = self.line(math, world);
        // UIKit still counts with the lever from before the step.
        let by = (length - self.length) / self.pull.ease;
        let item = &mut world[self.item];
        item.x += (by * way[0]) / item.mass;
        item.y += (by * way[1]) / item.mass;
        item.angle += (by * lever) / item.inertia;
        if let Some(other) = self.other {
            let other = &mut world[other];
            other.x -= (by * way[0]) / other.mass;
            other.y -= (by * way[1]) / other.mass;
        }
        (length - self.length).abs() < SLOP
    }
}

/// A straight boundary along one of the axes.
#[derive(Clone, Copy)]
pub(super) struct Line {
    /// The axis that crosses it.
    pub axis: usize,
    pub at: f64,
    pub low: f64,
    pub high: f64,
}
/// What two of a contact have to each other: a circle and what it meets, or two that move
/// towards each other along an axis, `sign` being the way there.
#[derive(Clone, Copy)]
pub(super) enum Place {
    Round(Option<Line>),
    Flat {
        line: Option<Line>,
        axis: usize,
        sign: f64,
    },
}

#[derive(Clone, Copy)]
struct Flat<'a> {
    item: &'a Body,
    other: Option<&'a Body>,
    line: Option<Line>,
    axis: usize,
    sign: f64,
}
impl Body {
    fn at(&self, axis: usize) -> f64 {
        [self.x, self.y][axis]
    }
}
/// An item that has turned less than this (radians) still lies flat.
const FLAT: f64 = 0.001;
impl Flat<'_> {
    fn line_at(&self) -> f64 {
        self.line.map_or(f64::NAN, |line| line.at)
    }
    /// The room between a side of an item and what it moves towards.
    fn touching(&self) -> Read<f64> {
        let Self { axis, sign, .. } = *self;
        let target = match self.other {
            Some(other) => other.at(axis) - sign * side_of(&other.shape, axis, -sign)?.reach,
            None => self.line_at(),
        };
        let reach = side_of(&self.item.shape, axis, sign)?.reach;
        Ok((target - self.item.at(axis)) * sign - reach)
    }
    /// From where to where the two lie beside each other, so that they can meet.
    fn facing(&self) -> Read<Option<Pair>> {
        let across = 1 - self.axis;
        let width = |body: &Body, way: f64| {
            let Side { low, high, .. } = side_of(&body.shape, self.axis, way)?;
            Read::Ok([body.at(across) + low, body.at(across) + high])
        };
        let sides = [
            width(self.item, self.sign)?,
            match self.other {
                Some(other) => width(other, -self.sign)?,
                None => self
                    .line
                    .map_or([f64::NAN; 2], |line| [line.low, line.high]),
            },
        ];
        let from = sides[0][0].max(sides[1][0]);
        let to = sides[0][1].min(sides[1][1]);
        if to <= from - SAME {
            return Ok(None);
        }
        // One that touches with a corner tips over it.
        if sides.iter().any(|[low, high]| high - low < SAME) {
            return gap("turnedContact");
        }
        if to <= from {
            return Ok(None);
        }
        let middles = [Some(self.item), self.other];
        if middles
            .into_iter()
            .flatten()
            .map(|body| body.at(across))
            .any(|middle| middle < from - SAME || middle > to + SAME)
        {
            return gap("offCenterContact");
        }
        Ok(Some([to, from]))
    }
    /// One end of the side where they touch, with the room that a slight tilt leaves there.
    fn point_at(&self, across: f64, room: f64) -> Read<(Pair, f64)> {
        let Self { axis, sign, .. } = *self;
        let edge = self.item.at(axis) + sign * side_of(&self.item.shape, axis, sign)?.reach;
        let at = if axis == 0 {
            [edge, across]
        } else {
            [across, edge]
        };
        let tilt = |body: &Body| {
            body.angle * (across - body.at(1 - axis)) * sign * if axis == 0 { -1. } else { 1. }
        };
        Ok((at, room - tilt(self.item) + self.other.map_or(0., tilt)))
    }
    /// A slide pulls at the side that touches; the item stays flat while that side is wide
    /// enough.
    fn checked(&self, kept: Kept) -> Read<()> {
        let Kept {
            press,
            slide,
            friction,
            bounces,
        } = kept;
        if [Some(self.item), self.other]
            .into_iter()
            .flatten()
            .any(|body| body.angle.abs() > FLAT || body.spin.abs() > SAME)
        {
            return gap("turnedContact");
        }
        // UIKit leaves some of a slide that a bounce would stop.
        if bounces && slide.abs() > SAME && slide.abs() < friction * press - SAME {
            return gap("stoppedSlide");
        }
        let Side { reach, low, high } = side_of(&self.item.shape, self.axis, self.sign)?;
        // `slide` is to the left of the way to the other, which is down for one to the right.
        let forward = slide * self.sign * if self.axis == 0 { 1. } else { -1. } < 0.;
        let wide = if forward { high } else { -low };
        if slide.abs() * reach > press * wide + SAME {
            return gap("turnedContact");
        }
        Ok(())
    }
    /// Whether an item lies across a boundary or on another item.
    fn is_over(&self) -> Read<bool> {
        let at = self
            .other
            .map_or_else(|| self.line_at(), |other| other.at(self.axis));
        Ok(self.touching()? < 0.
            && (at - self.item.at(self.axis)) * self.sign >= 0.
            && self.facing()?.is_some())
    }
}

fn flat<'a>(
    world: &'a World,
    (item, other): (usize, Option<usize>),
    line: Option<Line>,
    (axis, sign): (usize, f64),
) -> Flat<'a> {
    Flat {
        item: &world[item],
        other: other.map(|other| &world[other]),
        line,
        axis,
        sign,
    }
}

pub(super) fn nearest(contact: &Contact, math: Math, world: &World, reach: f64) -> Read<Nearest> {
    match contact.place {
        Place::Round(line) => nearest_round(contact, math, world, line),
        Place::Flat { line, axis, sign } => {
            let flat = flat(world, (contact.item, contact.other), line, (axis, sign));
            let room = flat.touching()?;
            let mut nearest = Nearest {
                room,
                normal: if axis == 0 { [sign, 0.] } else { [0., sign] },
                points: Vec::new(),
                at: None,
            };
            if room < reach {
                match flat.facing()? {
                    Some(ends) => {
                        for across in ends {
                            nearest.points.push(flat.point_at(across, room)?);
                        }
                    }
                    None => nearest.room = f64::INFINITY,
                }
            }
            Ok(nearest)
        }
    }
}
pub(super) fn checked(contact: &Contact, world: &World, kept: Kept) -> Read<()> {
    match contact.place {
        Place::Round(_) => Ok(()),
        Place::Flat { line, axis, sign } => {
            flat(world, (contact.item, contact.other), line, (axis, sign)).checked(kept)
        }
    }
}

fn nearest_on([x, y]: Pair, [a, b]: Pair, [c, d]: Pair) -> Pair {
    let (u, v) = (c - a, d - b);
    let whole = u * u + v * v;
    let share = ((x - a) * u + (y - b) * v) / if whole == 0. { 1. } else { whole };
    let share = share.clamp(0., 1.);
    [a + share * u, b + share * v]
}
/// Circles that UIKit's physics let touch a boundary, a box or each other. A circle touches
/// at one point on the way to its middle, so that it may touch anywhere and may turn then.
fn nearest_round(
    contact: &Contact,
    math: Math,
    world: &World,
    line: Option<Line>,
) -> Read<Nearest> {
    let ball = &world[contact.item];
    let other = contact.other.map(|other| &world[other]);
    let middle = [ball.x, ball.y];
    let point = match (other, line) {
        (Some(other), _) if other.shape.is_round() => [other.x, other.y],
        (Some(other), _) => {
            let corners = other.shape.corners.as_ref().or_gap("dynamicShape")?;
            let (sin, cos) = (math.sin(other.angle), math.cos(other.angle));
            let corners: Vec<Pair> = corners
                .iter()
                .map(|[u, v]| [other.x + u * cos - v * sin, other.y + u * sin + v * cos])
                .collect();
            let far = |[x, y]: Pair| hypot(&[x - middle[0], y - middle[1]]);
            corners
                .iter()
                .zip(corners.iter().cycle().skip(1))
                .map(|(from, to)| nearest_on(middle, *from, *to))
                .reduce(|best, point| if far(point) < far(best) { point } else { best })
                .or_gap("dynamicShape")?
        }
        (
            None,
            Some(Line {
                axis,
                at,
                low,
                high,
            }),
        ) => {
            let [from, to] = [low, high].map(|end| if axis == 0 { [at, end] } else { [end, at] });
            nearest_on(middle, from, to)
        }
        (None, None) => return gap("dynamicShape"),
    };
    let way = [point[0] - middle[0], point[1] - middle[1]];
    let length = hypot(&way);
    let normal = way.map(|part| part / if length == 0. { 1. } else { length });
    let beside = other.map_or(0., |other| other.shape.radius);
    let room = length - ball.shape.radius - beside;
    // They press on each other in the middle between their skins.
    let skin = other.map_or(SKIN, |other| other.shape.skin);
    let away = ball.shape.radius + (room + ball.shape.skin - skin) / 2.;
    let at = [middle[0] + normal[0] * away, middle[1] + normal[1] * away];
    Ok(Nearest {
        room,
        normal,
        points: vec![(at, room)],
        at: Some(at),
    })
}

/// How two bodies, or a body and a boundary, give a speed back and slow a slide.
fn mixed(world: &World, item: usize, other: Option<usize>) -> Matter {
    let item = &world[item];
    let other = other.map(|other| &world[other]);
    Matter {
        elasticity: item
            .elasticity
            .max(other.map_or(0., |other| other.elasticity)),
        friction: (item.friction * other.map_or(BOUNDARY_FRICTION, |other| other.friction)).sqrt(),
    }
}

/// What one behavior names: the items, the boundaries, and whether the items meet.
#[derive(Clone)]
pub(super) struct Touching {
    pub items: Vec<usize>,
    pub lines: Vec<Line>,
    pub between: bool,
}

/// The pairs of items that may meet, each once, though more than one behavior names them.
fn pairs_of(groups: &[&Touching]) -> Vec<[usize; 2]> {
    let mut pairs: Vec<[usize; 2]> = Vec::new();
    for group in groups.iter().filter(|group| group.between) {
        for (index, &item) in group.items.iter().enumerate() {
            for &other in &group.items[index + 1..] {
                if !pairs
                    .iter()
                    .any(|pair| pair.contains(&item) && pair.contains(&other))
                {
                    pairs.push([item, other]);
                }
            }
        }
    }
    pairs
}

/// Every way in which an item can meet a boundary or another item.
pub(super) fn contacts_of(world: &World, groups: &[&Touching]) -> Read<Vec<Contact>> {
    let pairs = pairs_of(groups)
        .into_iter()
        .map(|[item, other]| (item, Some(other), None));
    let walls = groups.iter().flat_map(|group| {
        group.items.iter().flat_map(|&item| {
            group
                .lines
                .iter()
                .map(move |&line| (item, None, Some(line)))
        })
    });
    let (round, met): (Vec<_>, Vec<_>) = pairs.chain(walls).partition(|&(item, other, _)| {
        world[item].shape.is_round() || other.is_some_and(|other| world[other].shape.is_round())
    });
    let mut contacts = flat_contacts(world, &met)?;
    for (item, other, line) in round {
        let (ball, other) = match other {
            Some(other) if !world[item].shape.is_round() => (other, Some(item)),
            other => (item, other),
        };
        let matter = mixed(world, ball, other);
        contacts.push(Contact::new(world, ball, other, Place::Round(line), matter));
    }
    Ok(contacts)
}

type Met = (usize, Option<usize>, Option<Line>);
fn flat_contacts(world: &World, met: &[Met]) -> Read<Vec<Contact>> {
    let ways = [(0, -1.), (0, 1.), (1, -1.), (1, 1.)];
    let mut over = false;
    let mut found = Vec::new();
    for &(item, other, line) in met {
        let ways: Vec<_> = ways
            .into_iter()
            .filter(|(axis, _)| line.is_none_or(|line| line.axis == *axis))
            .map(|way| (way, flat(world, (item, other), line, way)))
            .collect();
        for (way, contact) in &ways {
            if !over && contact.is_over()? {
                let mut across = true;
                for (_, one) in ways.iter().filter(|(one, _)| one.0 != way.0) {
                    across = across && one.touching()? < 0.;
                }
                over = across;
            }
        }
        found.extend(
            ways.into_iter()
                .map(|(way, flat)| (item, other, line, way, flat)),
        );
    }
    if over {
        return gap("overlapAtStart");
    }
    // Seen from the start, a boundary is on one side of an item only.
    let mut contacts = Vec::new();
    for (item, other, line, (axis, sign), flat) in found {
        if flat.touching()? >= 0. {
            let place = Place::Flat { line, axis, sign };
            contacts.push(Contact::new(
                world,
                item,
                other,
                place,
                mixed(world, item, other),
            ));
        }
    }
    Ok(contacts)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_nearest_point_of_an_edge_includes_one_without_length() {
        assert_eq!(nearest_on([2., 3.], [1., 1.], [1., 1.]), [1., 1.]);
        assert_eq!(nearest_on([3., 4.], [0., 1.], [2., 1.]), [2., 1.]);
    }
    #[test]
    fn a_rigid_attachment_stops_the_way_out_of_its_length() {
        let item = Body {
            mass: 1.,
            inertia: f64::INFINITY,
            speed: [4., 0.],
            ..Body::default()
        };
        let mut world = vec![item];
        let spring = Spring {
            length: Some(6.),
            frequency: 0.,
            damping: 0.,
        };
        let math = Math::default();
        let mut joint = Joint::new(math, &world, 0, (None, [4., 0.]), [0., 0.], spring);
        joint.begin(math, &mut world, 1. / 120.);
        assert_eq!(
            (joint.pull.length, joint.pull.soft, joint.pull.back),
            (4., 0., 0.)
        );
        joint.turn(&mut world);
        assert_eq!(world[0].speed, [0., 0.]);
    }
}
