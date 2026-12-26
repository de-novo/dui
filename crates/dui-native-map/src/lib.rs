//! The converters of native platforms: one element's resolved facts as the source model.
//!
//! Pure: it depends on `dui-core` only and uses no file, network, clock, process or randomness.
//! The tables of `rules/` stay data and are compiled in. The foundation (`foundation`) knows no
//! platform; each area brings its kinds in the register, and `areas` lists the areas.

#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

pub mod android;
mod areas;
pub mod calendar;
pub mod constructors;
pub mod content;
pub mod drawing;
pub mod flutter;
pub mod foundation;
pub mod inputs;
pub mod motion;
pub mod not_ported;
pub mod placement;
pub mod preparation;
pub mod recipes;
pub mod resolution;

pub use areas::{AREAS, converter};
pub use foundation::convert::{BuildError, Converter};
pub use foundation::fact::{FactUnit, FactValue, NativeFact, Unit};
