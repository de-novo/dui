//! The frame of a particle system that every renderer draws.

use super::{
    ParticleCell, ParticleOrder, ParticleOrigin, ParticlePicture, ParticlePlace, Particles,
};
use std::f64::consts::TAU;

/// A particle of the settled frame. `x` and `y` are its middle, and `z` its distance in front
/// of the element's plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle<'a> {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub width: f64,
    pub height: f64,
    pub round: bool,
    /// Degrees clockwise.
    pub angle: f64,
    pub color: [f64; 4],
    pub picture: Option<&'a ParticlePicture>,
}

/// More would only repaint the same pixels.
const MOST: f64 = 10_000.0;

type Vector = [f64; 3];

/// Numbers between 0 and 1 from a seed (Steele, Lea and Flood, SplitMix64).
struct Chance(u64);

impl Chance {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn around(&mut self, middle: f64, range: f64) -> f64 {
        middle + (self.unit() - 0.5) * range
    }

    /// One of `count` choices.
    fn one_of(&mut self, count: u32) -> u32 {
        ((self.unit() * f64::from(count)) as u32).min(count - 1)
    }
}

/// `way` from the x axis turned to `longitude`, clockwise in the plane, and `elevation`, out of
/// it, in radians.
fn turned([x, y, z]: Vector, longitude: f64, elevation: f64) -> Vector {
    let (up, out) = elevation.sin_cos();
    let (flat, z) = (x * out - z * up, x * up + z * out);
    let (sin, cos) = longitude.sin_cos();
    [flat * cos - y * sin, flat * sin + y * cos, z]
}

/// What a particle got at its birth, from which its place and look follow at any age.
struct Life<'a> {
    cell: &'a ParticleCell,
    length: f64,
    start: Vector,
    velocity: Vector,
    scale: f64,
    spin: f64,
    color: [f64; 4],
    /// The look of the parent at the birth.
    given: Look,
}

/// The scale, the angle in degrees and the color of a particle, before any limit.
#[derive(Clone, Copy)]
struct Look {
    scale: f64,
    angle: f64,
    color: [f64; 4],
}

const PLAIN: Look = Look {
    scale: 1.0,
    angle: 0.0,
    color: [1.0; 4],
};

/// Where a parent is, how it moves and how it looks when it sets a particle free.
struct Parent {
    at: Vector,
    velocity: Vector,
    look: Look,
}

impl<'a> Life<'a> {
    fn new(cell: &'a ParticleCell, start: Vector, chance: &mut Chance) -> Self {
        let length = chance.around(cell.lifetime, cell.lifetime_range);
        let speed = chance.around(cell.speed, cell.speed_range);
        let way = chance
            .around(cell.direction, cell.direction_range)
            .to_radians();
        let scale = chance.around(cell.scale, cell.scale_range);
        let spin = chance.around(cell.spin, cell.spin_range);
        let mut color = [0.0; 4];
        for (part, value) in color.iter_mut().enumerate() {
            *value = chance.around(cell.color[part], cell.color_range[part]);
        }
        let ahead = if cell.cone == 0.0 {
            [1.0, 0.0, 0.0]
        } else {
            let (off, along) = (chance.unit() * cell.cone).to_radians().sin_cos();
            let (sin, cos) = (chance.unit() * TAU).sin_cos();
            [along, off * cos, off * sin]
        };
        let velocity = turned(ahead, way, cell.elevation.to_radians()).map(|part| part * speed);
        Self {
            cell,
            length,
            start,
            velocity,
            scale,
            spin,
            color,
            given: PLAIN,
        }
    }

    /// The same life, set free by `parent`.
    fn from(mut self, parent: &Parent) -> Self {
        let [x, y, z] = parent.velocity;
        self.velocity = turned(self.velocity, y.atan2(x), z.atan2(x.hypot(y)));
        self.start = parent.at;
        self.given = parent.look;
        self
    }

    fn acceleration(&self) -> Vector {
        let cell = self.cell;
        [
            cell.acceleration_x,
            cell.acceleration_y,
            cell.acceleration_z,
        ]
    }

    fn look(&self, age: f64) -> Look {
        let own = |part: usize| self.color[part] + self.cell.color_speed[part] * age;
        Look {
            scale: (self.scale + self.cell.scale_speed * age).max(0.0) * self.given.scale,
            angle: self.spin * age + self.given.angle,
            color: std::array::from_fn(|part| own(part) * self.given.color[part]),
        }
    }

    fn at(&self, age: f64) -> Parent {
        let acceleration = self.acceleration();
        let each = |value: &dyn Fn(usize) -> f64| [value(0), value(1), value(2)];
        Parent {
            at: each(&|axis| {
                self.start[axis] + self.velocity[axis] * age + acceleration[axis] * age * age / 2.0
            }),
            velocity: each(&|axis| self.velocity[axis] + acceleration[axis] * age),
            look: self.look(age),
        }
    }

    fn shown(&self, age: f64) -> Option<Particle<'a>> {
        if age >= self.length {
            return None;
        }
        let Parent {
            at: [x, y, z],
            look:
                Look {
                    scale,
                    angle,
                    color,
                },
            ..
        } = self.at(age);
        let color = color.map(|part| part.clamp(0.0, 1.0));
        (scale > 0.0 && color[3] > 0.0).then_some(Particle {
            x,
            y,
            z,
            width: self.cell.width * scale,
            height: self.cell.height * scale,
            round: self.cell.round,
            angle,
            color,
            picture: self.cell.picture.as_ref(),
        })
    }
}

/// A life and how long ago it began.
type Aged<'a> = (f64, Life<'a>);

fn longest(cell: &ParticleCell) -> f64 {
    cell.lifetime + cell.lifetime_range.abs() / 2.0
}

/// How long after its birth a particle or what came of it can still be seen.
fn reach(cell: &ParticleCell) -> f64 {
    longest(cell) + cell.cells.iter().map(reach).fold(0.0, f64::max)
}

/// The seed of one birth of the cell at `index` among its siblings.
fn seed_of(seed: u64, index: usize, birth: u32) -> u64 {
    (seed << 32) ^ ((index as u64) << 24) ^ u64::from(birth)
}

impl Particles {
    /// The particles alive in the settled frame, in the order they are painted in.
    pub fn settled(&self) -> Vec<Particle<'_>> {
        let mut out = Vec::new();
        for (index, cell) in self.cells.iter().enumerate() {
            let births = (reach(cell) * cell.rate).ceil().clamp(0.0, MOST) as u32;
            let lives = (0..births).map(|birth| {
                let age = (f64::from(birth) + 0.5) / cell.rate;
                let mut chance = Chance(seed_of(u64::from(self.seed), index, birth));
                let start = self.birth(&mut chance);
                (age, Life::new(cell, start, &mut chance))
            });
            self.show(cell, lives.collect(), &mut out);
        }
        out
    }

    /// Adds the living of one cell, and then what they and the dead have set free.
    fn show<'a>(&self, cell: &'a ParticleCell, lives: Vec<Aged<'a>>, out: &mut Vec<Particle<'a>>) {
        let mut alive: Vec<Particle> = lives
            .iter()
            .filter_map(|(age, life)| life.shown(*age))
            .take(cell.most.map_or(usize::MAX, |most| most as usize))
            .collect();
        match self.order {
            ParticleOrder::NewestFirst => {}
            ParticleOrder::OldestFirst => alive.reverse(),
            ParticleOrder::FarthestFirst => {
                alive.reverse();
                alive.sort_by(|a, b| a.z.total_cmp(&b.z));
            }
        }
        out.append(&mut alive);
        for (index, inner) in cell.cells.iter().enumerate() {
            let mut freed: Vec<Aged> = Vec::new();
            for (number, (age, parent)) in lives.iter().enumerate() {
                let seed = u64::from(self.seed) ^ (number as u64 + 1).rotate_left(16);
                self.free(inner, (*age, parent), (seed, index), &mut freed);
            }
            freed.sort_by(|a, b| a.0.total_cmp(&b.0));
            self.show(inner, freed, out);
        }
    }

    /// Adds what `parent` has set free of `cell` that may still be seen. One that stands still
    /// has no way to measure a direction from, and sets nothing free.
    fn free<'a>(
        &self,
        cell: &'a ParticleCell,
        (age, parent): (f64, &Life<'_>),
        (seed, index): (u64, usize),
        out: &mut Vec<Aged<'a>>,
    ) {
        let births = (parent.length.min(age) * cell.rate)
            .floor()
            .clamp(0.0, MOST) as u32;
        for birth in 1..=births {
            let moment = f64::from(birth) / cell.rate;
            let since = age - moment;
            let from = parent.at(moment);
            let still = from.velocity == [0.0; 3];
            if still || moment >= parent.length || since >= reach(cell) || out.len() as f64 >= MOST
            {
                continue;
            }
            let mut chance = Chance(seed_of(seed, index, birth));
            out.push((since, Life::new(cell, from.at, &mut chance).from(&from)));
        }
    }

    fn birth(&self, chance: &mut Chance) -> Vector {
        let (along, across) = (chance.unit(), chance.unit());
        let place = if self.on == Some(ParticlePlace::Corners) {
            self.corner(chance)
        } else {
            self.inside(along, across, chance)
        };
        let size = [self.width, self.height, self.depth];
        let middle = [self.x, self.y, self.z];
        std::array::from_fn(|axis| middle[axis] + place[axis] * size[axis])
    }

    fn corner(&self, chance: &mut Chance) -> Vector {
        let mut end = || f64::from(chance.one_of(2)) - 0.5;
        match self.shape {
            ParticleOrigin::Point | ParticleOrigin::Ellipse | ParticleOrigin::Ball => [0.0; 3],
            ParticleOrigin::Line => [end(), 0.0, 0.0],
            ParticleOrigin::Rectangle => [end(), end(), 0.0],
            ParticleOrigin::Box => [end(), end(), end()],
        }
    }

    /// A place of the shape in shares of its size from its middle.
    fn inside(&self, along: f64, across: f64, chance: &mut Chance) -> Vector {
        match self.shape {
            ParticleOrigin::Point => [0.0; 3],
            ParticleOrigin::Line => [along - 0.5, 0.0, 0.0],
            ParticleOrigin::Rectangle if self.outline => {
                let [x, y] = walk(along, [self.width, self.height]);
                [x, y, 0.0]
            }
            ParticleOrigin::Rectangle => [along - 0.5, across - 0.5, 0.0],
            ParticleOrigin::Ellipse => {
                let (sin, cos) = (along * TAU).sin_cos();
                let far = if self.outline {
                    0.5
                } else {
                    across.sqrt() / 2.0
                };
                [cos * far, sin * far, 0.0]
            }
            ParticleOrigin::Box => self.in_box(along, across, chance),
            ParticleOrigin::Ball => {
                let z = across * 2.0 - 1.0;
                let far = if self.outline || self.on.is_some() {
                    0.5
                } else {
                    chance.unit().cbrt() / 2.0
                };
                let (sin, cos) = (along * TAU).sin_cos();
                let flat = (1.0 - z * z).max(0.0).sqrt();
                [cos * flat * far, sin * flat * far, z * far]
            }
        }
    }

    /// In a box, on its sides or on its edges, each in proportion to its size.
    fn in_box(&self, along: f64, across: f64, chance: &mut Chance) -> Vector {
        let size = [self.width, self.height, self.depth];
        let mut place = [along - 0.5, across - 0.5, chance.unit() - 0.5];
        if !self.outline && self.on.is_none() {
            return place;
        }
        // An edge runs along one axis, and a side lies across one.
        let weight = |axis: usize| {
            let (next, last) = ((axis + 1) % 3, (axis + 2) % 3);
            if self.outline {
                size[axis]
            } else {
                size[next] * size[last]
            }
        };
        let share = chance.unit() * (weight(0) + weight(1) + weight(2));
        let axis = if share < weight(0) {
            0
        } else if share < weight(0) + weight(1) {
            1
        } else {
            2
        };
        for (other, part) in place.iter_mut().enumerate() {
            if (other == axis) != self.outline {
                *part = f64::from(chance.one_of(2)) - 0.5;
            }
        }
        place
    }
}

/// The place after `share` of a walk around the four sides of a rectangle.
fn walk(share: f64, [w, h]: [f64; 2]) -> [f64; 2] {
    let way = share * 2.0 * (w + h);
    let share = |part: f64, side: f64| if side > 0.0 { part / side } else { 0.0 };
    if way < w {
        [share(way, w) - 0.5, -0.5]
    } else if way < w + h {
        [0.5, share(way - w, h) - 0.5]
    } else if way < 2.0 * w + h {
        [0.5 - share(way - w - h, w), 0.5]
    } else {
        [-0.5, 0.5 - share(way - 2.0 * w - h, h)]
    }
}
