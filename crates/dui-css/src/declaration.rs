//! CSS declaration-to-model mapping shared by stylesheet parsers.

mod background;
mod columns;
mod display;
mod font_shaping;
mod grid;
mod keyword;
mod layout;
mod list_style_image;
mod object_position;
mod outline;
mod parse;
mod scrollbar;
mod shape;
mod text;
mod text_decoration;
mod text_indent;
mod transform;
mod vector_paint;
mod zoom;

pub use font_shaping::{FONT_SHAPING_PENDING_REASON, font_shaping_inline_properties};
pub use grid::grid_preview;
pub(crate) use grid::grid_tracks;
#[cfg(test)]
pub(crate) use grid::numeric_or_calc_length;
pub use parse::declaration;

#[cfg(test)]
mod tests;
