//! Renderer-independent source-model expansion.
//!
//! The pass mirrors the model semantics of the base viewer: component instances are
//! inlined with their props bound, branches choose one proven arm, lists are unrolled,
//! outlets and render-props are expanded in their lexical scopes, and fragments are
//! flattened. Values that cannot be proven remain explicit placeholder nodes or opaque
//! expressions; the pass never invokes project code and never invents a value.

mod assets;
mod cascade;
mod class_expr;
mod controls;
mod document_ancestry;
mod document_defaults;
mod dom_facts;
mod drawability;
mod embedded;
mod environment;
mod environment_layer;
mod equality_conditions;
mod expanded_ids;
mod expander;
mod expansion;
mod expr_label;
mod html_content;
mod html_motion;
mod inputs;
mod late_changes;
mod media_query;
pub mod motion;
mod options;
mod page_styles;
mod published;
mod refinements;
mod runtime;
mod selection;
mod static_media;
mod text_selection;
mod viewport;
mod viewport_reads;

pub use cascade::{
    BuiltCssCascadeReport, BuiltCssUndecidedContainerRule, is_misspelled_svg_presentation_attribute,
};
pub use environment::safe_area_input;
pub use environment_layer::{chromium_font_size_minimums, valid_bcp47_language_tag};
pub use inputs::{evaluate_static_expression, input_values};
pub use media_query::{MediaQueryMatch, media_query_match};
pub use options::{
    ExpandError, ExpandOptions, ExpandReport, ExpandedModel, InputEnvironment, InputValues,
    MediaEnvironment, ResourceAvailability, Viewport,
};
pub use page_styles::select_page_styles;

use dui_core::source_model as sm;
use expansion::{expand_model_apart, expand_model_inner};

/// Canonical CSS spelling used when a model property is projected back to CSS.
///
/// This queries the cascade mapping registry; it does not carry an independent list.
pub fn style_css_property(property: sm::StyleProperty) -> Option<&'static str> {
    cascade::style_css_property(property)
}

/// First model property registered for one CSS property spelling, when the spelling has
/// a single-property cascade mapping. Multi-property spellings are reported by
/// [`model_properties_for_css_property`].
pub fn model_property_for_css_property(css_property: &str) -> Option<sm::StyleProperty> {
    cascade::model_property_for_css_property(css_property)
}

/// Model properties registered for one CSS property spelling.
///
/// The result includes the cascade registry's multi-property decompositions and is
/// empty when the spelling has no direct model mapping.
pub fn model_properties_for_css_property(css_property: &str) -> Vec<sm::StyleProperty> {
    cascade::model_properties_for_css_property(css_property)
}

/// Model properties one CSS spelling feeds through the font-shaping union resolution
/// of CSS Fonts 4 §6–7, for support reporting. The resolution composes the union maps
/// outside the cascade winner registry, so these spellings do not appear in
/// [`model_properties_for_css_property`].
pub fn font_shaping_model_properties_for_css_property(
    css_property: &str,
) -> Vec<sm::StyleProperty> {
    cascade::font_shaping_model_properties_for_css_property(css_property)
}

/// Whether built-CSS expansion consumes one CSS property spelling, either through a
/// direct model mapping or through a registered logical/shorthand decomposition.
pub fn is_handled_css_property(css_property: &str) -> bool {
    cascade::is_handled_css_property(css_property)
}

/// CSS spellings whose declarations compete with `css_property` through the registered
/// logical/physical property mapping, in sorted order.
pub fn logical_competitors_for_css_property(css_property: &str) -> Vec<String> {
    cascade::logical_competitors(css_property)
        .map(|competitors| competitors.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn expand_model(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
) -> Result<ExpandedModel, ExpandError> {
    expand_model_inner(
        model,
        requested_options,
        false,
        &motion::probe::Marks::default(),
    )
}

/// Expand the current DOM for layout feedback only. A pending intersection
/// callback cannot have changed the attributes used to calculate its own
/// first entry. Keep actual matching animations and time-dependent guards.
/// Never publish this intermediate model as a settled expansion.
pub fn expand_for_layout_feedback(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
) -> Result<ExpandedModel, ExpandError> {
    expand_model_inner(
        model,
        requested_options,
        true,
        &motion::probe::Marks::default(),
    )
}

/// A page that a timer or an animation frame changed after time had advanced.
pub struct LateChangedPage {
    /// The page as it stood after its last change, without the marks of late changes.
    pub published: ExpandedModel,
    /// What [`expand_model`] makes of it: a marked element has no known style, so that its last
    /// size never answers a script that asked for it earlier. Never publish this one. `None` when
    /// no element has a mark.
    pub measured: Option<ExpandedModel>,
}

/// Expands a page once for both.
pub fn expand_late_changed(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
) -> Result<LateChangedPage, ExpandError> {
    let (published, measured) = expand_model_apart(model, requested_options)?;
    Ok(LateChangedPage {
        published,
        measured,
    })
}

#[cfg(test)]
mod tests;
