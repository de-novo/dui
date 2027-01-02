//! Pure CSS parsing and cascade-model construction shared by web adapters.
//!
//! The crate uses no file, network, clock, process, or randomness APIs. Callers pass in
//! stylesheet text and ordering evidence; output is deterministic model data.

pub mod animation;
pub mod animation_list;
pub mod border_image;
mod border_parts;
mod box_path;
pub mod box_shape;
pub mod candidate;
pub mod cascade;
pub mod clip;
pub mod color_syntax;
mod colorspace;
pub mod content;
pub mod corner_radius;
pub mod css_text;
pub mod css_wide;
mod declaration;
pub mod easing;
pub mod evaluation;
pub mod fill;
pub mod filter;
pub mod font_src;
#[cfg(feature = "sheets")]
pub mod fonts;
mod gradient;
pub mod grammar;
pub mod image_crop;
#[cfg(feature = "sheets")]
mod keyframe_offsets;
pub mod legacy;
mod length_sum;
pub mod mask;
pub mod mask_border;
pub mod math;
pub mod motion;
pub mod paint;
mod path_data;
mod position;
pub mod properties;
pub mod property_effects;
pub mod property_values;
pub mod reflection;
pub mod retired;
pub mod simple;
pub mod simple_shorthand;
#[cfg(feature = "sheets")]
mod source;
pub mod supports;
mod svg_number;
pub mod syntax;
pub mod system_colors;
pub mod time;
pub mod timeline_range;
mod transform;
pub mod transition;
#[cfg(feature = "sheets")]
pub mod ua;
pub mod ua_text;
pub mod value;
pub mod wrap_shape;

pub use candidate::{intern_candidate_set, temporary_candidate_set_id};
#[cfg(feature = "sheets")]
pub use cascade::{
    CascadeTable, INVALID_CSS_DECLARATION_CODE, IndependentStylesheet,
    invalid_css_declaration_diagnostic, parse_file, parse_independent_files,
};
pub use cascade::{
    container_name_idents, container_shorthand_parts, css_property, expand_declaration, parse_font,
    parse_selector, rule_targets_pseudo_element, selector_subject_is_pseudo_element,
    split_declarations, split_selector_list, typed_value,
};
pub use declaration::{
    FONT_SHAPING_PENDING_REASON, declaration, font_shaping_inline_properties, grid_preview,
};
#[cfg(feature = "sheets")]
pub use source::{
    OffsetStylesheetFile, Stylesheet, StylesheetFile, children, parse_stylesheet, parser_input,
};
pub use supports::{SupportFact, evaluate_supports};
