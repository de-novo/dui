//! A screen at one moment of its transitions and animations (source model §9).
//!
//! [`sample`] takes a model with animations and a [`Moment`] and gives the model of that
//! moment. Layout and painters read the result like any other model, so no renderer knows
//! about motion. Where boxes move or resize, the place of a box follows from those around it,
//! so the sampler asks its caller to lay the moment out first.

mod copies;
mod cut;
mod defaults;
pub mod easing;
mod effect;
mod geometry;
mod held;
pub mod interpolate;
mod kept;
pub mod layout_sizes;
mod moment;
mod path;
mod placement;
mod running;
mod sample;
pub mod speed;
pub mod spring;
pub mod timing;

pub use copies::MOST_COPIES;
pub use defaults::{is_part_of as writes_part, successor, value as value_without_animation};
pub use moment::{BoxChange, LaidOutBox, Moment, Places};
pub use sample::{MotionNote, MotionNoteKind, Sample, sample};
