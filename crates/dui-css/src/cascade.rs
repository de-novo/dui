//! Additive built-CSS cascade data emission. This module only records evidence; it never
//! decides the per-instance cascade.

mod block;
mod container;
mod diagnostics;
mod ident;
mod keyframes;
mod length;
mod media;
mod namespace;
mod pending_substitution;
mod property_name;
mod registration;
mod selector;
mod shorthand;
mod stylesheet;
mod table;
mod text;
mod typed_value;
mod unresolved;
mod walk;

pub use container::condition::container_condition;
pub use container::names::{container_name_idents, container_shorthand_parts};
pub use diagnostics::{INVALID_CSS_DECLARATION_CODE, invalid_css_declaration_diagnostic};
pub(crate) use ident::css_wide_keyword;
pub use media::media_condition;
pub use property_name::css_property;
pub use selector::{
    parse_selector, rule_targets_pseudo_element, selector_subject_is_pseudo_element,
    split_selector_list,
};
pub use shorthand::background::{
    BACKGROUND_INLINE_PENDING, BackgroundInput, background_composed_model_property,
    background_input_property, compose_background,
};
pub(crate) use shorthand::border::{color_like, parse_border_parts};
pub use shorthand::expand::expand_declaration;
pub use shorthand::list_style::parse_list_style;
pub(crate) use shorthand::words::css_words;
pub use stylesheet::{
    IndependentStylesheet, parse_concatenated_file, parse_file, parse_independent_files,
};
pub use table::CascadeTable;
pub use text::split_declarations;
pub use typed_value::typed_value;

#[cfg(test)]
mod tests;
