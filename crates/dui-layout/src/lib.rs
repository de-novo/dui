//! Shared platform-neutral layout for expanded source models.
//!
//! The library is pure: callers pass model values, viewport values and a text measurer.
//! It performs no file, network, process, clock, environment, or random input access.

mod engine;
mod measure;
mod style;

pub use engine::{
    BoxNode, BoxTree, LayoutError, LayoutInput, LayoutMeasurer, TextLineFragment, layout_model,
};
pub use measure::{
    DeterministicTextMeasurer, FontMetrics, TextFont, TextMeasure, TextMeasurer, TextStyle,
};
