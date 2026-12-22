//! `text-align: match-parent` and the inherited direction it depends on.

use super::element_tree::ElementTree;
use super::evidence::{InheritedKeyword, SelectorDirectionality};
use super::inherited_keyword::inherited_keyword;
use crate::cascade::inherit::context::{InheritedSpecified, inherited_specified_value};
use crate::cascade::selectors::language::selector_directionality;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

fn inherited_direction_value(
    table: &sm::BuiltCssCascade,
    direction_rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<String> {
    match inherited_keyword(
        table,
        direction_rule_ids,
        tree,
        element,
        "direction",
        viewport,
        color_scheme,
    ) {
        InheritedKeyword::Value(value) if value == "ltr" || value == "rtl" => Some(value),
        InheritedKeyword::Unknown => None,
        InheritedKeyword::Initial | InheritedKeyword::Value(_) => {
            match selector_directionality(tree, element) {
                SelectorDirectionality::Ltr => Some("ltr".to_owned()),
                SelectorDirectionality::Rtl => Some("rtl".to_owned()),
                SelectorDirectionality::Unknown => None,
            }
        }
    }
}

pub(super) fn direction_contexts(
    table: &sm::BuiltCssCascade,
    direction_rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (BTreeMap<String, Option<String>>, Option<String>) {
    let mut contexts = BTreeMap::new();
    for (id, element) in &tree.by_id {
        let value = inherited_direction_value(
            table,
            direction_rule_ids.clone(),
            tree,
            *element,
            viewport,
            color_scheme,
        );
        contexts.insert(id.clone(), value);
    }
    let body = tree
        .elements
        .iter()
        .position(|element| element.tag == "body")
        .unwrap_or(0);
    let initial = inherited_direction_value(
        table,
        direction_rule_ids,
        tree,
        body,
        viewport,
        color_scheme,
    );
    (contexts, initial)
}

fn match_parent_mapped_alignment(value: &str, direction: Option<&str>) -> Option<sm::StyleValue> {
    let mapped = match (value, direction?) {
        ("start", "ltr") => "left",
        ("start", "rtl") => "right",
        ("end", "ltr") => "right",
        ("end", "rtl") => "left",
        _ => return None,
    };
    Some(sm::StyleValue::Keyword {
        value: mapped.into(),
    })
}

fn text_align_start() -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: "start".into(),
    }
}

pub(super) fn unresolved_match_parent() -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: "match-parent".into(),
        reason: "Cannot prove the parent computed value for text-align: match-parent".into(),
        refinement: None,
    }
}

pub(super) fn resolve_text_align_match_parent_node(
    node: &mut sm::Node,
    parent_text_align: Option<sm::StyleValue>,
    parent_direction: Option<&str>,
    directions: &BTreeMap<String, Option<String>>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) {
    match node {
        sm::Node::Element(element) => {
            let mut text_align = parent_text_align.clone();
            let mut direction = directions
                .get(&element.id)
                .cloned()
                .unwrap_or_else(|| parent_direction.map(str::to_owned));
            match inherited_specified_value(
                element,
                sm::StyleProperty::WritingDirection,
                viewport,
                color_scheme,
            ) {
                InheritedSpecified::Absent => {}
                InheritedSpecified::Value(_, sm::StyleValue::Keyword { value }) => {
                    direction = Some(value);
                }
                InheritedSpecified::InheritParent(_) => {
                    direction = parent_direction.map(str::to_owned);
                }
                InheritedSpecified::Initial(_) => {
                    direction = Some("ltr".to_owned());
                }
                InheritedSpecified::Unknown
                | InheritedSpecified::MatchParent(_)
                | InheritedSpecified::Value(..) => direction = None,
            }
            match inherited_specified_value(
                element,
                sm::StyleProperty::TextAlign,
                viewport,
                color_scheme,
            ) {
                InheritedSpecified::Absent => {}
                InheritedSpecified::Unknown => text_align = None,
                InheritedSpecified::Value(_, value) => {
                    let html_th_user_agent_center = element.tag == "th"
                        && element.style.iter().any(|declaration| {
                            declaration.property == sm::StyleProperty::TextAlign
                                && declaration.from.syntax == sm::StyleSyntax::UserAgent
                                && matches!(
                                    &declaration.value,
                                    sm::StyleValue::Keyword { value } if value == "center"
                                )
                        });
                    if html_th_user_agent_center {
                        let adjusted = match parent_text_align.as_ref() {
                            Some(sm::StyleValue::Keyword { value: parent })
                                if parent == "start" =>
                            {
                                Some(value.clone())
                            }
                            Some(parent) => Some(parent.clone()),
                            None => None,
                        };
                        if let Some(adjusted) = adjusted {
                            for declaration in &mut element.style {
                                if declaration.property == sm::StyleProperty::TextAlign
                                    && declaration.from.syntax == sm::StyleSyntax::UserAgent
                                    && matches!(
                                        &declaration.value,
                                        sm::StyleValue::Keyword { value } if value == "center"
                                    )
                                {
                                    declaration.value = adjusted.clone();
                                }
                            }
                            text_align = Some(adjusted);
                        } else {
                            let unresolved = sm::StyleValue::Unresolved {
                                text: "text-align: center".into(),
                                reason: "Cannot prove whether the parent text alignment is initial for th centering".into(),
                                refinement: None,
                            };
                            for declaration in &mut element.style {
                                if declaration.property == sm::StyleProperty::TextAlign
                                    && declaration.from.syntax == sm::StyleSyntax::UserAgent
                                    && matches!(
                                        &declaration.value,
                                        sm::StyleValue::Keyword { value } if value == "center"
                                    )
                                {
                                    declaration.value = unresolved.clone();
                                }
                            }
                            text_align = None;
                        }
                    } else {
                        text_align = Some(value);
                    }
                }
                InheritedSpecified::InheritParent(_) => {
                    text_align = parent_text_align.clone();
                }
                InheritedSpecified::Initial(_) => {
                    text_align = Some(text_align_start());
                }
                InheritedSpecified::MatchParent(index) => {
                    let from_user_agent = element
                        .style
                        .get(index)
                        .is_some_and(|decl| decl.from.syntax == sm::StyleSyntax::UserAgent);
                    let resolved = match parent_text_align.as_ref() {
                        Some(sm::StyleValue::Keyword { value })
                            if !from_user_agent && (value == "start" || value == "end") =>
                        {
                            match_parent_mapped_alignment(value, parent_direction)
                        }
                        Some(value) => Some(value.clone()),
                        None => None,
                    };
                    if let Some(value) = resolved {
                        if let Some(declaration) = element.style.get_mut(index) {
                            declaration.value = value.clone();
                        }
                        text_align = Some(value);
                    } else {
                        let unresolved = unresolved_match_parent();
                        if let Some(declaration) = element.style.get_mut(index) {
                            declaration.value = unresolved;
                        }
                        text_align = None;
                    }
                }
            }
            for child in &mut element.children {
                resolve_text_align_match_parent_node(
                    child,
                    text_align.clone(),
                    direction.as_deref(),
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    resolve_text_align_match_parent_node(
                        child,
                        parent_text_align.clone(),
                        parent_direction,
                        directions,
                        viewport,
                        color_scheme,
                    );
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                resolve_text_align_match_parent_node(
                    child,
                    parent_text_align.clone(),
                    parent_direction,
                    directions,
                    viewport,
                    color_scheme,
                );
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}
