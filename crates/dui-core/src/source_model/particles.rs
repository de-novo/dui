//! Particle systems (Core Animation `CAEmitterLayer`, Compose `Modifier.particles`).
//!
//! A particle system never stands still. The model keeps its rules, and [`Particles::settled`]
//! gives the one frame every renderer draws: the system has run long enough that as many
//! particles end as begin, and `seed` alone decides every random part.

mod drawn;
mod settled;
#[cfg(test)]
mod tests;

pub use drawn::ParticleView;
pub use settled::Particle;

use super::drawing::{DrawImageSource, DrawInterpolation};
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
    /// Particles begin only at these places of the shape instead of anywhere in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<ParticlePlace>,
    /// How far the shape reaches towards the viewer and away, around `z`.
    #[serde(default, skip_serializing_if = "zero")]
    pub depth: f64,
    /// How far in front of the element's plane its middle lies. Depth shows only where the
    /// element is seen in perspective.
    #[serde(default, skip_serializing_if = "zero")]
    pub z: f64,
    /// Which particle of a cell is painted first. Those of a later cell lie over them all, and
    /// those that a particle sets free over their parents.
    #[serde(default, skip_serializing_if = "ParticleOrder::is_oldest_first")]
    pub order: ParticleOrder,
    /// The light of particles over one another adds up. Together they lie over what is below.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub additive: bool,
    /// The transforms of the element and around it move the particles only: each keeps its size
    /// but for its distance, and faces the viewer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faces_viewer: bool,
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
    /// A box of the width, height and depth.
    Box,
    /// An ellipsoid of the width, height and depth.
    Ball,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ParticlePlace {
    /// The ends of a line, the corners of a rectangle or box, and the middle of a round shape.
    Corners,
    /// The six sides of a box and the surface of a ball. Flat shapes are filled.
    Sides,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ParticleOrder {
    #[default]
    OldestFirst,
    NewestFirst,
    FarthestFirst,
}

impl ParticleOrder {
    fn is_oldest_first(&self) -> bool {
        *self == Self::OldestFirst
    }
}

/// What a particle shows instead of a box of its color. The color multiplies the picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParticlePicture {
    pub image: DrawImageSource,
    /// The part that is drawn, `x y width height` in shares of the picture, at its share of the
    /// particle's size. Past the picture its edge pixels go on.
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub part: [f64; 4],
    /// The width and height of the picture in pixels. Needed when the two ways below differ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels: Option<[f64; 2]>,
    /// How the picture is read where it is drawn larger than its pixels, and smaller.
    #[serde(default, skip_serializing_if = "DrawInterpolation::is_low")]
    pub enlarged: DrawInterpolation,
    #[serde(default, skip_serializing_if = "DrawInterpolation::is_low")]
    pub reduced: DrawInterpolation,
}

fn whole() -> [f64; 4] {
    [0.0, 0.0, 1.0, 1.0]
}

fn is_whole(part: &[f64; 4]) -> bool {
    *part == whole()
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
    /// How far the direction points out of the plane, towards the viewer.
    #[serde(default, skip_serializing_if = "zero")]
    pub elevation: f64,
    /// Particles leave at any angle up to this one from the direction, all around it in space.
    /// The angles are even, so that more leave near the middle.
    #[serde(default, skip_serializing_if = "zero")]
    pub cone: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub acceleration_x: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub acceleration_y: f64,
    /// Towards the viewer.
    #[serde(default, skip_serializing_if = "zero")]
    pub acceleration_z: f64,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<ParticlePicture>,
    /// What each particle sets free where it is at the moment, `rate` times in a second of its
    /// life. The direction is measured from the way its parent moves. It starts at the angle
    /// the parent has then, and its scale and color are multiplied by those of the parent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<ParticleCell>,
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

/// The rules a JSON Schema cannot express, as `(field, message)`.
pub(super) fn problems(particles: &Particles) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    let sides = [particles.width, particles.height];
    if !sides.iter().all(|side| side.is_finite() && *side >= 0.0) {
        found.push(("width".into(), "must not be negative"));
    }
    if !(particles.depth.is_finite() && particles.depth >= 0.0) {
        found.push(("depth".into(), "must not be negative"));
    }
    if particles.outline && particles.on.is_some() {
        found.push(("on".into(), "the outline is a place of its own"));
    }
    cell_problems("cells", &particles.cells, &mut found);
    found
}

fn cell_problems(pointer: &str, cells: &[ParticleCell], found: &mut Vec<(String, &'static str)>) {
    for (index, cell) in cells.iter().enumerate() {
        for (name, value) in [
            ("rate", cell.rate),
            ("lifetime", cell.lifetime),
            ("width", cell.width),
            ("height", cell.height),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                found.push((format!("{pointer}/{index}/{name}"), "must not be negative"));
            }
        }
        if let Some(message) = cell.picture.as_ref().and_then(picture_problem) {
            found.push((format!("{pointer}/{index}/picture"), message));
        }
        cell_problems(&format!("{pointer}/{index}/cells"), &cell.cells, found);
    }
}

fn picture_problem(picture: &ParticlePicture) -> Option<&'static str> {
    if !(picture.part[2] > 0.0 && picture.part[3] > 0.0) {
        return Some("the part of a picture has a positive width and height");
    }
    match picture.pixels {
        Some([width, height]) if !(width > 0.0 && height > 0.0) => {
            return Some("a picture has pixels");
        }
        None if picture.enlarged != picture.reduced => {
            return Some("two ways to read a picture need the number of its pixels");
        }
        Some(_) | None => {}
    }
    match &picture.image {
        DrawImageSource::Drawing { drawing, .. } => {
            drawing.first_invalid().map(|(_, message)| message)
        }
        DrawImageSource::Asset { .. } => None,
        DrawImageSource::Element { .. } => Some("a particle shows an asset or a drawing"),
    }
}
