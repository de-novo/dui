//! The foundation of the native converters: facts and results as types, the tables of
//! rules/input read as data, the register in which areas bring their kinds, and the kinds that
//! belong to no platform. It names no area: `crate::areas` lists them.

pub mod color;
pub mod convert;
pub mod fact;
pub mod fields;
pub mod kinds;
pub mod matrix;
pub mod number;
pub(crate) mod owner;
pub mod reason;
mod records;
pub mod register;
pub mod rules;

use register::Area;

/// The kinds of the foundation itself.
pub static AREA: Area = Area {
    name: "foundation",
    kinds: kinds::KINDS,
    selectors: &[owner::SELECTOR],
    groups: &[],
    controls: &[],
};
