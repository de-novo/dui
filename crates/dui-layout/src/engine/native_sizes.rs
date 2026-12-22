//! Sizes that only native toolkits have, written with the flex and transform rules this
//! engine already applies.
//!
//! - `subtreeFit` (Flutter `FittedBox`, WPF `Viewbox`): the content is laid out without a
//!   constraint, the box takes its proportions, and the content is scaled into the box.
//! - `spacePriority` (SwiftUI `layoutPriority`): a stack gives its space to the children of
//!   the highest priority first. The others give way until they are at their least size.

use super::{
    html_boxes,
    inline::items::TransformStyles,
    layout_pass::{Layout, layout_impl},
    output::{LayoutError, LayoutInput},
    root_sizing::RootSizing,
};
use crate::{
    BoxNode, TextMeasurer,
    style::{FontUnitMetrics, LayoutEnvironment},
    transform::TransformStyle,
};
use dui_core::source_model as sm;
use sm::StyleProperty as P;
use std::collections::{BTreeMap, BTreeSet};

/// How much more an item of the next lower priority shrinks, and one of the next higher
/// priority grows. Flex layout freezes an item at its limit and goes on with the others, so
/// a large ratio serves one priority after the other.
const STEP: f64 = 10_000.0;

/// The width and height of the content of each fitted box, by the id of the box.
type Naturals = BTreeMap<String, (f64, f64)>;

fn own(element: &sm::Element, property: P) -> Option<&sm::StyleValue> {
    let declared = |item: &&sm::StyleDeclaration| item.property == property && item.when.is_none();
    element
        .style
        .iter()
        .rfind(declared)
        .map(|item| &item.value)
        .filter(|value| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto"))
}

fn fit(element: &sm::Element) -> Option<&str> {
    match own(element, P::SubtreeFit)? {
        sm::StyleValue::Keyword { value } if value != "normal" && value != "inherit" => Some(value),
        _ => None,
    }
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

fn keyword(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

fn length(value: f64, unit: sm::LengthUnit) -> sm::StyleValue {
    sm::StyleValue::Length { value, unit }
}

fn append(node: &mut sm::Node, values: Vec<(P, sm::StyleValue)>) {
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

/// Lays the content of a fitted box out at its own size, in the middle of the box. With
/// `naturals` the box takes the proportions of its content where it has no size of its own.
fn fitted(element: &mut sm::Element, naturals: Option<&Naturals>) {
    for child in &mut element.children {
        append(
            child,
            vec![(P::Shrink, sm::StyleValue::Number { value: 0.0 })],
        );
    }
    let mut before = vec![
        (P::JustifyContent, keyword("center")),
        (P::AlignItems, keyword("center")),
    ];
    if let Some((width, height)) = naturals.and_then(|sizes| sizes.get(&element.id)) {
        if own(element, P::Width).is_none() && own(element, P::Height).is_none() {
            before.push((P::Width, length(*width, sm::LengthUnit::Px)));
            before.push((P::MaxWidth, length(100.0, sm::LengthUnit::Percent)));
        }
        if *width > 0.0 && *height > 0.0 {
            let value = width / height;
            before.push((P::AspectRatio, sm::StyleValue::Number { value }));
            before.push((P::MinHeight, length(0.0, sm::LengthUnit::Px)));
        }
    }
    let before: Vec<_> = before
        .into_iter()
        .map(|(property, value)| declare(element, property, value))
        .collect();
    let after = [
        (P::Display, keyword("flex")),
        (P::Direction, keyword("row")),
        (P::Wrap, keyword("nowrap")),
    ]
    .map(|(property, value)| declare(element, property, value));
    element.style.splice(0..0, before);
    element.style.extend(after);
}

fn prepare(node: &mut sm::Node, naturals: Option<&Naturals>) {
    if let sm::Node::Element(element) = node {
        if element
            .children
            .iter()
            .any(|child| priority(child).is_some())
        {
            prioritize(element);
        }
        if fit(element).is_some() {
            fitted(element, naturals);
        }
    }
    for child in node.children_mut() {
        prepare(child, naturals);
    }
}

fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, id))
}

fn fits(node: &sm::Node, out: &mut Vec<(String, String)>) {
    if let sm::Node::Element(element) = node
        && let Some(fit) = fit(element)
    {
        out.push((element.id.clone(), fit.to_owned()));
    }
    for child in node.children() {
        fits(child, out);
    }
}

/// The box around everything a fitted box holds: x, y, width and height.
fn content(node: &BoxNode) -> Option<(f64, f64, f64, f64)> {
    let left = node.children.iter().map(|child| child.x).reduce(f64::min)?;
    let top = node.children.iter().map(|child| child.y).reduce(f64::min)?;
    let right = node.children.iter().map(|child| child.x + child.width);
    let bottom = node.children.iter().map(|child| child.y + child.height);
    Some((
        left,
        top,
        right.reduce(f64::max)? - left,
        bottom.reduce(f64::max)? - top,
    ))
}

/// The horizontal and vertical scale of content of `size` in a box of `area`
/// (Flutter `applyBoxFit`).
fn scale(fit: &str, size: (f64, f64), area: (f64, f64)) -> (f64, f64) {
    let (x, y) = (area.0 / size.0, area.1 / size.1);
    let both = |factor| (factor, factor);
    match fit {
        "fill" => (x, y),
        "contain" => both(x.min(y)),
        "cover" => both(x.max(y)),
        "fit-width" => both(x),
        "fit-height" => both(y),
        "scale-down" => both(x.min(y).min(1.0)),
        _ => both(1.0),
    }
}

/// The transforms that scale the content of a fitted box.
enum Scaled {
    /// The content already has the size of the box, or no size.
    Same,
    /// Some of the content cannot take the transform.
    Blocked,
    By(Vec<(String, TransformStyle)>),
}

/// The point of a line that stays where it is when content of `size` at `start` is scaled.
/// The content keeps its place between the free space on both sides, which is negative
/// where it overflows.
fn still(start: f64, size: f64, from: f64, space: f64) -> f64 {
    let free = space - size;
    let share = if free.abs() < 1e-6 {
        0.5
    } else {
        (start - from) / free
    };
    from + share * space
}

fn scaled_content(
    node: &BoxNode,
    fit: &str,
    transforms: &TransformStyles,
    env: LayoutEnvironment,
) -> Scaled {
    let Some((left, top, width, height)) =
        content(node).filter(|(_, _, width, height)| *width > 0.0 && *height > 0.0)
    else {
        return Scaled::Same;
    };
    let edge = |border: f64, padding: f64| border + padding;
    let area = (
        node.x + edge(node.border.left, node.padding.left),
        node.y + edge(node.border.top, node.padding.top),
        node.width
            - edge(node.border.left, node.padding.left)
            - edge(node.border.right, node.padding.right),
        node.height
            - edge(node.border.top, node.padding.top)
            - edge(node.border.bottom, node.padding.bottom),
    );
    let (x, y) = scale(fit, (width, height), (area.2, area.3));
    if (x, y) == (1.0, 1.0) {
        return Scaled::Same;
    }
    let blocked = |child: &BoxNode| transforms.contains_key(&child.id) || child.kind == "text";
    if node.children.iter().any(blocked) {
        return Scaled::Blocked;
    }
    let origin = (
        still(left, width, area.0, area.2),
        still(top, height, area.1, area.3),
    );
    let px = |value| length(value, sm::LengthUnit::Px);
    let styled = node.children.iter().filter_map(|child| {
        let values = BTreeMap::from([
            (
                P::Transform,
                sm::StyleValue::Transforms {
                    operations: vec![sm::TransformOperation::Scale(sm::ScaleOperation {
                        scale: sm::ScaleAxes { x, y, z: None },
                    })],
                },
            ),
            (P::TransformOriginX, px(origin.0 - child.x)),
            (P::TransformOriginY, px(origin.1 - child.y)),
        ]);
        let style = TransformStyle::of(&values, env, 16.0, false)?;
        Some((child.id.clone(), style))
    });
    Scaled::By(styled.collect())
}

/// A layout with the sizes of this module. Without any it is the ordinary one.
pub(super) fn layout(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
) -> Result<Layout, LayoutError> {
    let settled = sm::settled(model);
    let model = settled.as_ref().unwrap_or(model);
    let shown = html_boxes::arranged_model(model, &input.component);
    let model = shown.as_ref().unwrap_or(model);
    let sizing = RootSizing::viewport(input);
    let component = model
        .components
        .iter()
        .position(|c| c.id == input.component);
    let root = component.map(|index| &model.components[index].root);
    let fitting = |node: &sm::Node| matches!(node, sm::Node::Element(item) if fit(item).is_some());
    let has_fits = root.is_some_and(|root| any(root, &fitting));
    let (Some(index), true) = (
        component,
        has_fits || root.is_some_and(|root| any(root, &|node| priority(node).is_some())),
    ) else {
        return layout_impl(model, input, measurer, ids, true, sizing);
    };
    let prepared = |naturals: Option<&Naturals>| {
        let mut prepared = model.clone();
        prepare(&mut prepared.components[index].root, naturals);
        prepared
    };
    let first = layout_impl(&prepared(None), input, measurer, ids, true, sizing)?;
    if !has_fits {
        return Ok(first);
    }
    let mut boxes = Vec::new();
    fits(&model.components[index].root, &mut boxes);
    let naturals: Naturals = boxes
        .iter()
        .filter_map(|(id, _)| {
            let (_, _, width, height) = content(find(&first.tree.root, id)?)?;
            Some((id.clone(), (width, height)))
        })
        .collect();
    let mut layout = layout_impl(
        &prepared(Some(&naturals)),
        input,
        measurer,
        ids,
        true,
        sizing,
    )?;
    let env = LayoutEnvironment {
        width: input.width,
        height: input.height,
        root_font_size: input.root_font_size.unwrap_or(16.0),
        font_scale: input.font_scale.unwrap_or(1.0),
        zoom: input.zoom.unwrap_or(1.0),
        dark: false,
        font: FontUnitMetrics::default(),
    };
    for (id, fit) in &boxes {
        let Some(node) = find_mut(&mut layout.tree.root, id) else {
            continue;
        };
        match scaled_content(node, fit, &layout.transforms, env) {
            Scaled::Same => {}
            Scaled::Blocked => node.unresolved.push(
                "subtreeFit: content that is plain text or has a transform of its own is not scaled"
                    .to_owned(),
            ),
            Scaled::By(styled) => layout.transforms.extend(styled),
        }
    }
    Ok(layout)
}

fn find_mut<'a>(node: &'a mut BoxNode, id: &str) -> Option<&'a mut BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children
        .iter_mut()
        .find_map(|child| find_mut(child, id))
}
