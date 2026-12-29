//! Items that UIKit's physics move (`UIDynamicAnimator`): the places they take, as keyframes
//! (source model §9). The laws and constants were measured with
//! scripts/platforms/uikit-motion-host, and snapping with uikit-simulator-host.
//!
//! A fact with `motion: "bodies"` has the `items` with `center`, `size` and maybe `id`, the
//! `behaviors` as calls, each with the places of its `items` in that list, the `item` that
//! the element is, and for a movement that never rests the `seconds` to show. Its `changes`
//! are what the application does while the animator runs, each `at` so many seconds:
//! `removes` names places in the list of behaviors or is `all`, and `item` puts that item at
//! its `center` and `angle`.
mod contacts;
mod impact;
mod laws;
mod shapes;
mod step;

use super::table::{Known, Math, gap, gap_at, gap_of, list_in, list_of, number_of, prep, rule_of};
use super::tracks::part_track;
use super::value::{coerced, finite, is, nearest, rec, spelled, truth};
use super::{Cx, F, Read, prepare};
use crate::motion::arguments::by_name;
use contacts::{Joint, Touching, contacts_of};
use impact::Contact;
use laws::{Behavior, Part};
use shapes::{Member, Pair, Shape, group_shape, pair_of, shape_of};
use step::STEP;

type World = Vec<Body>;

#[derive(Clone, Debug, Default)]
struct Body {
    x: f64,
    y: f64,
    angle: f64,
    shape: Shape,
    speed: Pair,
    spin: f64,
    turns: bool,
    anchored: bool,
    falls: bool,
    density: f64,
    elasticity: f64,
    friction: f64,
    resistance: f64,
    angular_resistance: f64,
    charge: f64,
    mass: f64,
    inertia: f64,
    size: Option<Pair>,
    /// The group that moves the item, and the way there from the middle of the group.
    group: Option<usize>,
    away: Pair,
    is_group: bool,
}
impl Body {
    /// An item at its centre of mass.
    fn placed([x, y]: Pair, shape: Shape) -> Self {
        let mut body = Self {
            x: x - shape.middle[0],
            y: y - shape.middle[1],
            shape,
            ..Self::default()
        };
        body.reset();
        body
    }
    /// An item keeps these values where no `UIDynamicItemBehavior` sets them.
    fn reset(&mut self) {
        self.density = 1.;
        self.elasticity = 0.2;
        self.friction = 0.2;
        self.resistance = 0.1;
        self.angular_resistance = 0.1;
        self.charge = 0.;
        self.turns = true;
        self.anchored = false;
    }
    /// How an item has turned. UIKit turns a group in steps of 1/5000.
    fn turn(&self) -> f64 {
        if self.is_group {
            nearest(self.angle * 5000.) / 5000.
        } else {
            self.angle
        }
    }
}
fn turned(math: Math, [x, y]: Pair, angle: f64) -> Pair {
    let (sin, cos) = (math.sin(angle), math.cos(angle));
    [x * cos - y * sin, x * sin + y * cos]
}

fn body_of(item: &F) -> Read<Body> {
    let part = |at: &str, side: &str| finite(item.at(at).field(side));
    let known = [
        part("center", "x"),
        part("center", "y"),
        part("size", "width"),
        part("size", "height"),
    ];
    let [Some(x), Some(y), Some(width), Some(height)] = known else {
        return gap("The place or size of the item is not known");
    };
    let size = [width, height];
    Ok(Body {
        size: Some(size),
        ..Body::placed([x, y], shape_of(size, item)?)
    })
}

/// The place in the list that a number of the source names.
fn place_of(world: &World, place: &F) -> Option<usize> {
    let place = place.number()?;
    (place >= 0. && place.fract() == 0. && place < world.len() as f64).then_some(place as usize)
}

/// The items of an animator. One with `members` moves the items at those places.
fn bodies_of(items: &[F]) -> Read<World> {
    let is_group = |item: &F| truth(item.field("members"));
    let mut world: World = items
        .iter()
        .map(|item| {
            if is_group(item) {
                Ok(Body::default())
            } else {
                body_of(item)
            }
        })
        .collect::<Read<_>>()?;
    for (index, item) in items.iter().enumerate().filter(|(_, item)| is_group(item)) {
        let held = list_in(item, "members")?
            .iter()
            .map(|place| {
                place_of(&world, place)
                    .filter(|&place| !is_group(&items[place]))
                    .or_gap("The items of the group are not known")
            })
            .collect::<Read<Vec<_>>>()?;
        let from: Vec<Member> = held
            .iter()
            .map(|&place| {
                let center = items[place].at("center");
                Member {
                    at: ["x", "y"].map(|side| coerced(center.field(side))),
                    size: world[place].size.unwrap_or_default(),
                    shape: world[place].shape.clone(),
                }
            })
            .collect();
        let (middle, shape) = group_shape(&from);
        world[index] = Body {
            is_group: true,
            ..Body::placed(middle, shape)
        };
        for (place, member) in held.into_iter().zip(from) {
            world[place].group = Some(index);
            world[place].away = [member.at[0] - middle[0], member.at[1] - middle[1]];
        }
    }
    Ok(world)
}

/// Where the middle of an item is. UIKit puts a group at whole points.
fn middle_of(math: Math, world: &World, item: usize) -> Pair {
    let body = &world[item];
    if let Some(group) = body.group {
        let middle = middle_of(math, world, group);
        let away = turned(math, body.away, world[group].turn());
        return [middle[0] + away[0], middle[1] + away[1]];
    }
    let away = turned(math, body.shape.middle, body.angle);
    let middle = [body.x + away[0], body.y + away[1]];
    if body.is_group {
        middle.map(nearest)
    } else {
        middle
    }
}
/// The place of every item: `[x, y, angle]`.
pub(crate) type Places = Vec<[f64; 3]>;
fn places_of(math: Math, world: &World) -> Places {
    (0..world.len())
        .map(|item| {
            let [x, y] = middle_of(math, world, item);
            let turns = world[item].group.unwrap_or(item);
            [x, y, world[turns].turn()]
        })
        .collect()
}

struct State {
    world: World,
    bounds: F,
    calls: Vec<Option<Behavior>>,
    parts: Vec<Part>,
    joints: Vec<Joint>,
    contacts: Vec<Contact>,
}

const GROUPED: &str = "A behavior moves an item of a group";

fn behavior_of(platform: &str, world: &World, free: &[usize], call: &F) -> Read<Behavior> {
    let name = call.field("type");
    let Some(rule) = rule_of(platform, "behaviors", &spelled(name))? else {
        return gap_of("The behavior is not known", name);
    };
    if let Some(open) = rule.string("open") {
        return gap_of(open, name);
    }
    let given = by_name(call.at("arguments"));
    let reads: Vec<&str> = rule
        .at("reads")
        .items()
        .iter()
        .filter_map(F::text)
        .collect();
    let unset = call.at("unset").items().iter().filter_map(F::text);
    let names = given.pairs().iter().map(|(name, _)| name.as_str());
    for name in names.chain(unset) {
        if !reads.contains(&name) {
            return gap_at("An argument of the behavior is not converted", name);
        }
    }
    let items = match super::value::given(call, "items") {
        None => free.to_vec(),
        Some(_) => list_in(call, "items")?
            .iter()
            .map(|place| {
                let place =
                    place_of(world, place).or_gap("The item of the behavior is not known")?;
                if world[place].group.is_some() {
                    return gap(GROUPED);
                }
                Ok(place)
            })
            .collect::<Read<_>>()?,
    };
    Ok(Behavior { rule, given, items })
}

impl State {
    fn new(math: Math, fact: &F) -> Read<Self> {
        let platform = fact.string("platform").unwrap_or_default();
        let items = fact.at("items").items();
        if items.is_empty() {
            return gap("The items of the animator are not known");
        }
        let world = bodies_of(items)?;
        let free: Vec<usize> = (0..world.len())
            .filter(|&place| world[place].group.is_none())
            .collect();
        let behaviors = match fact.field("behaviors") {
            Some(_) => list_of(fact, "behaviors")?,
            None => &[],
        };
        let calls = behaviors
            .iter()
            .map(|call| behavior_of(platform, &world, &free, call).map(Some))
            .collect::<Read<Vec<_>>>()?;
        let mut state = Self {
            world,
            bounds: fact.at("bounds").clone(),
            calls,
            parts: Vec::new(),
            joints: Vec::new(),
            contacts: Vec::new(),
        };
        for call in state.calls.iter().flatten() {
            if call.law() == "matter" {
                thrown(&mut state.world, call)?;
            }
        }
        state.set_matter()?;
        for call in state.calls.iter().flatten() {
            state.parts.push(laws::part_of(
                math,
                &mut state.world,
                &mut state.joints,
                call,
                &state.bounds,
            )?);
        }
        state.join()?;
        for push in state.parts.iter().filter_map(|part| part.before.as_ref()) {
            push.act(math, &mut state.world)?;
        }
        Ok(state)
    }
    fn join(&mut self) -> Read<()> {
        let groups: Vec<&Touching> = self
            .parts
            .iter()
            .filter_map(|part| part.touching.as_ref())
            .collect();
        self.contacts = contacts_of(&self.world, &groups)?;
        Ok(())
    }
    /// What the items are made of, from the behaviors that say so.
    fn set_matter(&mut self) -> Read<()> {
        for Behavior { given, items, .. } in self
            .calls
            .iter()
            .flatten()
            .filter(|call| call.law() == "matter")
        {
            for &item in items {
                let body = &mut self.world[item];
                for (name, part) in [
                    ("density", &mut body.density),
                    ("elasticity", &mut body.elasticity),
                    ("friction", &mut body.friction),
                    ("resistance", &mut body.resistance),
                    ("angularResistance", &mut body.angular_resistance),
                    ("charge", &mut body.charge),
                ] {
                    if let Some(value) = given.field(name) {
                        *part = number_of("iOS", Some(value), name)?;
                    }
                }
                body.anchored |= truth(given.field("isAnchored"));
                body.turns &= !is(given.field("allowsRotation"), false);
            }
        }
        for body in &mut self.world {
            body.mass = if body.anchored {
                f64::INFINITY
            } else {
                body.density * body.shape.area / 10000.
            };
            body.inertia = if body.anchored || !body.turns {
                f64::INFINITY
            } else {
                body.mass * body.shape.spread
            };
            if body.anchored {
                body.speed = [0., 0.];
                body.spin = 0.;
            }
        }
        Ok(())
    }
    /// The animator goes on without some of its behaviors. An item keeps its speed, and is
    /// again made of what the others say.
    fn without(&mut self, removes: &F) -> Read<()> {
        let all = removes.text() == Some("all");
        if !all && !matches!(removes, F::List(_)) {
            return gap("The behaviors that end are not known");
        }
        for index in 0..self.calls.len() {
            let named = removes
                .items()
                .iter()
                .any(|item| item.number() == Some(index as f64));
            if all || named {
                self.calls[index] = None;
                self.parts[index] = Part::default();
            }
        }
        for (item, body) in self.world.iter_mut().enumerate() {
            let holds = |call: &&Behavior| call.items.contains(&item);
            let mut left = self.calls.iter().flatten().filter(holds);
            body.falls = left.clone().any(|call| call.law() == "gravity");
            if left.next().is_none() {
                body.speed = [0., 0.];
                body.spin = 0.;
            }
            body.reset();
        }
        self.set_matter()?;
        self.join()
    }
    /// The application has put an item somewhere else and told the animator.
    fn put_at(&mut self, math: Math, change: &F) -> Read<()> {
        let item = place_of(&self.world, change.at("item"))
            .or_gap("The item of the element is not known")?;
        let body = &mut self.world[item];
        if body.group.is_some() || body.is_group {
            return gap(GROUPED);
        }
        if let Some(angle) = change.field("angle") {
            body.angle = (coerced(Some(angle)) * std::f64::consts::PI) / 180.;
        }
        if let Some(center) = change.field("center").filter(|at| truth(Some(at))) {
            let away = turned(math, body.shape.middle, body.angle);
            body.x = coerced(center.field("x")) - away[0];
            body.y = coerced(center.field("y")) - away[1];
        }
        Ok(())
    }
}

fn thrown(world: &mut World, call: &Behavior) -> Read<()> {
    for &item in &call.items {
        let velocity = call.given.field("linearVelocity");
        let [x, y] = if truth(velocity) {
            pair_of(velocity, "linearVelocity")?
        } else {
            [0., 0.]
        };
        let body = &mut world[item];
        body.speed[0] += x;
        body.speed[1] += y;
        body.spin += super::value::given(&call.given, "angularVelocity")
            .map_or(0., |spin| coerced(Some(spin)));
    }
    Ok(())
}

/// The places of every item after each step of 1/120 second.
pub(crate) fn body_places(math: Math, fact: &F, steps: usize) -> Read<Vec<Places>> {
    let mut state = State::new(math, fact)?;
    let mut places = vec![places_of(math, &state.world)];
    let changes = match super::value::given(fact, "changes") {
        Some(_) => list_in(fact, "changes")?,
        None => &[],
    };
    let begins = |change: &F| (nearest(coerced(change.field("at")) / STEP) - 1.).max(0.);
    for count in 0..steps {
        for change in changes.iter().filter(|one| begins(one) == count as f64) {
            let removes = change.field("removes");
            match removes.filter(|removes| truth(Some(removes))) {
                Some(removes) => state.without(removes)?,
                None => state.put_at(math, change)?,
            }
        }
        step::step(math, &mut state)?;
        places.push(places_of(math, &state.world));
    }
    Ok(places)
}

/// The movement of the element among the items.
pub(super) fn body_motion(c: &Cx, platform: &str, fact: &F) -> Read<F> {
    let seconds = fact.field("seconds");
    let steps = prep(
        prepare::Action::Steps,
        rec! {"seconds" => seconds, "step" => STEP},
    )?;
    let item = fact.field("item").map_or(0., |item| coerced(Some(item)));
    let places = body_places(c.math, fact, coerced(Some(&steps)) as usize)?
        .iter()
        .map(|row| {
            row.get(item as usize)
                .filter(|_| item >= 0. && item.fract() == 0.)
                .map(|place| place.to_vec())
                .or_gap("The item of the element is not known")
        })
        .collect::<Read<Vec<_>>>()?;
    let trace = prep(
        prepare::Action::Trace,
        rec! {"places" => places, "fixed" => seconds.is_some(), "step" => STEP},
    )?;
    let frames = |value: fn(&[F]) -> Option<F>| -> Vec<F> {
        trace
            .at("kept")
            .items()
            .iter()
            .map(|row| {
                let row = row.items();
                rec! {"offset" => row.first(), "value" => value(row)}
            })
            .collect()
    };
    let mut tracks = vec![part_track(
        platform,
        &rec! {"part" => "translate"},
        &frames(|row| Some(rec! {"x" => row.get(1), "y" => row.get(2)})),
        Some(&F::Text("px".into())),
    )?];
    if truth(trace.field("rotate")) {
        tracks.push(part_track(
            platform,
            &rec! {"part" => "rotate"},
            &frames(|row| row.get(3).cloned()),
            None,
        )?);
    }
    Ok(rec! {
        "trigger" => fact.field("trigger"),
        "timing" => rec! {"durationMs" => trace.field("durationMs"), "fill" => "both"},
        "tracks" => tracks,
    })
}
