//! Horizontal boxes inside a vertical subtree. Such a box is a horizontal layout of its own:
//! in the logical layout around it, a [`shell`] of its turned size stands for it, and its
//! physical boxes take the place of the shell when the subtree is turned.
//!
//! Its auto width is fit-content in the available width: the definite width of its parent, or
//! else the width of the initial containing block (CSS Writing Modes 4 §7.3.1).

use super::{Axis, declared_auto, declared_content, lay_out, stand_in};
use crate::{
    BoxNode, LayoutFacts,
    engine::{tree_build::builder::Builder, tree_shift::translate_tree},
    measure::TextMeasurer,
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::prelude::NodeId;

use sm::StyleProperty as P;

const HEIGHT: &str = "writingMode: a percentage height of a horizontal box in a vertical one \
     that declares no length for its lines is not resolved";

/// The finished layout of a horizontal box in a vertical subtree, with its border box at 0,0.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Upright {
    pub tree: BoxNode,
    pub facts: LayoutFacts,
}

/// The box that stands for `physical` in the logical layout, whose own style `transposed` has.
/// It holds the element it stands for: no other element has a child of its own id.
pub(super) fn shell(mut transposed: sm::Element, physical: sm::Element) -> sm::Element {
    transposed.children = vec![sm::Node::Element(physical)];
    transposed
}

/// The element that a shell stands for.
pub(super) fn physical(element: &sm::Element) -> Option<&sm::Element> {
    match element.children.as_slice() {
        [sm::Node::Element(child)] if child.id == element.id => Some(child),
        _ => None,
    }
}

/// The outer styles of a box, which act in the page around it.
pub(super) fn is_outer(property: P) -> bool {
    matches!(
        property,
        P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::Position
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
            | P::Float
            | P::Clear
    )
}

/// Gives percentage heights of a box the part of `line` they are, the length of the lines of the
/// vertical box around it. Without one they are left out. Returns whether all are resolved.
fn resolve_heights(element: &mut sm::Element, line: Option<f64>) -> bool {
    let mut resolved = true;
    element.style.retain_mut(|declaration| {
        let is_height = matches!(
            declaration.property,
            P::Height | P::MinHeight | P::MaxHeight
        );
        let sm::StyleValue::Length {
            value: part,
            unit: sm::LengthUnit::Percent,
        } = declaration.value
        else {
            return true;
        };
        if !is_height {
            return true;
        }
        let Some(line) = line else {
            resolved = false;
            return false;
        };
        declaration.value = sm::StyleValue::Length {
            value: line * part / 100.0,
            unit: sm::LengthUnit::Px,
        };
        true
    });
    resolved
}

/// Lays out the element that `shell` stands for and builds the shell in its turned size.
pub(super) fn build(
    builder: &mut Builder<'_>,
    shell: &sm::Element,
    inherited: &ComputedStyle,
    parent: Option<NodeId>,
) -> Option<Vec<NodeId>> {
    let mut element = physical(shell)?.clone();
    element
        .style
        .retain(|declaration| !is_outer(declaration.property));
    let available =
        declared_content(inherited, builder.env, Axis::Down).unwrap_or(builder.env.width);
    // Down the page is along the line in the style of the parent.
    let line = declared_content(inherited, builder.env, Axis::Across);
    let resolved = resolve_heights(&mut element, line);
    let auto = declared_auto(&element);
    let env = builder.env;
    let measurer: &mut dyn TextMeasurer = if builder.measurer.horizontal().is_some() {
        builder.measurer.horizontal()?
    } else {
        &mut *builder.measurer
    };
    let laid_out = lay_out(measurer, env, element, inherited, (available, auto), false).ok()?;
    let mut tree = laid_out.tree.root;
    let (x, y) = (tree.x, tree.y);
    translate_tree(&mut tree, -x, -y);
    if !resolved {
        tree.unresolved.push(HEIGHT.to_owned());
    }
    builder.orthogonal.transforms.extend(laid_out.transforms);
    // Down the page is along the line here.
    let stand_in = stand_in(shell, tree.height, tree.width);
    let mut facts = laid_out.facts;
    facts.remove(&shell.id);
    builder
        .orthogonal
        .upright
        .insert(shell.id.clone(), Upright { tree, facts });
    Some(crate::turns::finish(
        builder.build_element(&stand_in, inherited, parent),
    ))
}
