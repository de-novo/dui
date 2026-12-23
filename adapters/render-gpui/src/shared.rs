//! Shared `dui-layout` painting path.
//!
//! The shared engine computes every box once; this module measures text with GPUI's own
//! text system so measurement and painting agree, then paints the supplied boxes and
//! `textLines` fragments exactly at their given viewport coordinates. It performs no
//! re-layout, re-wrapping or re-alignment of its own.

mod background;
mod blur_style;
mod border_image;
mod border_sides;
mod borders;
mod box_extras;
mod box_paint;
pub(crate) mod box_shadow;
mod box_shape;
#[cfg(test)]
mod box_tests;
mod broken_image;
mod card;
mod caret;
mod clip_coverage;
mod clip_path;
mod clips;
pub(crate) mod content_limits;
mod context;
mod control_parts;
pub(crate) mod control_text;
mod control_value;
mod controls;
mod corner_fill;
mod corner_shape;
mod covered_background;
mod dash_lengths;
mod decorated_box;
mod draw_composite;
mod draw_filter;
mod draw_shadow;
mod draw_sum;
mod draw_text;
pub(crate) mod drawing;
mod drawing_sides;
mod edge_cutout;
pub(crate) mod edge_fade;
mod elevation;
mod first_line;
mod focus_ring;
mod font_families;
pub(crate) mod font_values;
mod foreground;
mod fragment_parts;
mod gap_rule;
mod gap_segments;
mod generic_family;
mod glyph_baseline;
mod glyph_ink;
mod group;
mod image_content;
mod image_loads;
mod image_paint;
mod image_slice;
mod image_view_box;
mod images;
mod inline_drawing;
mod invisible_marks;
mod layout;
mod layout_placed;
mod light_shadow;
mod lighting;
mod line_pattern;
mod line_rules;
mod line_style;
pub(crate) mod marker_image;
mod marker_symbol;
mod measure;
mod media_controls;
mod native_controls;
mod native_paint;
mod node_styles;
mod outline_shadow;
mod paint_tree;
pub(crate) mod paint_units;
mod painter;
mod pixel_snapping;
mod placed;
mod platform_effects;
mod popover_arrow;
mod projected_layer;
mod repeated_copy;
mod surface_light;
pub(crate) use repeated_copy::copy_opacity;
mod projection;
mod radii;
mod row_stripes;
mod scroll_edge_lines;
mod scroll_indicators;
mod shadow_edges;
mod shadow_outline;
mod style_values;
mod support;
mod symbol_image;
#[cfg(test)]
mod tests;
mod text_background;
mod text_font;
mod text_paint;
mod text_runs;
mod text_selection;
mod tick_marks;
pub(crate) mod vector_values;
mod vertical_forms;
mod vertical_metrics;
mod warped_fill;
mod whole_pixels;

pub(crate) use background::background_area;
pub(crate) use card::paint_card;
pub(crate) use clip_coverage::rounded_share;
pub(crate) use clips::with_clip;
pub use context::SharedPaintContext;
pub(crate) use font_families::{generic_family, svg_font_family};
pub use font_values::report_layout;
pub(crate) use glyph_baseline::on_device_row;
pub(crate) use glyph_ink::LARGEST_GLYPH;
pub(crate) use image_paint::rounded_image;
pub(crate) use images::Images;
pub use layout::{
    LayoutEvidenceBox, SharedLayout, flatten_boxes, flatten_layout_evidence, layout_shared,
};
pub use node_styles::{shared_component_paint_context, shared_paint_context};
pub use paint_tree::render_shared_tree;
pub(crate) use placed::{enter_transform, leave_transform};
pub(crate) use projection::project;
pub(crate) use radii::{EllipticalRadii, corner_reach, elliptical_radii};
pub(crate) use support::animated_progress;
pub(crate) use support::{casts_shadow, paints_property, support};
#[cfg(not(target_family = "wasm"))]
pub(crate) use text_font::installed_fonts;
pub use text_runs::GlyphCoverage;
