//! Reads declarations the model keeps only as text.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

pub(super) fn declaration_value_text(text: &str) -> &str {
    let value = text
        .split_once(':')
        .map(|(_, value)| value)
        .unwrap_or(text)
        .trim()
        .trim_end_matches(';')
        .trim();
    if value
        .get(value.len().saturating_sub(10)..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("!important"))
    {
        value[..value.len() - 10].trim_end()
    } else {
        value
    }
}

pub(super) fn simple_css_keyword(text: &str) -> Option<String> {
    let value = declaration_value_text(text).to_ascii_lowercase();
    (!value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
    .then_some(value)
}

pub(super) fn declaration_is_for_property(text: &str, property: &str) -> bool {
    text.split_once(':')
        .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(property))
}

/// Whether the one winning unmodeled declaration for a property is the literal initial
/// value recorded in the spec table. Inline declarations are not accepted here: the
/// executed style object can hide order and importance competition that the unmodeled
/// cascade cannot reconstruct, so they keep the conservative guard. A custom-property
/// substitution is not a literal declaration even when its substituted text is known.
fn unmodeled_literal_initial(
    element: &sm::Element,
    property: &str,
    initial: &dui_css::property_effects::SpecInitialValue,
) -> bool {
    let mut entries = element
        .unmodeled_style
        .iter()
        .filter(|style| style.css_property == property);
    let Some(style) = entries.next() else {
        return false;
    };
    entries.next().is_none()
        && style.syntax == sm::StyleSyntax::Stylesheet
        && style.substituted_value.is_none()
        && declaration_is_for_property(&style.text, property)
        && initial.matches_literal(declaration_value_text(&style.text))
}

/// Unmodeled winners proven inert solely because they are the spec initial value. This
/// is context-free evidence, so the same set can serve both box measurement and text
/// probes. Applicability facts are not included: those need a proven display context.
pub(super) fn literal_initial_unmodeled_properties(
    element: &sm::Element,
) -> std::collections::BTreeSet<String> {
    let mut properties = BTreeMap::<&str, usize>::new();
    for style in &element.unmodeled_style {
        *properties.entry(style.css_property.as_str()).or_default() += 1;
    }
    properties
        .into_iter()
        .filter(|(property, count)| {
            *count == 1
                && dui_css::property_effects::classify(property)
                    .initial_value
                    .as_ref()
                    .is_some_and(|initial| unmodeled_literal_initial(element, property, initial))
        })
        .map(|(property, _)| property.to_owned())
        .collect()
}

pub(super) fn selector_has_marker_subject(ast: &sm::CssSelectorAst) -> bool {
    ast.compounds.iter().any(|compound| {
        compound
            .pseudo_classes
            .iter()
            .any(|pseudo| pseudo.element && pseudo.name == "marker")
    })
}

/// The element tree the geometry proofs read. Typed styles that `dui-layout` does not apply
/// yet appear as unmodeled winners, so that every proof treats them as it treats any other
/// CSS effect the layout lacks. An inherited copy is left out: the winner on the ancestor
/// already covers its subtree.
pub fn geometry_evidence(root: &sm::Node) -> std::borrow::Cow<'_, sm::Node> {
    fn pending(node: &sm::Node) -> bool {
        matches!(node, sm::Node::Element(element)
            if element.style.iter().any(sm::layout_pending_style))
            || node.children().iter().any(|child| pending(child))
    }
    if !pending(root) {
        return std::borrow::Cow::Borrowed(root);
    }
    let mut root = root.clone();
    pending_as_unmodeled(&mut root, &BTreeMap::new());
    std::borrow::Cow::Owned(root)
}

fn pending_as_unmodeled(
    node: &mut sm::Node,
    inherited: &BTreeMap<sm::StyleProperty, sm::StyleSource>,
) {
    let mut passed_on = None;
    if let sm::Node::Element(element) = node {
        let own = inherited;
        let mut next = BTreeMap::new();
        for style in std::mem::take(&mut element.style) {
            if !sm::layout_pending_style(&style) {
                element.style.push(style);
                continue;
            }
            let inherits = style.property.simple().is_some_and(|row| row.inherited);
            let copied = inherits && own.get(&style.property) == Some(&style.from);
            if inherits {
                next.insert(style.property, style.from.clone());
            }
            if !copied
                && let Some(entry) = unmodeled_evidence(&style)
                && !element.unmodeled_style.contains(&entry)
            {
                element.unmodeled_style.push(entry);
            }
        }
        passed_on = Some(next);
    }
    for child in node.children_mut() {
        pending_as_unmodeled(child, passed_on.as_ref().unwrap_or(inherited));
    }
}

fn unmodeled_evidence(style: &sm::StyleDeclaration) -> Option<sm::UnmodeledStyle> {
    let css_property = dui_css::simple::source_css_property(style.property)
        .or_else(|| dui_css::retired::css_property(style.property))?;
    let effect = dui_css::property_effects::classify(css_property);
    // The value a shorthand gave this longhand is no longer in the source text.
    let text = dui_css::simple::keyword_text(style.property, &style.value).map_or_else(
        || style.from.text.clone(),
        |value| format!("{css_property}: {value}"),
    );
    let substituted = style.from.text.contains("var(");
    Some(sm::UnmodeledStyle {
        substituted_value: substituted.then(|| declaration_value_text(&text).to_owned()),
        css_property: css_property.to_owned(),
        syntax: style.from.syntax,
        text: if substituted {
            style.from.text.clone()
        } else {
            text
        },
        affects_paint: effect.affects_paint,
        affects_layout: effect.affects_layout,
        location: style.from.location.clone(),
    })
}
