//! A screen at one moment of its transitions and animations (source model §9).
//!
//! [`sample`] takes a model with animations and a [`Moment`] and gives the model of that
//! moment. Layout and painters read the result like any other model, so no renderer knows
//! about motion.

mod cut;
mod defaults;
pub mod easing;
mod effect;
mod geometry;
pub mod interpolate;
pub mod layout_sizes;
mod moment;
mod path;
mod placement;
mod running;
mod sample;
pub mod spring;
pub mod timing;

pub use defaults::{is_part_of as writes_part, successor, value as value_without_animation};
pub use moment::{BoxChange, LaidOutBox, Moment};
pub use sample::{MotionNote, MotionNoteKind, Sample, sample};
