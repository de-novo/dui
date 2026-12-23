//! Reads concrete style winners and says when a value is not decided.

use super::unmodeled_values::{declaration_value_text, simple_css_keyword};
use dui_core::source_model as sm;
use dui_layout::BoxNode;

pub(super) fn float_value_is_none(text: &str) -> bool {
    declaration_value_text(text).eq_ignore_ascii_case("none")
}

pub(super) fn style_value(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

/// The keyword proof form of `style_value`: absence is the property's initial value,
/// while a non-keyword or conditional last declaration proves nothing. In particular,
/// an earlier keyword must not survive a later unresolved declaration.
pub(super) fn keyword_or_initial<'a>(
    element: &'a sm::Element,
    property: sm::StyleProperty,
    initial: &'static str,
) -> Option<&'a str> {
    match element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property)
    {
        None => Some(initial),
        Some(declaration) if declaration.when.is_none() => match &declaration.value {
            sm::StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        },
        Some(_) => None,
    }
}

pub(super) fn keyword_is_auto(value: Option<&sm::StyleValue>) -> bool {
    match value {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "auto",
        Some(_) => false,
    }
}

/// The HTML default displays this module already treats as proven when no author winner
/// exists. Other tags have no default proof here rather than a guessed display type.
pub(super) fn default_html_display_for_proof(tag: &str) -> Option<&'static str> {
    if tag.eq_ignore_ascii_case("li") {
        return Some("list-item");
    }
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "body"
            | "dd"
            | "details"
            | "dialog"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "html"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "ul"
    )
    .then_some("block")
}

pub(super) fn apply_css_wide_keyword(
    value: &str,
    initial: &str,
    current: Option<String>,
) -> Option<Option<String>> {
    match value {
        "initial" => Some(Some(initial.to_owned())),
        "inherit" | "unset" => Some(current),
        "revert" | "revert-layer" => None,
        _ => Some(Some(value.to_owned())),
    }
}

/// Whether a declared value is unknown in the model (unresolved, or a token without a
/// resolved value).
pub(super) fn value_unresolved(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Unresolved { refinement, .. } => {
            refinement.as_deref().is_none_or(value_unresolved)
        }
        sm::StyleValue::Token { resolved, .. } => resolved.as_deref().is_none_or(value_unresolved),
        _ => false,
    }
}

// An engine-level sizing failure also prevents proving the box. Preserve
// its reason instead of attributing every such failure to CSS display.
pub(super) fn box_resolution_issue(node: Option<&BoxNode>) -> Option<&str> {
    node?
        .unresolved
        .iter()
        .find_map(|entry| match dui_layout::unresolved_entry_property(entry) {
            Some(sm::StyleProperty::Display) => Some("display is unresolved"),
            Some(_) => None,
            None => Some(entry.as_str()),
        })
}

pub(super) fn display_unresolved(node: Option<&BoxNode>) -> bool {
    box_resolution_issue(node).is_some()
}

pub(super) fn final_declaration(
    element: &sm::Element,
    property: sm::StyleProperty,
) -> Option<&sm::StyleDeclaration> {
    element
        .style
        .iter()
        .rfind(|declaration| declaration.property == property)
}

pub(super) fn keyword_final_value<'a>(
    element: &'a sm::Element,
    property: sm::StyleProperty,
    initial: &'static str,
) -> Option<&'a str> {
    let Some(declaration) = final_declaration(element, property) else {
        return Some(initial);
    };
    if declaration.when.is_some() {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Keyword { value } => Some(value.as_str()),
        _ => None,
    }
}

/// Whether two elements carry the same unconditional concrete winner. This is only a
/// conservative equality test for text metrics inherited into a hard-break element.
pub(super) fn same_concrete_winner(
    first: &sm::Element,
    second: &sm::Element,
    property: sm::StyleProperty,
) -> bool {
    match (
        final_declaration(first, property),
        final_declaration(second, property),
    ) {
        (None, None) => true,
        (Some(first), Some(second)) => {
            first.when.is_none()
                && second.when.is_none()
                && !value_unresolved(&first.value)
                && !value_unresolved(&second.value)
                && first.value == second.value
        }
        _ => false,
    }
}

/// The effective modeled `container-type` declaration in a settled element. Expansion
/// writes one winning declaration per property; taking the last entry mirrors the rest of
/// this module when older or partially settled models carry competing evidence.
pub(super) fn container_type_winner(element: &sm::Element) -> Option<&sm::StyleDeclaration> {
    element
        .style
        .iter()
        .rfind(|declaration| declaration.property == sm::StyleProperty::ContainerType)
}

pub(super) fn inline_size_only(element: &sm::Element) -> bool {
    let mut contain = element
        .unmodeled_style
        .iter()
        .filter(|s| s.css_property == "contain")
        .peekable();
    contain.peek().is_some()
        && contain.all(|s| simple_css_keyword(&s.text).as_deref() == Some("inline-size"))
}

#[cfg(test)]
mod tests {
    use super::{box_resolution_issue, display_unresolved};
    use crate::layout_reads::tests::test_box;

    #[test]
    fn box_failure_preserves_engine_diagnostics_without_releasing_geometry() {
        let mut node = test_box("x", "input", 0., 0., 10., 10., vec![]);
        node.unresolved.push("color: unknown".into());
        assert_eq!(box_resolution_issue(Some(&node)), None);
        node.unresolved.push("display: missing".into());
        assert_eq!(
            box_resolution_issue(Some(&node)),
            Some("display is unresolved")
        );
        let reason = "replaced element size is unknown: missing intrinsic width";
        node.unresolved[1] = reason.into();
        assert_eq!(box_resolution_issue(Some(&node)), Some(reason));
        assert!(display_unresolved(Some(&node)));
    }
}
