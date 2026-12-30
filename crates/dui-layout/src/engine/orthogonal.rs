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
//! A box inside the subtree may have a writing mode of its own. A vertical one shares the
//! logical layout, because its lines run along `x` too; only its sides and the turn of its
//! contents are its own. A horizontal one is laid out apart ([`nested`]). Replaced elements
//! have their natural size exchanged ([`replaced`]). [`scope`] says which subtrees are laid out
//! here; the other vertical boxes keep their `writingMode:` reasons.

mod advance;
mod combine;
mod mirror;
mod nested;
mod orientation_data;
mod place;
mod replaced;
mod scope;
mod transpose;
mod turn;
mod upright;

pub(crate) use nested::Upright;
pub use turn::GlyphTurn;

use super::{
    atomic_inline::probe::inline_layout_declaration,
    layout_pass::{Layout, layout_impl},
    output::LayoutInput,
    root_sizing::{RootPercentageBases, RootSizing, RootWidthSpace},
    scroll::ScrollPosition,
    style_values::{keyword, non_percent_style_length_px},
    text_style::specified_font_size_of,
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
use taffy::prelude::NodeId;
use turn::Flow;
use upright::Glyphs;

use sm::StyleProperty as P;

/// Whether `element` of a logical layout is the box of a horizontal one, whose lines are
/// physical.
pub(super) fn stands_for_horizontal(element: &sm::Element) -> bool {
    nested::physical(element).is_some()
}

/// A box to lay out apart from the box around it.
#[derive(Clone, Copy)]
enum Root {
    /// A vertical box in a horizontal one.
    Vertical(Flow),
    /// The shell of a horizontal box in a vertical one ([`nested::shell`]).
    Horizontal,
}

/// The vertical subtrees of a layout pass.
#[derive(Default)]
pub(super) struct Orthogonal {
    /// Roots still to lay out.
    roots: BTreeMap<String, Root>,
    /// Every element inside those subtrees, roots included.
    inside: BTreeSet<String>,
    /// The turned subtrees, relative to the border box of their root.
    laid_out: BTreeMap<String, BoxNode>,
    /// The horizontal boxes of this logical layout, which keep their physical boxes until the
    /// subtree is turned.
    pub upright: BTreeMap<String, Upright>,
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
        if nested::physical(element).is_some() {
            self.roots.insert(element.id.clone(), Root::Horizontal);
            collect_ids(element, &mut self.inside);
            return;
        }
        let own = scope::mode(element, parent);
        if let (Some(Some(flow)), None) = (own, parent)
            && scope::block_level(element)
            && scope::laid_out_here(element, flow)
        {
            self.roots.insert(element.id.clone(), Root::Vertical(flow));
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

fn collect_ids(element: &sm::Element, out: &mut BTreeSet<String>) {
    out.insert(element.id.clone());
    for child in &element.children {
        if let sm::Node::Element(child) = child {
            collect_ids(child, out);
        }
    }
}

/// Lays out `element` if it is a root of this pass, and builds the box that stands for it in
/// the layout around it. `None` leaves the element to the engine.
pub(super) fn build(
    builder: &mut Builder<'_>,
    element: &sm::Element,
    inherited: &ComputedStyle,
    parent: Option<NodeId>,
) -> Option<Vec<NodeId>> {
    match builder.orthogonal.roots.remove(&element.id)? {
        Root::Vertical(flow) => build_vertical(builder, (element, flow), inherited, parent),
        Root::Horizontal => nested::build(builder, element, inherited, parent),
    }
}

fn build_vertical(
    builder: &mut Builder<'_>,
    (element, flow): (&sm::Element, Flow),
    inherited: &ComputedStyle,
    parent: Option<NodeId>,
) -> Option<Vec<NodeId>> {
    let rtl = keyword(&inherited.values, P::WritingDirection) == Some("rtl");
    let glyphs = keyword(&inherited.values, P::VerticalGlyphOrientation)
        .and_then(Glyphs::from_keyword)
        .unwrap_or(Glyphs::Mixed);
    let combine =
        combine::Combine::from_keyword(keyword(&inherited.values, P::CombinedUprightText))
            .unwrap_or(combine::Combine::None);
    let (logical, transposed) = transpose::root(element, flow, rtl, (glyphs, combine));
    let available =
        declared_content(inherited, builder.env, Axis::Down).unwrap_or(builder.env.height);
    let auto = declared_auto(&logical);
    let root_glyphs = transposed
        .glyphs
        .get(&element.id)
        .copied()
        .unwrap_or(glyphs);
    let env = builder.env;
    let mut advances = UprightAdvances::new(&mut *builder.measurer, root_glyphs);
    if transposed
        .glyphs
        .values()
        .any(|glyphs| *glyphs != root_glyphs)
    {
        advances.note(advance::MIXED_ORIENTATIONS);
    }
    let Layout {
        tree,
        facts,
        transforms,
    } = lay_out(
        &mut advances,
        env,
        logical,
        inherited,
        (available, auto),
        true,
    )
    .ok()?;
    let mut turned = place::turn(tree.root, flow, (&transposed, &facts), &mut advances);
    for reason in advances.unresolved {
        if !turned.unresolved.iter().any(|known| known == reason) {
            turned.unresolved.push(reason.to_owned());
        }
    }
    for (id, mut fact) in facts {
        if let Some(upright) = fact.turning.upright.take() {
            builder.inline_facts.extend(upright.facts);
        }
        if id != element.id {
            let fact = place::turn_fact(fact, transposed.flow_around(&id).unwrap_or(flow));
            builder.inline_facts.insert(id, fact);
        }
    }
    builder.orthogonal.transforms.extend(transforms);
    let stand_in = stand_in(element, turned.width, turned.height);
    builder
        .orthogonal
        .laid_out
        .insert(element.id.clone(), turned);
    Some(crate::turns::finish(
        builder.build_element(&stand_in, inherited, parent),
    ))
}

/// An axis of a box in the frame its style is in.
#[derive(Clone, Copy)]
enum Axis {
    Across,
    Down,
}

/// The declared content size of a box with the style `style` along `axis`: the inline space of
/// a root in it whose lines cross its own (CSS Writing Modes 4 §7.3.1). Without one that space
/// is the one of the initial containing block.
fn declared_content(style: &ComputedStyle, env: LayoutEnvironment, axis: Axis) -> Option<f64> {
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let px = |property| match style.values.get(&property) {
        None => Some(0.0),
        value => non_percent_style_length_px(value, env, font_size),
    };
    let (size, edges) = match axis {
        Axis::Across => (
            P::Width,
            [
                P::PaddingStart,
                P::PaddingEnd,
                P::BorderLeftWidth,
                P::BorderRightWidth,
            ],
        ),
        Axis::Down => (
            P::Height,
            [
                P::PaddingTop,
                P::PaddingBottom,
                P::BorderTopWidth,
                P::BorderBottomWidth,
            ],
        ),
    };
    let length = px(size).filter(|_| style.values.contains_key(&size))?;
    if keyword(&style.values, P::BoxSizing) != Some("border-box") {
        return Some(length);
    }
    let edges = edges.into_iter().map(px).sum::<Option<f64>>()?;
    Some((length - edges).max(0.0))
}

/// Whether the inline size of `element`, in the layout it is the root of, is auto.
fn declared_auto(element: &sm::Element) -> bool {
    element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == P::Width && declaration.when.is_none())
        .is_none_or(|declaration| {
            matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "auto")
        })
}

/// The layout of a subtree of its own in the `available` inline space: fit-content when its
/// inline size is `auto`. The layout of a `turned` subtree keeps the marks of its lines.
pub(super) fn lay_out(
    measurer: &mut dyn TextMeasurer,
    env: LayoutEnvironment,
    root: sm::Element,
    inherited: &ComputedStyle,
    (available, auto_inline): (f64, bool),
    turned: bool,
) -> Result<Layout, super::output::LayoutError> {
    let model = super::atomic_inline::probe::inline_subtree_model(root, Vec::new());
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
        crate::turns::finish(layout_impl(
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
                line_marks: turned,
                width_from_contents: auto_inline,
                page_scroll: ScrollPosition::default(),
                known: None,
            },
        ))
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
