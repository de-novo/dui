//! Vertical writing modes inside a horizontal box: orthogonal flows (CSS Writing Modes 4
//! §3.1 and §7.3).
//!
//! The engine solves horizontal-tb. A block-level box whose writing mode is vertical while
//! its parent's is horizontal is laid out on its own as the horizontal layout of its
//! logical frame ([`transpose`]), with the line along `x`. The page around it then places
//! a box of the turned size, and the boxes and text lines inside are turned into place
//! ([`place`]). Text that is not upright carries the quarter turn it is painted with.
//!
//! Its auto inline size is fit-content in the available inline space: the definite height
//! of the parent, or else the height of the initial containing block (§7.3.1).
//!
//! Only a subtree of one vertical writing mode is laid out here, and of replaced elements
//! only images and drawings whose width and height are both declared lengths: the transpose
//! swaps those, and a natural size, which is physical, is never needed. The other vertical
//! boxes keep their `writingMode:` reasons.

mod advance;
mod combine;
mod orientation_data;
mod place;
mod transpose;
mod turn;
mod upright;

pub use turn::GlyphTurn;

use super::{
    atomic_inline::probe::inline_layout_declaration,
    element_style::default_display,
    layout_pass::{Layout, layout_impl},
    output::LayoutInput,
    root_sizing::{RootPercentageBases, RootSizing, RootWidthSpace},
    style_values::keyword,
    tree_build::builder::Builder,
    units,
};
use crate::{
    BoxNode,
    measure::TextMeasurer,
    style::{ComputedStyle, LayoutEnvironment},
    transform::TransformStyle,
};
use advance::UprightAdvances;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use taffy::prelude::*;
use turn::Flow;
use upright::Glyphs;

use sm::StyleProperty as P;

/// Elements whose own presence makes a subtree one this module does not lay out: replaced
/// content has a natural size in physical axes.
const REPLACED: [&str; 14] = [
    "img", "svg", "video", "canvas", "iframe", "object", "embed", "input", "textarea", "select",
    "button", "progress", "meter", "audio",
];

/// Replaced elements laid out in a vertical subtree when both their sizes are declared.
const SIZED_REPLACED: [&str; 4] = ["img", "svg", "canvas", "video"];

const BLOCK_LEVEL: [&str; 5] = ["block", "flow-root", "flex", "grid", "list-item"];

/// The vertical subtrees of a layout pass.
#[derive(Default)]
pub(super) struct Orthogonal {
    /// Roots still to lay out, with their writing mode.
    roots: BTreeMap<String, Flow>,
    /// Every element inside those subtrees, roots included.
    inside: BTreeSet<String>,
    /// The turned subtrees, relative to the border box of their root.
    laid_out: BTreeMap<String, BoxNode>,
    pub transforms: BTreeMap<String, TransformStyle>,
}

impl Orthogonal {
    /// Finds the subtrees of `component_root` that this module lays out.
    pub(super) fn of(component_root: &sm::Node) -> Self {
        let mut out = Orthogonal::default();
        out.find(component_root, None);
        out
    }

    /// Whether the element is inside a subtree laid out here, so that the reasons of an
    /// unsupported vertical writing mode are not its own.
    pub(super) fn covers(&self, id: &str) -> bool {
        self.inside.contains(id)
    }

    fn find(&mut self, node: &sm::Node, parent: Option<Flow>) {
        let sm::Node::Element(element) = node else {
            for child in node.children() {
                self.find(child, parent);
            }
            return;
        };
        let own = mode(element, parent);
        if let (Some(Some(flow)), None) = (own, parent)
            && block_level(element)
            && uniform(element, flow)
        {
            self.roots.insert(element.id.clone(), flow);
            collect_ids(element, &mut self.inside);
            return;
        }
        let Some(own) = own else {
            // An unproven writing mode keeps the reasons the engine gives.
            return;
        };
        for child in &element.children {
            self.find(child, own);
        }
    }
}

/// The writing mode of an element: `Some(None)` is horizontal-tb and `None` unproven.
fn mode(element: &sm::Element, parent: Option<Flow>) -> Option<Option<Flow>> {
    if element
        .unmodeled_style
        .iter()
        .any(|style| style.css_property.contains("writing-mode"))
    {
        return None;
    }
    let Some(declaration) = element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == P::WritingMode)
    else {
        return Some(parent);
    };
    if declaration.when.is_some() {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Keyword { value } => match value.as_str() {
            "horizontal-tb" | "initial" => Some(None),
            "inherit" => Some(parent),
            other => Flow::from_keyword(other).map(Some),
        },
        _ => None,
    }
}

fn block_level(element: &sm::Element) -> bool {
    let display =
        transpose::keyword(element, P::Display).unwrap_or_else(|| default_display(&element.tag));
    BLOCK_LEVEL.contains(&display)
}

/// Whether every element below `element` keeps its writing mode and none is replaced but a
/// sized image or drawing.
fn uniform(element: &sm::Element, flow: Flow) -> bool {
    let tag = element.tag.to_ascii_lowercase();
    (!REPLACED.contains(&tag.as_str())
        || (SIZED_REPLACED.contains(&tag.as_str()) && sized(element)))
        && element.children.iter().all(|child| match child {
            sm::Node::Element(child) => {
                mode(child, Some(flow)) == Some(Some(flow)) && uniform(child, flow)
            }
            sm::Node::Text(_) => true,
            // Nodes the expansion leaves unexpanded have no proven boxes to turn.
            sm::Node::Fragment(_)
            | sm::Node::Layer(_)
            | sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_)
            | sm::Node::Placeholder(_) => false,
        })
}

/// Whether the element's width and height are both unconditional lengths in pixels or
/// font units, which do not depend on the axis they are resolved in.
fn sized(element: &sm::Element) -> bool {
    [P::Width, P::Height].iter().all(|property| {
        element
            .style
            .iter()
            .rev()
            .find(|declaration| declaration.property == *property)
            .is_some_and(|declaration| {
                declaration.when.is_none()
                    && matches!(
                        declaration.value,
                        sm::StyleValue::Length {
                            unit: sm::LengthUnit::Px | sm::LengthUnit::Em | sm::LengthUnit::Rem,
                            ..
                        }
                    )
            })
    })
}

fn collect_ids(element: &sm::Element, out: &mut BTreeSet<String>) {
    out.insert(element.id.clone());
    for child in &element.children {
        if let sm::Node::Element(child) = child {
            collect_ids(child, out);
        }
    }
}

/// Lays out `element` if it is a vertical root of this pass, and builds the box that stands
/// for it in the page. `None` leaves the element to the engine.
pub(super) fn build(
    builder: &mut Builder<'_>,
    element: &sm::Element,
    inherited: &ComputedStyle,
    parent: Option<NodeId>,
) -> Option<Vec<NodeId>> {
    let flow = builder.orthogonal.roots.remove(&element.id)?;
    let rtl = keyword(&inherited.values, P::WritingDirection) == Some("rtl");
    let glyphs = keyword(&inherited.values, P::VerticalGlyphOrientation)
        .and_then(Glyphs::from_keyword)
        .unwrap_or(Glyphs::Mixed);
    let combine =
        combine::Combine::from_keyword(keyword(&inherited.values, P::CombinedUprightText))
            .unwrap_or(combine::Combine::None);
    let (logical, facts) = transpose::root(element, flow, rtl, (glyphs, combine));
    let available = available_inline(builder, parent);
    let auto_inline = logical
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == P::Width && declaration.when.is_none())
        .is_none_or(|declaration| {
            matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "auto")
        });
    let root_glyphs = facts.glyphs.get(&element.id).copied().unwrap_or(glyphs);
    let env = builder.env;
    let mut advances = UprightAdvances::new(&mut *builder.measurer, root_glyphs);
    if facts.glyphs.values().any(|glyphs| *glyphs != root_glyphs) {
        advances.note(advance::MIXED_ORIENTATIONS);
    }
    let laid_out = lay_out(
        &mut advances,
        env,
        logical,
        inherited,
        available,
        auto_inline,
    )
    .ok()?;
    let mut turned = place::turn(&laid_out.tree.root, flow, &facts, &mut advances);
    for reason in advances.unresolved {
        if !turned.unresolved.iter().any(|known| known == reason) {
            turned.unresolved.push(reason.to_owned());
        }
    }
    let mut sub_facts = laid_out.facts;
    sub_facts.remove(&element.id);
    builder.inline_facts.extend(
        sub_facts
            .into_iter()
            .map(|(id, fact)| (id, place::turn_fact(fact, flow))),
    );
    builder.orthogonal.transforms.extend(laid_out.transforms);
    let stand_in = stand_in(element, turned.width, turned.height);
    builder
        .orthogonal
        .laid_out
        .insert(element.id.clone(), turned);
    Some(builder.build_element(&stand_in, inherited, parent))
}

/// The inline space of the vertical root: the definite height of its parent, or the height
/// of the initial containing block (CSS Writing Modes 4 §7.3.1).
fn available_inline(builder: &Builder<'_>, parent: Option<NodeId>) -> f64 {
    parent
        .and_then(|parent| builder.tree.style(parent).ok())
        .and_then(|style| style.size.height.into_option())
        .map_or(builder.env.height, f64::from)
}

/// The logical layout of the subtree: fit-content when its inline size is auto.
fn lay_out(
    measurer: &mut dyn TextMeasurer,
    env: LayoutEnvironment,
    logical: sm::Element,
    inherited: &ComputedStyle,
    available: f64,
    auto_inline: bool,
) -> Result<Layout, super::output::LayoutError> {
    let model = super::atomic_inline::probe::inline_subtree_model(logical, Vec::new());
    let input = LayoutInput {
        component: "inline-subtree".to_owned(),
        width: env.width,
        height: env.height,
        root_font_size: Some(env.root_font_size),
        font_scale: Some(env.font_scale),
        zoom: Some(env.zoom),
        color_scheme: Some(if env.dark { "dark" } else { "light" }.to_owned()),
    };
    let mut pass = |width_space| {
        layout_impl(
            &model,
            &input,
            &mut *measurer,
            &BTreeSet::new(),
            true,
            RootSizing {
                outer: Some(units::Outer::of(inherited, env)),
                width_space,
                width_basis: Some(available),
                percentage_bases: RootPercentageBases {
                    width: Some(available),
                    height: None,
                    atomic_probe: false,
                },
            },
        )
    };
    if auto_inline {
        let preferred = pass(RootWidthSpace::MaxContent)?;
        if preferred.tree.root.width <= available {
            return Ok(preferred);
        }
    }
    pass(RootWidthSpace::Definite)
}

/// The element without its children and with the turned border-box size, for the page.
fn stand_in(element: &sm::Element, width: f64, height: f64) -> sm::Element {
    let mut out = element.clone();
    out.children.clear();
    out.style.retain(|declaration| {
        !matches!(
            declaration.property,
            P::Width
                | P::Height
                | P::MinWidth
                | P::MinHeight
                | P::MaxWidth
                | P::MaxHeight
                | P::BoxSizing
                | P::AspectRatio
        )
    });
    let px = |value| sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    };
    for (property, value) in [
        (P::Width, px(width)),
        (P::Height, px(height)),
        (
            P::BoxSizing,
            sm::StyleValue::Keyword {
                value: "border-box".to_owned(),
            },
        ),
    ] {
        out.style.push(inline_layout_declaration(
            property,
            value,
            &element.location,
        ));
    }
    out
}

/// Puts the turned subtrees in the boxes that stood for their roots.
pub(super) fn graft(node: &mut BoxNode, orthogonal: &mut Orthogonal) {
    if let Some(mut turned) = orthogonal.laid_out.remove(&node.id) {
        super::tree_shift::translate_tree(&mut turned, node.x, node.y);
        node.children = turned.children;
        node.text_lines = turned.text_lines;
        for reason in turned.unresolved {
            if !node.unresolved.contains(&reason) {
                node.unresolved.push(reason);
            }
        }
        return;
    }
    for child in &mut node.children {
        graft(child, orthogonal);
    }
}
