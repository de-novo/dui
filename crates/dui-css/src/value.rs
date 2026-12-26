//! Platform-neutral CSS scalar, shorthand, and alignment value parsing.

mod alignment;
mod angle;
mod color;
mod columns;
mod flex;
mod font_family;
mod grid;
mod ident;
mod length;
mod named_color;
mod shorthand;
mod size;
mod spacing;
mod text;
mod transform;
mod unit;
pub mod white_space;

pub use alignment::{alignment_keyword, alignment_shorthand, flex_keyword, unresolved_alignment};
pub(crate) use angle::{angle_degrees_public, angle_or_zero};
pub(crate) use color::color_like;
pub use color::{alpha_mix, color, light_dark, system_color_keyword, with_alpha};
pub use columns::columns_shorthand;
pub use flex::flex_flow;
pub use font_family::{font_family_list, font_family_parts};
pub use grid::areas::grid_template_areas;
pub(crate) use grid::areas::grid_template_areas_matrix_invalid;
pub use grid::lines::{grid_line_pair, grid_line_value, numeric_grid_span};
pub use grid::shorthand::{
    GridShorthandParts, GridTemplateParts, grid_area_lines, grid_shorthand, grid_template_shorthand,
};
pub(crate) use grid::tracks::grid_length;
pub use grid::tracks::{NUMERIC_GRID_SPAN_REASON, grid_tracks};
pub use ident::css_ident;
pub use length::{
    border_spacing, border_width_keyword_px, css_components, export_value, length,
    nonnegative_length,
};
pub use shorthand::shorthand;
pub use size::{aspect_ratio, grow_factor, invalid_svg_size_attribute, size_property, size_value};
pub use spacing::{PADDING, gap_shorthand, spacing, spacing_value, uniform_gap};
pub use text::{letter_spacing, line_height, word_spacing};
pub(crate) use transform::perspective_axis;
pub use transform::{
    rotate_value, scale_value, svg_transform_attribute_value, transform_origin,
    transform_origin_depth, transform_value, translate_value,
};
pub(crate) use unit::dimension;
pub use unit::{absolute_unit_px, numeric_length};

#[cfg(test)]
mod tests;
