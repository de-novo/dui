//! Additive built-CSS cascade data emission. This module only records evidence; it never
//! decides the per-instance cascade.

#[cfg(feature = "sheets")]
mod block;
#[cfg(feature = "sheets")]
mod change;
mod container;
#[cfg(feature = "sheets")]
mod diagnostics;
mod ident;
#[cfg(feature = "sheets")]
mod keyframes;
mod length;
mod media;
#[cfg(feature = "sheets")]
mod namespace;
#[cfg(feature = "sheets")]
mod nesting;
#[cfg(feature = "sheets")]
mod pending_substitution;
mod property_name;
#[cfg(feature = "sheets")]
mod registration;
mod selector;
mod shorthand;
pub(crate) mod size;
#[cfg(feature = "sheets")]
mod stylesheet;
#[cfg(feature = "sheets")]
mod table;
mod text;
mod typed_value;
mod unresolved;
#[cfg(feature = "sheets")]
mod walk;

#[cfg(feature = "sheets")]
pub use change::{CascadeChange, ElementNames, SheetRules};
pub use container::condition::container_condition;
pub use container::names::{container_name_idents, container_shorthand_parts};
#[cfg(feature = "sheets")]
pub use diagnostics::{INVALID_CSS_DECLARATION_CODE, invalid_css_declaration_diagnostic};
pub use media::{media_condition, media_limits};
#[cfg(feature = "sheets")]
pub(crate) use nesting::nested_selector;
pub use property_name::css_property;
pub use selector::{
    parse_selector, rule_targets_pseudo_element, selector_subject_is_pseudo_element,
    split_selector_list,
};
pub use shorthand::background::{
    BACKGROUND_INLINE_PENDING, BackgroundInput, background_composed_model_property,
    background_input_property, compose_background,
};
pub use shorthand::expand::expand_declaration;
pub use shorthand::font::parse_font;
pub use shorthand::list_style::parse_list_style;
#[cfg(feature = "sheets")]
pub use stylesheet::{IndependentStylesheet, parse_file, parse_independent_files};
#[cfg(feature = "sheets")]
pub use table::CascadeTable;
pub use text::split_declarations;
pub use typed_value::typed_value;

#[cfg(test)]
mod tests;
