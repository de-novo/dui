//! Sizes that only native toolkits have, written with the flex rules this engine already
//! applies.
//!
//! - `spacePriority` (SwiftUI `layoutPriority`): a stack gives its space to the children of
//!   the highest priority first. The others give way until they are at their least size.
//!
//! `shrinkOrder` and a text that keeps to its longest line need a first layout and are in
//! [`super::shrink_order`] and [`super::hugging_text`].
//! `subtreeFit` is fitted after layout ([`crate::subtree_fit`]).

use super::{
    html_boxes, hugging_text,
    layout_pass::{Layout, layout_impl},
    output::{LayoutError, LayoutInput},
    root_sizing::RootSizing,
    scroll::ScrollPosition,
    shrink_order,
};
use crate::measure::TextMeasurer;
use dui_core::source_model as sm;
use sm::StyleProperty as P;
use std::collections::{BTreeMap, BTreeSet};

/// How much more an item of the next lower priority shrinks, and one of the next higher
/// priority grows. Flex layout freezes an item at its limit and goes on with the others, so
/// a large ratio serves one priority after the other.
const STEP: f64 = 10_000.0;

/// The properties [`own`] is asked for.
const READ: [P; 9] = [
    P::SpacePriority,
    P::ShrinkOrder,
    P::Direction,
    P::Wrap,
    P::Position,
    P::Grow,
    P::Shrink,
    P::OverflowX,
    P::OverflowY,
];

/// The value a token stands for, or the value itself.
fn resolved(value: &sm::StyleValue) -> &sm::StyleValue {
    match value {
        sm::StyleValue::Token {
            resolved: Some(value),
            ..
        } => resolved(value),
        _ => value,
    }
}

/// Writes the value of the parent in the place of each `inherit` of the properties this module
/// reads. One whose parent declares nothing stays as it is.
fn spell_out_inherited(node: &mut sm::Node, parent: &BTreeMap<P, sm::StyleValue>) {
    let mut own_values = BTreeMap::new();
    if let sm::Node::Element(element) = node {
        for item in element.style.iter_mut().filter(|item| item.when.is_none()) {
            if !READ.contains(&item.property) {
                continue;
            }
            let inherits = matches!(resolved(&item.value),
                sm::StyleValue::Keyword { value } if value == "inherit");
            if inherits {
                let Some(value) = parent.get(&item.property) else {
                    own_values.remove(&item.property);
                    continue;
                };
                item.value = value.clone();
            }
            own_values.insert(item.property, item.value.clone());
        }
    }
    for child in node.children_mut() {
        spell_out_inherited(child, &own_values);
    }
}

fn declares(node: &sm::Node, properties: &[P]) -> bool {
    matches!(node, sm::Node::Element(element)
        if element.style.iter().any(|item| properties.contains(&item.property)))
}

pub(super) fn own(element: &sm::Element, property: P) -> Option<&sm::StyleValue> {
    let declared = |item: &&sm::StyleDeclaration| item.property == property && item.when.is_none();
    element
        .style
        .iter()
        .rfind(declared)
        .map(|item| resolved(&item.value))
        .filter(|value| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto"))
}

fn priority(node: &sm::Node) -> Option<f64> {
    let sm::Node::Element(element) = node else {
        return None;
    };
    match own(element, P::SpacePriority)? {
        sm::StyleValue::Number { value } => Some(*value),
        _ => None,
    }
}

fn any(node: &sm::Node, test: &dyn Fn(&sm::Node) -> bool) -> bool {
    test(node) || node.children().into_iter().any(|child| any(child, test))
}

fn declare(element: &sm::Element, property: P, value: sm::StyleValue) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        property,
        value,
        important: None,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::UserAgent,
            text: String::new(),
            location: element.location.clone(),
        },
    }
}

pub(super) fn append(node: &mut sm::Node, values: Vec<(P, sm::StyleValue)>) {
    if let sm::Node::Element(element) = node {
        for (property, value) in values {
            let declaration = declare(element, property, value);
            element.style.push(declaration);
        }
    }
}

/// Weighs the flex factors of the children by the rank of their priority.
fn prioritize(element: &mut sm::Element) {
    let priorities: Vec<f64> = element
        .children
        .iter()
        .map(|child| priority(child).unwrap_or(0.0))
        .collect();
    let mut ranks = priorities.clone();
    ranks.sort_by(f64::total_cmp);
    ranks.dedup();
    if ranks.len() < 2 {
        return;
    }
    for (child, priority) in element.children.iter_mut().zip(priorities) {
        let rank = ranks.iter().position(|rank| *rank == priority).unwrap_or(0);
        let factor = |child: &sm::Node, property, initial| match child {
            sm::Node::Element(child) => match own(child, property) {
                Some(sm::StyleValue::Number { value }) => *value,
                _ => initial,
            },
            _ => initial,
        };
        let shrink = factor(child, P::Shrink, 1.0) * STEP.powi((ranks.len() - 1 - rank) as i32);
        let grow = factor(child, P::Grow, 0.0) * STEP.powi(rank as i32);
        append(
            child,
            vec![
                (P::Shrink, sm::StyleValue::Number { value: shrink }),
                (P::Grow, sm::StyleValue::Number { value: grow }),
            ],
        );
    }
}

fn prepare(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node
        && element
            .children
            .iter()
            .any(|child| priority(child).is_some())
    {
        prioritize(element);
    }
    for child in node.children_mut() {
        prepare(child);
    }
}

/// A layout with the sizes of this module. Without any it is the ordinary one.
pub(super) async fn layout(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
    page_scroll: ScrollPosition,
) -> Result<Layout, LayoutError> {
    let settled = sm::settled(model);
    let model = settled.as_ref().unwrap_or(model);
    let shown = html_boxes::arranged_model(model, &input.component);
    let model = shown.as_ref().unwrap_or(model);
    let sizing = RootSizing {
        page_scroll,
        ..RootSizing::viewport(input)
    };
    let component = model
        .components
        .iter()
        .position(|c| c.id == input.component);
    let root = component.map(|index| &model.components[index].root);
    let lay_out = async |model: &sm::SourceModel, measurer: &mut dyn TextMeasurer| {
        layout_impl(model, input, measurer, ids, true, sizing).await
    };
    let (Some(index), Some(root)) = (component, root) else {
        return lay_out(model, measurer).await;
    };
    let hugs = any(root, &hugging_text::applies);
    let orders = any(root, &|node| {
        declares(node, &[P::SpacePriority, P::ShrinkOrder])
    });
    if !hugs && !orders {
        return lay_out(model, measurer).await;
    }
    let mut prepared = model.clone();
    let root = &mut prepared.components[index].root;
    spell_out_inherited(root, &BTreeMap::new());
    if any(root, &|node| priority(node).is_some()) {
        prepare(root);
    }
    let ordered = any(root, &shrink_order::applies);
    if ordered {
        shrink_order::keep_sizes(root);
    }
    let mut layout = lay_out(&prepared, measurer).await?;
    // A box that gives way changes the room of the ones inside it, so each round goes deeper.
    let mut served = BTreeSet::new();
    let mut give_way = |model: &mut sm::SourceModel, laid: &Layout| {
        let root = &mut model.components[index].root;
        shrink_order::give_way(root, &laid.tree.root, &mut served)
    };
    while ordered && give_way(&mut prepared, &layout) {
        layout = lay_out(&prepared, measurer).await?;
    }
    if hugs {
        let pixel = measurer.device_scale().recip();
        let root = &mut prepared.components[index].root;
        if hugging_text::limit(root, &layout.tree.root, pixel) {
            layout = lay_out(&prepared, measurer).await?;
        }
    }
    Ok(layout)
}
