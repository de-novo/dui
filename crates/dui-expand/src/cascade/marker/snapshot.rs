//! The final style and display state of every element that may own a marker.

use crate::cascade::element_tree::ElementTree;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

#[derive(Clone)]
pub(super) struct ElementSnapshot {
    pub(super) tag: String,
    pub(super) style: Vec<sm::StyleDeclaration>,
    pub(super) unmodeled_style: Vec<sm::UnmodeledStyle>,
    pub(super) unresolved_style: Vec<sm::UnresolvedStyle>,
    pub(super) location: sm::Location,
}

pub(super) fn collect_snapshots(node: &sm::Node, out: &mut BTreeMap<String, ElementSnapshot>) {
    if let sm::Node::Element(element) = node {
        out.insert(
            element.id.clone(),
            ElementSnapshot {
                tag: element.tag.to_ascii_lowercase(),
                style: element.style.clone(),
                unmodeled_style: element.unmodeled_style.clone(),
                unresolved_style: element.unresolved_style.clone(),
                location: element.location.clone(),
            },
        );
    }
    for child in node.children() {
        collect_snapshots(child, out);
    }
}

fn final_declaration(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
) -> Result<Option<&sm::StyleDeclaration>, String> {
    let mut found: Option<&sm::StyleDeclaration> = None;
    for declaration in snapshot
        .style
        .iter()
        .filter(|declaration| declaration.property == property)
    {
        if declaration.when.is_some() {
            return Err(format!(
                "list marker input {} is conditional",
                css_property_name(property)
            ));
        }
        found = Some(declaration);
    }
    Ok(found)
}

pub(super) fn css_property_name(property: sm::StyleProperty) -> &'static str {
    use sm::StyleProperty as P;
    match property {
        P::Display => "display",
        P::Color => "color",
        P::FontFamily => "font-family",
        P::FontSize => "font-size",
        P::FontWeight => "font-weight",
        P::FontStyle => "font-style",
        P::LineHeight => "line-height",
        P::LetterSpacing => "letter-spacing",
        P::WordSpacing => "word-spacing",
        P::TextShadow => "text-shadow",
        P::WhiteSpace => "white-space",
        P::TextTransform => "text-transform",
        P::ListStyleType => "list-style-type",
        P::ListStyleImage => "list-style-image",
        P::ListStylePosition => "list-style-position",
        _ => "style",
    }
}

pub(super) fn final_value(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
) -> Result<Option<sm::StyleValue>, String> {
    Ok(final_declaration(snapshot, property)?.map(|declaration| declaration.value.clone()))
}

pub(super) fn final_keyword(
    snapshot: &ElementSnapshot,
    property: sm::StyleProperty,
) -> Result<Option<String>, String> {
    match final_value(snapshot, property)? {
        None => Ok(None),
        Some(sm::StyleValue::Keyword { value }) => Ok(Some(value)),
        Some(sm::StyleValue::Unresolved { reason, .. }) => Err(reason),
        Some(_) => Err(format!(
            "list marker input {} has an unsupported value type",
            css_property_name(property)
        )),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DisplayState {
    ListItem,
    DisplayNone,
    Contents,
    Other,
    Unknown,
}

pub(super) fn display_state(snapshot: Option<&ElementSnapshot>, tag: &str) -> DisplayState {
    let Some(snapshot) = snapshot else {
        return DisplayState::Other;
    };
    let value = match final_value(snapshot, sm::StyleProperty::Display) {
        Ok(value) => value,
        Err(_) => return DisplayState::Unknown,
    };
    let Some(value) = value else {
        return if tag == "li" {
            DisplayState::ListItem
        } else {
            DisplayState::Other
        };
    };
    let sm::StyleValue::Keyword { value } = value else {
        return DisplayState::Unknown;
    };
    let lower = value.to_ascii_lowercase();
    if lower.split_ascii_whitespace().any(|part| part == "none") {
        DisplayState::DisplayNone
    } else if lower
        .split_ascii_whitespace()
        .any(|part| part == "contents")
    {
        DisplayState::Contents
    } else if lower
        .split_ascii_whitespace()
        .any(|part| part == "list-item")
    {
        DisplayState::ListItem
    } else {
        DisplayState::Other
    }
}

pub(super) type IndexedSnapshots<'a> = Vec<Option<&'a ElementSnapshot>>;

pub(super) fn indexed_snapshots<'a>(
    tree: &ElementTree,
    snapshots: &'a BTreeMap<String, ElementSnapshot>,
) -> IndexedSnapshots<'a> {
    let mut out = vec![None; tree.elements.len()];
    for (id, index) in &tree.by_id {
        if let Some(snapshot) = snapshots.get(id)
            && *index < out.len()
        {
            out[*index] = Some(snapshot);
        }
    }
    out
}

pub(super) fn display_states(
    tree: &ElementTree,
    snapshots: &IndexedSnapshots<'_>,
) -> Vec<DisplayState> {
    (0..tree.elements.len())
        .map(|index| display_state(snapshots[index], &tree.element(index).tag))
        .collect()
}

pub(super) fn ancestor_display_states(
    tree: &ElementTree,
    states: &[DisplayState],
) -> (Vec<bool>, Vec<bool>) {
    let mut none = vec![false; tree.elements.len()];
    let mut unknown = vec![false; tree.elements.len()];
    for index in 0..tree.elements.len() {
        if let Some(parent) = tree.element(index).parent {
            none[index] = none[parent] || states[parent] == DisplayState::DisplayNone;
            unknown[index] = unknown[parent] || states[parent] == DisplayState::Unknown;
        }
    }
    (none, unknown)
}
