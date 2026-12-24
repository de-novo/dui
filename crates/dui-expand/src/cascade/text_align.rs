//! `text-align: match-parent` and the inherited direction it depends on.

use super::element_ctx::{CascadePass, ElementCascadeCtx};
use super::evidence::{InheritedKeyword, SelectorDirectionality};
use super::inherited_keyword::inherited_keyword;
use crate::cascade::inherit::context::{InheritedSpecified, inherited_specified_value};
use crate::cascade::selectors::language::selector_directionality;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

fn inherited_direction_value(ctx: ElementCascadeCtx<'_>) -> Option<String> {
    match inherited_keyword(ctx, "direction") {
        InheritedKeyword::Value(value) if value == "ltr" || value == "rtl" => Some(value),
        InheritedKeyword::Unknown => None,
        InheritedKeyword::Initial | InheritedKeyword::Value(_) => {
            match selector_directionality(ctx.tree, ctx.element) {
                SelectorDirectionality::Ltr => Some("ltr".to_owned()),
                SelectorDirectionality::Rtl => Some("rtl".to_owned()),
                SelectorDirectionality::Unknown => None,
            }
        }
    }
}

/// The inherited direction of every element, and of the body.
pub(super) fn direction_contexts(
    pass: CascadePass<'_>,
) -> (BTreeMap<String, Option<String>>, Option<String>) {
    let tree = pass.tree;
    let contexts = tree
        .by_id
        .iter()
        .map(|(id, element)| (id.clone(), inherited_direction_value(pass.at(*element))))
        .collect();
    let body = tree
        .elements
        .iter()
        .position(|element| element.tag == "body")
        .unwrap_or(0);
    (contexts, inherited_direction_value(pass.at(body)))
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

/// What a parent hands down to the alignment of its children. `None` is unproven.
#[derive(Clone)]
pub(super) struct ParentText {
    pub(super) align: Option<sm::StyleValue>,
    pub(super) direction: Option<String>,
}

/// Replaces `text-align: match-parent`, and the `center` a browser gives `th`, with the value
/// the parent's alignment makes of it.
pub(super) struct MatchParent<'a> {
    /// The inherited direction of each element.
    pub(super) directions: &'a BTreeMap<String, Option<String>>,
    pub(super) viewport: Option<Viewport>,
    pub(super) color_scheme: Option<sm::ColorScheme>,
}

impl MatchParent<'_> {
    pub(super) fn resolve(&self, node: &mut sm::Node, parent: &ParentText) {
        let own = match node {
            sm::Node::Element(element) => Some(ParentText {
                direction: self.direction(element, parent),
                align: self.align(element, parent),
            }),
            sm::Node::Layer(_)
            | sm::Node::Fragment(_)
            | sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::CreateElement(_)
            | sm::Node::Text(_)
            | sm::Node::Outlet(_)
            | sm::Node::Invoke(_)
            | sm::Node::Placeholder(_) => None,
        };
        for child in node.children_mut() {
            self.resolve(child, own.as_ref().unwrap_or(parent));
        }
    }

    fn direction(&self, element: &sm::Element, parent: &ParentText) -> Option<String> {
        match self.specified(element, sm::StyleProperty::WritingDirection) {
            InheritedSpecified::Absent => self
                .directions
                .get(&element.id)
                .cloned()
                .unwrap_or_else(|| parent.direction.clone()),
            InheritedSpecified::Value(_, sm::StyleValue::Keyword { value }) => Some(value),
            InheritedSpecified::InheritParent(_) => parent.direction.clone(),
            InheritedSpecified::Initial(_) => Some("ltr".to_owned()),
            InheritedSpecified::Unknown
            | InheritedSpecified::MatchParent(_)
            | InheritedSpecified::Value(..) => None,
        }
    }

    fn align(&self, element: &mut sm::Element, parent: &ParentText) -> Option<sm::StyleValue> {
        match self.specified(element, sm::StyleProperty::TextAlign) {
            InheritedSpecified::Absent | InheritedSpecified::InheritParent(_) => {
                parent.align.clone()
            }
            InheritedSpecified::Unknown => None,
            InheritedSpecified::Value(_, value) => {
                if element.tag == "th" && element.style.iter().any(is_user_agent_center) {
                    center_heading(element, value, parent)
                } else {
                    Some(value)
                }
            }
            InheritedSpecified::Initial(_) => Some(text_align_start()),
            InheritedSpecified::MatchParent(index) => {
                let declaration = element.style.get_mut(index);
                let from_user_agent = declaration
                    .as_ref()
                    .is_some_and(|found| found.from.syntax == sm::StyleSyntax::UserAgent);
                let resolved = match parent.align.as_ref() {
                    Some(sm::StyleValue::Keyword { value })
                        if !from_user_agent && (value == "start" || value == "end") =>
                    {
                        match_parent_mapped_alignment(value, parent.direction.as_deref())
                    }
                    inherited => inherited.cloned(),
                };
                if let Some(declaration) = declaration {
                    declaration.value = resolved.clone().unwrap_or_else(unresolved_match_parent);
                }
                resolved
            }
        }
    }

    fn specified(&self, element: &sm::Element, property: sm::StyleProperty) -> InheritedSpecified {
        inherited_specified_value(element, property, self.viewport, self.color_scheme)
    }
}

fn is_user_agent_center(declaration: &sm::StyleDeclaration) -> bool {
    declaration.property == sm::StyleProperty::TextAlign
        && declaration.from.syntax == sm::StyleSyntax::UserAgent
        && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "center")
}

/// A browser centers a `th` only while the alignment it would inherit is the initial one.
fn center_heading(
    element: &mut sm::Element,
    center: sm::StyleValue,
    parent: &ParentText,
) -> Option<sm::StyleValue> {
    let align = match parent.align.as_ref() {
        Some(sm::StyleValue::Keyword { value }) if value == "start" => Some(center),
        inherited => inherited.cloned(),
    };
    let declared = align.clone().unwrap_or_else(|| sm::StyleValue::Unresolved {
        text: "text-align: center".into(),
        reason: "Cannot prove whether the parent text alignment is initial for th centering".into(),
        refinement: None,
    });
    for declaration in &mut element.style {
        if is_user_agent_center(declaration) {
            declaration.value = declared.clone();
        }
    }
    align
}
