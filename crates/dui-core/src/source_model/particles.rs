//! Particle systems (Core Animation `CAEmitterLayer`, Compose `Modifier.particles`).
//!
//! A particle system never stands still. The model keeps its rules, and [`Particles::settled`]
//! gives the one frame every renderer draws: the system has run long enough that as many
//! particles end as begin, and `seed` alone decides every random part.

use serde::{Deserialize, Serialize};

/// Where the particles of `cells` begin. Lengths are pixels from the top left corner of the
/// element's border box, angles are degrees clockwise from the right, times are seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Particles {
    /// The middle of the place of birth.
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    pub shape: ParticleOrigin,
    /// Particles begin on the edge of the shape only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outline: bool,
    #[serde(default)]
    pub seed: u32,
    pub cells: Vec<ParticleCell>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ParticleOrigin {
    Point,
    /// A horizontal line of the width.
    Line,
    Rectangle,
    Ellipse,
}

/// One kind of particle. A range is centered on its value: half of it on each side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParticleCell {
    /// Births in a second.
    pub rate: f64,
    pub lifetime: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub lifetime_range: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub speed: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub speed_range: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub direction: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub direction_range: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub acceleration_x: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub acceleration_y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub scale_range: f64,
    /// Change of the scale in a second.
    #[serde(default, skip_serializing_if = "zero")]
    pub scale_speed: f64,
    /// Degrees in a second.
    #[serde(default, skip_serializing_if = "zero")]
    pub spin: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub spin_range: f64,
    /// Red, green, blue and alpha between 0 and 1.
    pub color: [f64; 4],
    #[serde(default, skip_serializing_if = "none")]
    pub color_range: [f64; 4],
    #[serde(default, skip_serializing_if = "none")]
    pub color_speed: [f64; 4],
    /// No more particles than this at one time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most: Option<u32>,
}

fn zero(value: &f64) -> bool {
    *value == 0.0
}

fn none(value: &[f64; 4]) -> bool {
    value.iter().all(zero)
}

fn one() -> f64 {
    1.0
}

/// A particle of the settled frame. `x` and `y` are its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub round: bool,
    /// Degrees clockwise.
    pub angle: f64,
    pub color: [f64; 4],
}

/// More would only repaint the same pixels.
const MOST: f64 = 10_000.0;

/// Numbers between 0 and 1 from a seed (Steele, Lea and Flood, SplitMix64).
pub(super) struct Chance(u64);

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
}

impl Particles {
    /// The particles alive in the settled frame, the oldest first.
    pub fn settled(&self) -> Vec<Particle> {
        let mut out = Vec::new();
        for (index, cell) in self.cells.iter().enumerate() {
            let longest = cell.lifetime + cell.lifetime_range.abs() / 2.0;
            let births = (longest * cell.rate).ceil().clamp(0.0, MOST) as u32;
            let mut alive: Vec<Particle> = (0..births)
                .filter_map(|birth| {
                    let age = (f64::from(birth) + 0.5) / cell.rate;
                    let seed =
                        (u64::from(self.seed) << 32) ^ ((index as u64) << 24) ^ u64::from(birth);
                    self.particle(cell, age, Chance(seed))
                })
                .take(cell.most.map_or(usize::MAX, |most| most as usize))
                .collect();
            alive.reverse();
            out.append(&mut alive);
        }
        out
    }

    fn particle(&self, cell: &ParticleCell, age: f64, mut chance: Chance) -> Option<Particle> {
        let (x, y) = self.birth(&mut chance);
        if age >= chance.around(cell.lifetime, cell.lifetime_range) {
            return None;
        }
        let speed = chance.around(cell.speed, cell.speed_range);
        let way = chance
            .around(cell.direction, cell.direction_range)
            .to_radians();
        let scale = chance.around(cell.scale, cell.scale_range) + cell.scale_speed * age;
        let angle = chance.around(cell.spin, cell.spin_range) * age;
        let mut color = [0.0; 4];
        for (part, value) in color.iter_mut().enumerate() {
            *value = (chance.around(cell.color[part], cell.color_range[part])
                + cell.color_speed[part] * age)
                .clamp(0.0, 1.0);
        }
        let moved = |start: f64, speed: f64, acceleration: f64| {
            start + speed * age + acceleration * age * age / 2.0
        };
        (scale > 0.0 && color[3] > 0.0).then(|| Particle {
            x: moved(x, speed * way.cos(), cell.acceleration_x),
            y: moved(y, speed * way.sin(), cell.acceleration_y),
            width: cell.width * scale,
            height: cell.height * scale,
            round: cell.round,
            angle,
            color,
        })
    }

    fn birth(&self, chance: &mut Chance) -> (f64, f64) {
        let (along, across) = (chance.unit(), chance.unit());
        let (dx, dy) = match self.shape {
            ParticleOrigin::Point => (0.0, 0.0),
            ParticleOrigin::Line => (along - 0.5, 0.0),
            ParticleOrigin::Rectangle if self.outline => {
                // A walk around the four sides.
                let way = along * 2.0 * (self.width + self.height);
                let (w, h) = (self.width, self.height);
                let share = |part: f64, side: f64| if side > 0.0 { part / side } else { 0.0 };
                if way < w {
                    (share(way, w) - 0.5, -0.5)
                } else if way < w + h {
                    (0.5, share(way - w, h) - 0.5)
                } else if way < 2.0 * w + h {
                    (0.5 - share(way - w - h, w), 0.5)
                } else {
                    (-0.5, 0.5 - share(way - 2.0 * w - h, h))
                }
            }
            ParticleOrigin::Rectangle => (along - 0.5, across - 0.5),
            ParticleOrigin::Ellipse => {
                let turn = along * std::f64::consts::TAU;
                let far = if self.outline {
                    0.5
                } else {
                    across.sqrt() / 2.0
                };
                (turn.cos() * far, turn.sin() * far)
            }
        };
        (self.x + dx * self.width, self.y + dy * self.height)
    }
}

/// The rules a JSON Schema cannot express, as `(field, message)`.
pub(super) fn problems(particles: &Particles) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    let sides = [particles.width, particles.height];
    if !sides.iter().all(|side| side.is_finite() && *side >= 0.0) {
        found.push(("width".into(), "must not be negative"));
    }
    for (index, cell) in particles.cells.iter().enumerate() {
        for (name, value) in [
            ("rate", cell.rate),
            ("lifetime", cell.lifetime),
            ("width", cell.width),
            ("height", cell.height),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                found.push((format!("cells/{index}/{name}"), "must not be negative"));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(cell: serde_json::Value) -> Particles {
        let mut all = serde_json::json!({
            "rate": 10, "lifetime": 2, "width": 4, "height": 4, "color": [1, 0, 0, 1]
        });
        let (Some(all), Some(own)) = (all.as_object_mut(), cell.as_object()) else {
            unreachable!()
        };
        all.extend(own.clone());
        serde_json::from_value(serde_json::json!({
            "x": 50, "y": 50, "shape": "point", "seed": 7, "cells": [all]
        }))
        .unwrap()
    }

    #[test]
    fn a_settled_frame_has_rate_times_lifetime_particles_and_never_changes() {
        // CAEmitterCell: `birthRate` a second for `lifetime` seconds are 20 at any time.
        let still = system(serde_json::json!({}));
        assert_eq!(still.settled().len(), 20);
        assert_eq!(still.settled(), still.settled());
        assert_eq!(system(serde_json::json!({"most": 5})).settled().len(), 5);
        let moving = system(serde_json::json!({"directionRange": 360, "speed": 10}));
        let mut other = moving.clone();
        other.seed = 8;
        assert_ne!(moving.settled(), other.settled());
    }

    #[test]
    fn particles_move_fade_and_turn_with_their_age() {
        // Downwards at 10 px/s and 4 px/s² more: the oldest is 1.95 s old.
        let cell = serde_json::json!({
            "speed": 10, "direction": 90, "accelerationY": 4, "spin": 90,
            "scaleSpeed": -0.5, "colorSpeed": [0, 0, 0, -0.5]
        });
        let oldest = system(cell).settled()[0];
        assert!((oldest.x - 50.0).abs() < 1e-9);
        assert!((oldest.y - (50.0 + 19.5 + 2.0 * 1.95 * 1.95)).abs() < 1e-9);
        assert!((oldest.angle - 175.5).abs() < 1e-9);
        assert!((oldest.width - 4.0 * 0.025).abs() < 1e-9);
        assert!((oldest.color[3] - 0.025).abs() < 1e-9);
    }

    #[test]
    fn particles_begin_inside_or_on_the_shape() {
        let mut all = system(serde_json::json!({"rate": 100}));
        (all.width, all.height, all.shape) = (40.0, 20.0, ParticleOrigin::Ellipse);
        let far = |item: &Particle| {
            (((item.x - 50.0) / 20.0).powi(2) + ((item.y - 50.0) / 10.0).powi(2)).sqrt()
        };
        assert!(all.settled().iter().all(|item| far(item) <= 1.0 + 1e-9));
        all.outline = true;
        assert!(
            all.settled()
                .iter()
                .all(|item| (far(item) - 1.0).abs() < 1e-9)
        );
        all.shape = ParticleOrigin::Rectangle;
        assert!(all.settled().iter().all(|item| {
            let (x, y) = ((item.x - 50.0).abs(), (item.y - 50.0).abs());
            (x - 20.0).abs() < 1e-9 && y <= 10.0 || (y - 10.0).abs() < 1e-9 && x <= 20.0
        }));
    }
}
