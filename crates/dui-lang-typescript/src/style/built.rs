//! Owns resolving style declarations from built, already bundled author stylesheets.
//!
//! `parsing` turns CSS files into a `sheet` of `rules`: `stylesheet_reader` reads the nested
//! rules and `rule_index` finds them by their `selector_subject`. `conditions` and
//! `theme_selectors` say when a rule applies. `selector_text`, `static_ancestors`,
//! `selector_matching` and `document_selectors` decide which elements it matches, as
//! `match_evidence`. `custom_properties` resolves `var()`, with `theme_dependence` for values
//! that follow a theme, and `declared_value` types one declaration. `element_style`,
//! `cascade_evidence` and `document_style` write the winners into the model. `style_trace`
//! prints the timing of slow elements.

mod cascade_evidence;
mod conditions;
mod custom_properties;
mod declared_value;
mod document_selectors;
mod document_style;
mod element_style;
mod match_evidence;
mod parsing;
mod rule_index;
mod rules;
mod selector_matching;
mod selector_subject;
mod selector_text;
mod sheet;
mod static_ancestors;
mod style_trace;
mod stylesheet_reader;
#[cfg(test)]
mod test_support;
mod theme_dependence;
mod theme_selectors;

pub(crate) use parsing::has_structural_error;
pub(crate) use sheet::{Sheet, ThemeClasses};
