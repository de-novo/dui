//! What each behavior of an animator adds to the world: forces, attachments and what its
//! items may meet.
use super::super::table::{FINAL, Known, Math, gap, gap_of, list_in};
use super::super::value::{coerced, given, hypot, is, joins, last, spelled, truth};
use super::super::visual::missing;
use super::super::{F, Read};
use super::contacts::{Joint, Line, Spring, Touching};
use super::shapes::{Pair, pair_of};
use super::step::STEP;
use super::{Body, World, middle_of};

/// What a force of 1 does to an item of 100 × 100 points in a second.
const UNIT: f64 = 100.;
const GRAVITY: f64 = 1000.;

/// A behavior with the rule it follows and the items that it moves.
#[derive(Clone)]
pub(super) struct Behavior {
    pub rule: F,
    pub given: F,
    pub items: Vec<usize>,
}
impl Behavior {
    pub fn law(&self) -> &str {
        self.rule.string("law").unwrap_or_default()
    }
}
#[derive(Default)]
pub(super) struct Part {
    /// A push before the first step.
    pub before: Option<Force>,
    pub forces: Vec<Force>,
    pub joints: Vec<usize>,
    pub touching: Option<Touching>,
}

/// What changes the speeds of some items in a step.
pub(super) struct Force {
    items: Vec<usize>,
    law: Law,
}
enum Law {
    Gravity(Pair),
    Push {
        way: Pair,
        offset: Option<F>,
        seconds: f64,
    },
    Field(Field),
}
impl Force {
    pub fn act(&self, math: Math, world: &mut World) -> Read<()> {
        for &item in &self.items {
            match &self.law {
                Law::Gravity(way) => {
                    let speed = &mut world[item].speed;
                    *speed = [0, 1].map(|axis| speed[axis] + GRAVITY * way[axis] * STEP);
                }
                Law::Push {
                    way: [x, y],
                    offset,
                    seconds,
                } => {
                    let body = &mut world[item];
                    let [h, v] = match offset {
                        Some(offset) => from_mass(body, Some(offset))?,
                        None => [0., 0.],
                    };
                    body.speed[0] += 100. * x * seconds / body.mass;
                    body.speed[1] += 100. * y * seconds / body.mass;
                    body.spin += 100. * (h * y - v * x) * seconds / body.inertia;
                }
                Law::Field(field) => field.act(math, world, item)?,
            }
        }
        Ok(())
    }
}

/// An offset that the source leaves out is none.
fn offset_of(value: Option<&F>) -> Read<Pair> {
    let side = |name: &str| match value.and_then(|value| value.field(name)) {
        Some(side) if joins(side) => missing(name),
        side => Ok(side.map_or(0., |side| coerced(Some(side)))),
    };
    Ok([side("horizontal")?, side("vertical")?])
}
/// A point given from the middle of the item, from its centre of mass.
fn from_mass(body: &Body, offset: Option<&F>) -> Read<Pair> {
    let [x, y] = offset_of(offset)?;
    Ok([x + body.shape.middle[0], y + body.shape.middle[1]])
}

fn amount(values: &F, key: &str, other: f64) -> f64 {
    given(values, key).map_or(other, |value| coerced(Some(value)))
}

/// A direction with its length, or an angle with a magnitude.
fn way_of(math: Math, values: &F, name: &str, rest: Pair) -> Read<Pair> {
    let magnitude = amount(values, "magnitude", 1.);
    if let Some(angle) = values.field("angle") {
        let angle = coerced(Some(angle));
        return Ok([math.cos(angle), math.sin(angle)].map(|part| part * magnitude));
    }
    let Some(way) = values.field(name) else {
        return Ok(rest.map(|part| part * magnitude));
    };
    let way = pair_of(Some(way), name)?;
    Ok(match values.field("magnitude") {
        None => way,
        Some(magnitude) => way.map(|part| (part * coerced(Some(magnitude))) / hypot(&way)),
    })
}

#[derive(Clone, Copy)]
enum Kind {
    LinearGravity,
    RadialGravity,
    Spring,
    Vortex,
    Electric,
    Magnetic,
    Drag,
    Velocity,
}
struct Field {
    kind: Kind,
    strength: f64,
    falloff: f64,
    nearest: f64,
    middle: Pair,
    way: Pair,
}
impl Field {
    fn new(rule: &F, values: &F) -> Read<Self> {
        let middle = if truth(values.field("position")) {
            pair_of(values.field("position"), "position")?
        } else {
            [0., 0.]
        };
        let way = truth(values.field("direction"))
            .then(|| pair_of(values.field("direction"), "direction"))
            .transpose()?;
        if truth(values.field("region")) {
            return gap("The region of a field is not converted");
        }
        let kind = match rule.string("field").unwrap_or_default() {
            "velocityField" => Kind::Velocity,
            "linearGravityField" => Kind::LinearGravity,
            "radialGravityField" => Kind::RadialGravity,
            "springField" => Kind::Spring,
            "vortexField" => Kind::Vortex,
            "electricField" => Kind::Electric,
            "magneticField" => Kind::Magnetic,
            "dragField" => Kind::Drag,
            _ => return gap_of("The field is not known", rule.field("field")),
        };
        let way = match kind {
            Kind::Velocity | Kind::LinearGravity => way.or_gap_at(FINAL, "direction")?,
            Kind::RadialGravity
            | Kind::Spring
            | Kind::Vortex
            | Kind::Electric
            | Kind::Magnetic
            | Kind::Drag => [0., 0.],
        };
        Ok(Self {
            kind,
            strength: amount(values, "strength", 1.),
            falloff: amount(values, "falloff", amount(rule, "falloff", 0.)),
            nearest: amount(values, "minimumRadius", 0.),
            middle,
            way,
        })
    }
    /// What the field does to the speed of an item. `toward` points at the middle of the
    /// field, and `share` is the falloff, 1 at a distance of 100 points.
    fn act(&self, math: Math, world: &mut World, item: usize) -> Read<()> {
        let Self { strength, way, .. } = *self;
        let at = middle_of(math, world, item);
        let body = &mut world[item];
        if let Kind::Velocity = self.kind {
            body.speed = way.map(|part| UNIT * part);
            return Ok(());
        }
        let toward = [self.middle[0] - at[0], self.middle[1] - at[1]];
        let distance = hypot(&toward);
        let share = if self.falloff != 0. {
            (math.pow)(distance.max(self.nearest) / UNIT, -self.falloff)
        } else {
            1.
        };
        let toward = if distance != 0. {
            toward.map(|part| part / distance)
        } else {
            [0., 0.]
        };
        let Body {
            mass,
            charge,
            speed,
            ..
        } = *body;
        let more = match self.kind {
            Kind::LinearGravity | Kind::Velocity => way.map(|part| UNIT * strength * part),
            Kind::RadialGravity => toward.map(|part| UNIT * strength * share * part),
            Kind::Spring => toward.map(|part| (UNIT * strength * share * part) / mass),
            // UIKit divides this one by the mass twice.
            Kind::Vortex => {
                [toward[1], -toward[0]].map(|part| (UNIT * strength * share * part) / (mass * mass))
            }
            Kind::Electric => toward.map(|part| (-UNIT * strength * share * charge * part) / mass),
            Kind::Magnetic => {
                [speed[1], -speed[0]].map(|part| (strength * share * charge * part) / mass)
            }
            Kind::Drag => speed.map(|part| (-strength * hypot(&speed) * part) / (UNIT * mass)),
        };
        body.speed[0] += more[0] * STEP;
        body.speed[1] += more[1] * STEP;
        Ok(())
    }
}

/// A straight boundary that lies along one of the axes.
fn line_of(start: Pair, end: Pair) -> Read<Line> {
    let axis = if start[0] == end[0] {
        0
    } else if start[1] == end[1] {
        1
    } else {
        return gap("A boundary that is not upright or level is not converted");
    };
    Ok(Line {
        axis,
        at: start[axis],
        low: start[1 - axis].min(end[1 - axis]),
        high: start[1 - axis].max(end[1 - axis]),
    })
}
fn boundaries(values: &F, bounds: &F) -> Read<Vec<Line>> {
    let inside = truth(values.field("translatesReferenceBoundsIntoBoundary"));
    let size = ["width", "height"].map(|side| super::super::value::finite(bounds.field(side)));
    if inside && size.contains(&None) {
        return gap("The size of the reference view is not known");
    }
    let mut lines = list_in(values, "boundaries")?
        .iter()
        .map(|line| {
            line_of(
                pair_of(line.field("from"), "from")?,
                pair_of(line.field("to"), "to")?,
            )
        })
        .collect::<Read<Vec<_>>>()?;
    if let (true, [Some(width), Some(height)]) = (inside, size) {
        // The edges of the reference view lie a point further out than boundaries of the
        // application.
        let [x, y] = ["x", "y"].map(|side| amount(bounds, side, 0.) - 1.);
        let (right, bottom) = (x + width + 2., y + height + 2.);
        let corners = [[x, y], [right, y], [right, bottom], [x, bottom]];
        for (index, &from) in corners.iter().enumerate() {
            lines.push(line_of(from, corners[(index + 1) % 4])?);
        }
    }
    Ok(lines)
}

/// The springs of an item that snaps: two at its top left and two at its bottom right
/// corner, which at rest lead 50 points outwards.
const SNAP: (f64, f64) = (50., 4.);
fn snapped(math: Math, world: &World, item: usize, values: &F) -> Read<Vec<Joint>> {
    let point = ["snapToPoint", "snapTo", "snapPoint"]
        .into_iter()
        .find_map(|name| values.field(name));
    let [x, y] = pair_of(point, "snapPoint")?;
    let damping = values
        .field("damping")
        .map_or(0.5, |damping| coerced(Some(damping)));
    let body = &world[item];
    let [half, tall] = body.size.or_gap(FINAL)?.map(|side| side / 2.);
    let middle = body.shape.middle;
    Ok([-1., 1.]
        .into_iter()
        .flat_map(|end| {
            [[SNAP.0, 0.], [0., SNAP.0]].map(|[across, down]| {
                let anchor = [x + end * (half + across), y + end * (tall + down)];
                Joint::new(
                    math,
                    world,
                    item,
                    (None, anchor),
                    [end * half + middle[0], end * tall + middle[1]],
                    Spring {
                        length: Some(SNAP.0),
                        frequency: SNAP.1,
                        damping,
                    },
                )
            })
        })
        .collect())
}

const NO_ITEM: &str = "The item of the behavior is not known";

fn attached(math: Math, world: &World, item: usize, values: &F) -> Read<Joint> {
    let other = values
        .field("attachedTo")
        .map(|place| super::place_of(world, place).or_gap("The other item is not known"))
        .transpose()?;
    let anchor = match (other, values.field("attachedToAnchor")) {
        (Some(_), _) => [0., 0.],
        (None, anchor) if truth(anchor) => pair_of(anchor, "attachedToAnchor")?,
        (None, _) => return gap("The anchor of the attachment is not known"),
    };
    let offset = from_mass(&world[item], values.field("offsetFromCenter"))?;
    let spring = Spring {
        length: given(values, "length").map(|length| coerced(Some(length))),
        frequency: amount(values, "frequency", 0.),
        damping: amount(values, "damping", 0.),
    };
    Ok(Joint::new(
        math,
        world,
        item,
        (other, anchor),
        offset,
        spring,
    ))
}

/// What a behavior adds to the world.
pub(super) fn part_of(
    math: Math,
    world: &mut World,
    joints: &mut Vec<Joint>,
    call: &Behavior,
    bounds: &F,
) -> Read<Part> {
    let Behavior {
        rule,
        given: values,
        items,
    } = call;
    let force = |law| Force {
        items: items.clone(),
        law,
    };
    let mut part = Part::default();
    let first = items.first().copied();
    let mut hold = |made: Vec<Joint>| {
        let begin = joints.len();
        joints.extend(made);
        (begin..joints.len()).collect()
    };
    match call.law() {
        "gravity" => {
            let way = way_of(math, values, "gravityDirection", [0., 1.])?;
            for &item in items {
                world[item].falls = true;
            }
            part.forces.push(force(Law::Gravity(way)));
        }
        "push" if !is(values.field("active"), false) => {
            let way = way_of(math, values, "pushDirection", [0., 0.])?;
            let offset = values.field("targetOffsetFromCenter");
            if offset == Some(&F::Null) {
                return missing("targetOffsetFromCenter");
            }
            let offset = offset.filter(|offset| truth(Some(offset))).cloned();
            let push = |seconds| {
                force(Law::Push {
                    way,
                    offset: offset.clone(),
                    seconds,
                })
            };
            if spelled(values.field("mode")).ends_with("instantaneous") {
                part.before = Some(push(1.));
            } else {
                part.forces.push(push(STEP));
            }
        }
        "attachment" => {
            let joint = attached(math, world, first.or_gap(NO_ITEM)?, values)?;
            part.joints = hold(vec![joint]);
        }
        "snap" => {
            part.joints = hold(snapped(math, world, first.or_gap(NO_ITEM)?, values)?);
        }
        "field" => part
            .forces
            .push(force(Law::Field(Field::new(rule, values)?))),
        "collision" => {
            let mode = given(values, "collisionMode")
                .map_or_else(|| "everything".to_owned(), |mode| last(Some(mode)));
            part.touching = Some(Touching {
                items: items.clone(),
                lines: if mode == "items" {
                    Vec::new()
                } else {
                    boundaries(values, bounds)?
                },
                between: mode != "boundaries",
            });
        }
        _ => {}
    }
    Ok(part)
}
