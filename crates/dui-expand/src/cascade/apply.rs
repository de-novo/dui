//! Writes the decisions of a screen onto its expanded nodes.

use super::evidence::Decision;
use super::report::CascadeDecisionItem;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn apply_decisions(
    node: &mut sm::Node,
    decisions: &BTreeMap<String, Vec<CascadeDecisionItem>>,
) {
    if let sm::Node::Element(element) = node
        && let Some(items) = decisions.get(&element.id)
    {
        apply_to_element(element, items);
    }
    for child in node.children_mut() {
        apply_decisions(child, decisions);
    }
}

fn apply_to_element(element: &mut sm::Element, items: &[CascadeDecisionItem]) {
    let mut removals = lost_scheme_alternatives(&element.style, items);
    let mut replacements = BTreeMap::new();
    let mut additions = Vec::new();
    let inplace_properties: BTreeSet<sm::StyleProperty> = items
        .iter()
        .filter(|(index, ..)| *index != usize::MAX)
        .map(|(_, property, ..)| *property)
        .collect();
    let mut added_properties = BTreeSet::new();
    for (index, property, css_property, decision) in items {
        let added = *index == usize::MAX;
        if added && (inplace_properties.contains(property) || !added_properties.insert(*property)) {
            continue;
        }
        let outcome = match decision {
            Decision::Winner { value, from, .. } => Some((value.clone(), from.clone())),
            Decision::Absent => {
                if !added {
                    removals.insert(*index);
                }
                None
            }
            Decision::Unresolved {
                reason,
                winner_from,
                ..
            } => {
                if added {
                    Some(unresolved_addition(
                        element,
                        css_property,
                        reason,
                        winner_from.as_ref(),
                    ))
                } else {
                    // Once a declaration has been selected for cascade re-proof,
                    // an unresolved outcome means the extracted value was only a
                    // hypothesis. Keeping the old concrete value would turn that
                    // hypothesis into a false fact.
                    element.style.get(*index).map(|declaration| {
                        let from = declaration.from.clone();
                        (unresolved_value(from.text.clone(), reason), from)
                    })
                }
            }
        };
        let Some((value, from)) = outcome else {
            continue;
        };
        if added {
            additions.push(sm::StyleDeclaration {
                important: None,
                property: *property,
                value,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from,
            });
        } else {
            replacements.insert(*index, (value, from));
        }
    }
    for (index, (value, from)) in replacements {
        if let Some(declaration) = element.style.get_mut(index) {
            declaration.value = value;
            declaration.important = None;
            declaration.when = None;
            declaration.from = from;
            declaration.cascade = None;
        }
    }
    for index in removals.into_iter().rev() {
        if index < element.style.len() {
            element.style.remove(index);
        }
    }
    element.style.extend(additions);
}

/// Extraction can keep light/dark value variants beside the definition-local
/// cascade evidence. Once expansion proves an independent winning declaration
/// for the same property, those same-rule value alternatives have already lost
/// the cascade in every colour scheme and must not re-enter render order later.
fn lost_scheme_alternatives(
    style: &[sm::StyleDeclaration],
    items: &[CascadeDecisionItem],
) -> BTreeSet<usize> {
    let mut lost = BTreeSet::new();
    for (winner, property, _, decision) in items {
        if !matches!(decision, Decision::Winner { .. }) {
            continue;
        }
        lost.extend(style.iter().enumerate().filter_map(|(index, declaration)| {
            let when = declaration.when.as_ref()?;
            let scheme_only = when.color_scheme.is_some()
                && when.min_width.is_none()
                && when.max_width.is_none()
                && when.interaction.is_none()
                && when.expr.is_none()
                && when.equals.is_none()
                && when.highlight.is_none();
            (index != *winner && declaration.property == *property && scheme_only).then_some(index)
        }));
    }
    lost
}

fn unresolved_addition(
    element: &sm::Element,
    css_property: &str,
    reason: &str,
    winner_from: Option<&sm::StyleSource>,
) -> (sm::StyleValue, sm::StyleSource) {
    match winner_from {
        Some(from) => (unresolved_value(from.text.clone(), reason), from.clone()),
        None => (
            unresolved_value(format!("{css_property}: unproven cascade winner"), reason),
            sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: css_property.to_owned(),
                location: element.location.clone(),
            },
        ),
    }
}

fn unresolved_value(text: String, reason: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text,
        reason: reason.to_owned(),
        refinement: None,
    }
}
