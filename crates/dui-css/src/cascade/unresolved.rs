//! Declarations whose value stays unresolved.

use super::shorthand::targets::shorthand_targets;
use dui_core::source_model as m;

pub(super) fn raw_unresolved(text: &str, reason: &str) -> m::StyleValue {
    m::StyleValue::Unresolved {
        text: text.into(),
        reason: reason.into(),
        refinement: None,
    }
}

/// Every property the declaration writes, with no value proven for any of them.
pub(super) fn unresolved_declaration(
    name: &str,
    text: &str,
    reason: &str,
    important: bool,
    from: m::StyleSource,
) -> m::BuiltCssDeclaration {
    let targets = shorthand_targets(name).unwrap_or_else(|| vec![name]);
    m::BuiltCssDeclaration {
        css_property: name.into(),
        important,
        longhands: targets
            .into_iter()
            .map(|css_property| m::BuiltCssLonghand {
                css_property: css_property.into(),
                value: raw_unresolved(text, reason),
            })
            .collect(),
        omitted_longhand_resets: Vec::new(),
        from,
    }
}
