//! Writes the decisions of a screen onto its expanded nodes.

use super::evidence::Decision;
use super::report::CascadeDecisionItem;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn apply_decisions(
    node: &mut sm::Node,
    decisions: &BTreeMap<String, Vec<CascadeDecisionItem>>,
) {
    match node {
        sm::Node::Element(element) => {
            if let Some(items) = decisions.get(&element.id) {
                let mut removals = BTreeSet::new();
                let mut replacements = BTreeMap::new();
                let mut additions = Vec::new();
                // Extraction can keep light/dark value variants beside the definition-local
                // cascade evidence. Once expansion proves an independent winning declaration
                // for the same property, those same-rule value alternatives have already lost
                // the cascade in every colour scheme and must not re-enter render order later.
                let winners: BTreeSet<(usize, sm::StyleProperty)> = items
                    .iter()
                    .filter_map(|(index, property, _, decision)| {
                        matches!(decision, Decision::Winner { .. }).then_some((*index, *property))
                    })
                    .collect();
                for (winner_index, property) in &winners {
                    for (index, declaration) in element.style.iter().enumerate() {
                        if index == *winner_index
                            || declaration.property != *property
                            || declaration.when.as_ref().is_none_or(|when| {
                                when.color_scheme.is_none()
                                    || when.min_width.is_some()
                                    || when.max_width.is_some()
                                    || when.interaction.is_some()
                                    || when.expr.is_some()
                                    || when.equals.is_some()
                                    || when.highlight.is_some()
                            })
                        {
                            continue;
                        }
                        removals.insert(index);
                    }
                }
                let inplace_properties: BTreeSet<sm::StyleProperty> = items
                    .iter()
                    .filter_map(|(index, property, _, _)| {
                        (*index != usize::MAX).then_some(*property)
                    })
                    .collect();
                let mut added_properties = BTreeSet::new();
                for (index, property, declaration_css_property, decision) in items {
                    if *index == usize::MAX
                        && (inplace_properties.contains(property)
                            || !added_properties.insert(*property))
                    {
                        continue;
                    }
                    match decision {
                        Decision::Winner { value, from, .. } => {
                            if *index == usize::MAX {
                                additions.push(sm::StyleDeclaration {
                                    important: None,
                                    property: *property,
                                    value: value.clone(),
                                    when: None,
                                    provenance: None,
                                    cascade: None,
                                    font_size_evidence: None,
                                    from: from.clone(),
                                });
                            } else {
                                replacements.insert(*index, (value.clone(), from.clone()));
                            }
                        }
                        Decision::Absent => {
                            if *index != usize::MAX {
                                removals.insert(*index);
                            }
                        }
                        Decision::Unresolved {
                            reason,
                            winner_from,
                            ..
                        } => {
                            // Once a declaration has been selected for cascade re-proof,
                            // an unresolved outcome means the extracted value was only a
                            // hypothesis. Keeping the old concrete value would turn that
                            // hypothesis into a false fact.
                            if *index == usize::MAX {
                                let (text, from) = if let Some(winner_from) = winner_from {
                                    (winner_from.text.clone(), winner_from.clone())
                                } else {
                                    (
                                        format!(
                                            "{}: unproven cascade winner",
                                            declaration_css_property
                                        ),
                                        sm::StyleSource {
                                            syntax: sm::StyleSyntax::Stylesheet,
                                            text: declaration_css_property.clone(),
                                            location: element.location.clone(),
                                        },
                                    )
                                };
                                additions.push(sm::StyleDeclaration {
                                    important: None,
                                    property: *property,
                                    value: sm::StyleValue::Unresolved {
                                        text,
                                        reason: reason.clone(),
                                        refinement: None,
                                    },
                                    when: None,
                                    provenance: None,
                                    cascade: None,
                                    font_size_evidence: None,
                                    from,
                                });
                            } else if let Some(declaration) = element.style.get(*index) {
                                replacements.insert(
                                    *index,
                                    (
                                        sm::StyleValue::Unresolved {
                                            text: declaration.from.text.clone(),
                                            reason: reason.clone(),
                                            refinement: None,
                                        },
                                        declaration.from.clone(),
                                    ),
                                );
                            }
                        }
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
            for child in &mut element.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    apply_decisions(child, decisions);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}
