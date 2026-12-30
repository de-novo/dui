//! Lays an atomic inline box out on its own.

use super::{
    height_basis::AtomicOuterHeightBasis,
    known::{KnownLayouts, Request, follows_basis},
};
use crate::{
    engine::{
        container_units::length_evidence::container_property_name,
        inline::{
            edges::{inline_box_extras_with_percent_basis, inline_item_physical_margins},
            items::{InlineItem, InlineToken, TransformStyles},
        },
        inline_align,
        intrinsic_limits::Intrinsic,
        layout_pass::{Layout, layout_impl},
        output::{BoxNode, LayoutError, LayoutFacts, LayoutInput, NodeLayoutFacts},
        percentages::length_evidence::pending_percentage_length_expression,
        reasons::push_unresolved_once,
        root_sizing::{RootPercentageBases, RootSizing, RootWidthSpace},
        scroll::ScrollPosition,
        style_values::{keyword, length_contains_percentage},
        text_style::specified_font_size_of,
        units,
        zoom::{local_zoom_factor, positive_zoom, unzoomed_used_length},
    },
    measure::TextMeasurer,
    style::{
        ComputedStyle, FontUnitMetrics, LayoutEnvironment, length_expression_px, value_length_px,
    },
};
use dui_core::source_model as sm;
use std::collections::BTreeSet;

/// Refresh the parent-line measurement token of a non-replaced atomic inline
/// container after its independent formatting context has been laid out again.
/// Only the atomic box's outer size participates in the parent line; the text
/// runs inside the independent context are painted from the nested box tree.
pub(super) fn refresh_atomic_container_token(
    token: &mut InlineToken,
    item: &InlineItem,
    item_index: usize,
) {
    inline_align::set_atomic_box(token, item, item_index);
    if let Some(width) = item.border_box_width {
        token.width = item.margin_left + width + item.margin_right;
    }
}

pub(in crate::engine) fn inline_layout_declaration(
    property: sm::StyleProperty,
    value: sm::StyleValue,
    location: &sm::Location,
) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property,
        value,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: String::new(),
            location: location.clone(),
        },
    }
}

pub(in crate::engine) fn inline_subtree_model(
    mut element: sm::Element,
    overrides: Vec<(sm::StyleProperty, sm::StyleValue)>,
) -> sm::SourceModel {
    let location = element.location.clone();
    for (property, value) in overrides {
        element
            .style
            .retain(|declaration| declaration.property != property);
        element
            .style
            .push(inline_layout_declaration(property, value, &location));
    }
    sm::SourceModel {
        schema_version: sm::SCHEMA_VERSION,
        extractor: sm::Extractor {
            name: "layout-inline-subtree".to_owned(),
            version: "0".to_owned(),
        },
        files: Vec::new(),
        screens: Vec::new(),
        components: vec![sm::Component {
            id: "inline-subtree".to_owned(),
            name: "Inline subtree".to_owned(),
            location,
            slots: Vec::new(),
            root: sm::Node::Element(element),
        }],
        document_style: None,
        document_ancestry: Vec::new(),
        built_css_cascade: None,
        motion: Vec::new(),
        animations: Vec::new(),
        item_schemas: Vec::new(),
        session_reads: Vec::new(),
        session_writes: Vec::new(),
        fetch_reads: Vec::new(),
        tokens: Vec::new(),
        edges: Vec::new(),
        redirect_edges: Vec::new(),
        diagnostics: Vec::new(),
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
        text_selection: None,
    }
}

pub(in crate::engine) fn apply_resolved_atomic_child_heights(
    element: &mut sm::Element,
    items: &[InlineItem],
) {
    let visual_children = if element.light_children_are_rendered() {
        element.children.as_mut_slice()
    } else {
        &mut []
    };
    for child in visual_children {
        let sm::Node::Element(child) = child else {
            continue;
        };
        let resolved = items
            .iter()
            .find(|item| item.id == child.id)
            .and_then(|item| {
                item.resolved_percent_height.map(|(border_height, _)| {
                    (border_height, item.content_box, item.vertical_extras)
                })
            });
        if let Some((border_height, content_box, vertical_extras)) = resolved {
            let specified = if content_box {
                (border_height - vertical_extras).max(0.0)
            } else {
                border_height
            };
            child
                .style
                .retain(|declaration| declaration.property != sm::StyleProperty::Height);
            let location = child.location.clone();
            child.style.push(inline_layout_declaration(
                sm::StyleProperty::Height,
                sm::StyleValue::Length {
                    value: specified,
                    unit: sm::LengthUnit::Px,
                },
                &location,
            ));
            continue;
        }
    }
}

/// The style length that gives `px` layout pixels under `zoom`.
pub(in crate::engine) fn specified_px(px: f64, zoom: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value: unzoomed_used_length(px, zoom),
        unit: sm::LengthUnit::Px,
    }
}

/// The layout input of a subtree model whose root is in `env`.
pub(in crate::engine) fn inline_subtree_input(
    env: LayoutEnvironment,
    inherited_zoom: f64,
) -> LayoutInput {
    LayoutInput {
        component: "inline-subtree".to_owned(),
        width: env.width,
        height: env.height,
        root_font_size: Some(env.root_font_size),
        font_scale: Some(env.font_scale),
        zoom: Some(inherited_zoom),
        color_scheme: Some(if env.dark { "dark" } else { "light" }.to_owned()),
    }
}

fn mark_atomic_external_positioned_unknown(
    node: &mut BoxNode,
    facts: &LayoutFacts,
    positioned_ancestor_inside: bool,
) {
    let fact = facts.get(&node.id);
    let position = fact.and_then(|fact| fact.position.as_deref());
    let external_absolute = position == Some("absolute")
        && !positioned_ancestor_inside
        && !fact.is_some_and(|fact| fact.stands_in_flow);
    let fixed = position == Some("fixed");
    if external_absolute || fixed {
        let reason = if fixed {
            "position: fixed box inside an atomic inline box uses the viewport containing block, which is not proven"
        } else {
            "position: absolute box inside an atomic inline box uses an external containing block, which is not proven"
        };
        push_unresolved_once(&mut node.unresolved, reason);
    }
    // A transform makes a static box a containing block too (CSS Transforms 1 §2).
    let positioned_inside = positioned_ancestor_inside
        || fact.is_some_and(|fact| fact.moved)
        || position.is_some_and(|position| position != "static");
    for child in &mut node.children {
        mark_atomic_external_positioned_unknown(child, facts, positioned_inside);
    }
}

#[derive(Clone, Copy)]
pub(in crate::engine) struct AtomicInlineProbeInput<'a> {
    pub(in crate::engine) element: &'a sm::Element,
    pub(in crate::engine) style: &'a ComputedStyle,
    pub(in crate::engine) inherited: &'a ComputedStyle,
    pub(in crate::engine) env: LayoutEnvironment,
    pub(in crate::engine) display: &'a str,
}

type Overrides = Vec<(sm::StyleProperty, sm::StyleValue)>;

/// The used vertical sizes of the atomic root.
///
/// A percentage vertical size of the atomic root depends on the outer block
/// containing block, not on the viewport-height input of this independent probe.
/// A proven indefinite containing block makes the percentage auto (CSS2 §10.5);
/// a definite flex/grid or specified basis supplies the percentage basis. Only
/// a genuinely unproven basis keeps explicit unresolved evidence.
#[derive(Default)]
struct VerticalSizes {
    overrides: Overrides,
    reasons: Vec<String>,
}

/// Lays the element of an atomic inline box out with given sizes.
struct Probe<'a> {
    input: AtomicInlineProbeInput<'a>,
    font_size: f64,
    /// The width that percentages of the box resolve against, when it is known.
    width_basis: Option<f64>,
    vertical_sizes: Overrides,
    /// The horizontal space of the padding and borders.
    extras: f64,
    /// The layouts of the boxes inside this one.
    known: &'a KnownLayouts,
    /// Whether no other atomic inline box is around this one.
    outermost: bool,
}

impl VerticalSizes {
    fn of(
        input: &AtomicInlineProbeInput<'_>,
        font_size: f64,
        outer_height_basis: AtomicOuterHeightBasis,
    ) -> Self {
        use sm::StyleProperty as P;
        let mut sizes = Self::default();
        for property in [P::Height, P::MinHeight, P::MaxHeight] {
            sizes.add(property, input, font_size, outer_height_basis);
        }
        sizes
    }

    fn add(
        &mut self,
        property: sm::StyleProperty,
        input: &AtomicInlineProbeInput<'_>,
        font_size: f64,
        outer_height_basis: AtomicOuterHeightBasis,
    ) {
        let AtomicInlineProbeInput { style, env, .. } = *input;
        let typed_value = style
            .values
            .get(&property)
            .filter(|value| length_contains_percentage(value));
        let expression = pending_percentage_length_expression(style, property);
        if typed_value.is_none() && expression.is_none() {
            return;
        }
        let resolved = match (outer_height_basis, typed_value, expression) {
            (AtomicOuterHeightBasis::Definite(basis), Some(value), _) => {
                value_length_px(value, env, font_size, basis)
            }
            (AtomicOuterHeightBasis::Definite(basis), None, Some(expression)) => {
                // Element-relative font metrics are not established for this
                // standalone probe. Percent, viewport, px, rem/em and other
                // metrics-independent terms still resolve exactly.
                let mut calc_env = env;
                calc_env.font = FontUnitMetrics::default();
                length_expression_px(expression, calc_env, font_size, Some(basis), None)
            }
            _ => None,
        }
        .filter(|px| px.is_finite());
        if let Some(px) = resolved {
            let value = specified_px(px.max(0.0), positive_zoom(env.zoom));
            self.overrides.push((property, value));
            return;
        }
        let definite = matches!(outer_height_basis, AtomicOuterHeightBasis::Definite(_));
        if typed_value.is_none() && definite {
            // The basis is proven, but another calc term is not. The unresolved
            // declaration already carries that evidence and never reaches the
            // viewport-backed solver, so do not replace it with a misleading
            // basis error.
            return;
        }
        self.overrides.push((property, indefinite_value(property)));
        let unproven = match outer_height_basis {
            AtomicOuterHeightBasis::Unproven => "basis",
            AtomicOuterHeightBasis::Definite(_) => "term",
            AtomicOuterHeightBasis::Auto => return,
        };
        self.reasons.push(format!(
            "{}: atomic inline percentage height {unproven} is not proven",
            container_property_name(property)
        ));
    }
}

/// CSS2 §10.7: with an indefinite containing-block height a percentage
/// minimum behaves as its zero initial value and a percentage maximum
/// as `none`.
fn indefinite_value(property: sm::StyleProperty) -> sm::StyleValue {
    let keyword = |value: &str| sm::StyleValue::Keyword {
        value: value.to_owned(),
    };
    match property {
        sm::StyleProperty::Height => keyword("auto"),
        sm::StyleProperty::MinHeight => sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        },
        _ => keyword("none"),
    }
}

impl Probe<'_> {
    fn layout(
        &self,
        width: Option<sm::StyleValue>,
        width_space: RootWidthSpace,
        measurer: &mut dyn TextMeasurer,
    ) -> Result<Layout, LayoutError> {
        let AtomicInlineProbeInput {
            element,
            style,
            inherited,
            env,
            ..
        } = self.input;
        let mut overrides = self.vertical_sizes.clone();
        overrides.extend(width.map(|width| (sm::StyleProperty::Width, width)));
        let zoom = positive_zoom(env.zoom);
        let local_zoom = local_zoom_factor(&style.values).0;
        let inherited_zoom = positive_zoom(zoom / positive_zoom(local_zoom));
        let mut lay_out = |overrides| {
            crate::turns::finish(layout_impl(
                &inline_subtree_model(element.clone(), overrides),
                &inline_subtree_input(env, inherited_zoom),
                measurer,
                &BTreeSet::new(),
                true,
                RootSizing {
                    outer: Some(units::Outer::of(inherited, env)),
                    width_space,
                    width_basis: self.width_basis,
                    percentage_bases: RootPercentageBases {
                        width: self.width_basis,
                        height: None,
                        atomic_probe: true,
                    },
                    line_marks: true,
                    // Whether a percentage basis follows the contents is not known here.
                    width_from_contents: self.auto_width() || self.percentage_width(),
                    page_scroll: ScrollPosition::default(),
                    known: Some(self.known),
                },
            ))
        };
        if self.outermost {
            return lay_out(overrides);
        }
        // A width of the contents, or one in pixels, is all this layout needs to know.
        let own_width = width_space != RootWidthSpace::Definite
            || (overrides.iter())
                .find(|(property, _)| *property == sm::StyleProperty::Width)
                .map(|(_, width)| width)
                .or_else(|| style.values.get(&sm::StyleProperty::Width))
                .is_some_and(|width| matches!(width, sm::StyleValue::Length { .. }));
        let request = Request {
            element: element.clone(),
            inherited: inherited.clone(),
            env,
            overrides: overrides.clone(),
            width_space,
            width_basis: self
                .width_basis
                .filter(|_| !own_width || follows_basis(style)),
        };
        self.known.get(request, || lay_out(overrides))
    }

    fn auto_width(&self) -> bool {
        let style = self.input.style;
        !style
            .unresolved_values
            .contains_key(&sm::StyleProperty::Width)
            && match style.values.get(&sm::StyleProperty::Width) {
                None => true,
                Some(sm::StyleValue::Keyword { value }) => value == "auto",
                Some(_) => false,
            }
    }

    /// The content size that the width names (CSS Sizing 3 §3.2). The contents are laid out for
    /// it here, because the root of the independent layout would take the whole line.
    fn width_word(&self) -> Option<Intrinsic> {
        Intrinsic::of(&self.input.style.values, sm::StyleProperty::Width)
    }

    fn percentage_width(&self) -> bool {
        let style = self.input.style;
        (style.values.get(&sm::StyleProperty::Width)).is_some_and(length_contains_percentage)
    }

    /// The preferred minimum and the preferred width of the content box.
    ///
    /// Intrinsic probes report the root border box. CSS Sizing 3 §2.3 sizes
    /// fit-content as a content-box size, while the available stretch fit already
    /// excludes the atomic box's margins, border and padding.
    fn intrinsic_widths(&self, measurer: &mut dyn TextMeasurer) -> Option<(f64, f64)> {
        let auto = || {
            (self.percentage_width() || self.width_word().is_some()).then(|| {
                sm::StyleValue::Keyword {
                    value: "auto".to_owned(),
                }
            })
        };
        let max = (self.layout(auto(), RootWidthSpace::MaxContent, measurer)).ok();
        let min = (self.layout(auto(), RootWidthSpace::MinContent, measurer)).ok();
        let preferred = (max?.tree.root.width - self.extras).max(0.0);
        let preferred_minimum = (min?.tree.root.width - self.extras).max(0.0);
        (preferred.is_finite() && preferred_minimum.is_finite())
            .then_some((preferred_minimum.min(preferred), preferred))
    }

    /// The `width` that gives the content box this width.
    fn content_width(&self, width: f64) -> sm::StyleValue {
        let AtomicInlineProbeInput { style, env, .. } = self.input;
        let border_box = keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box");
        let width = if border_box {
            width + self.extras
        } else {
            width
        };
        specified_px(width.max(0.0), positive_zoom(env.zoom))
    }

    /// CSS 2.1 §10.3.9 and CSS Sizing 3 §2.3 shrink-to-fit:
    /// min(max(preferred minimum, available), preferred), with all three
    /// values in the content box. This first pass uses the inline formatter's
    /// current containing width; the final line pass validates that basis.
    fn shrink_to_fit(&self, (preferred_minimum, preferred): (f64, f64)) -> sm::StyleValue {
        let AtomicInlineProbeInput { style, env, .. } = self.input;
        let margins = inline_item_physical_margins(style, env, self.font_size)
            .map(|(left, right, _, _)| left + right)
            .unwrap_or(0.0);
        let available = (self.width_basis.unwrap_or(env.width) - margins - self.extras).max(0.0);
        self.content_width(preferred.min(preferred_minimum.max(available)))
    }
}

/// The boxes of an atomic inline box, and the smallest and preferred width of its border box
/// when they are known and may not be its width.
pub(in crate::engine) struct AtomicLayout {
    pub(in crate::engine) root: BoxNode,
    pub(in crate::engine) facts: LayoutFacts,
    pub(in crate::engine) transforms: TransformStyles,
    pub(in crate::engine) widths: Option<(f64, f64)>,
}

pub(in crate::engine) fn inline_atomic_subtree_probe(
    input: AtomicInlineProbeInput<'_>,
    width_basis: Option<f64>,
    fallback_width: Option<f64>,
    outer_height_basis: AtomicOuterHeightBasis,
    measurer: &mut dyn TextMeasurer,
    known: &KnownLayouts,
) -> Result<AtomicLayout, LayoutError> {
    let AtomicInlineProbeInput {
        element,
        style,
        env,
        display,
        ..
    } = input;
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let percent_base = width_basis.unwrap_or(env.width);
    let (start, end, _, _) =
        inline_box_extras_with_percent_basis(style, env, font_size, percent_base);
    let vertical_sizes = VerticalSizes::of(&input, font_size, outer_height_basis);
    let outermost = !known.is_inside_a_box();
    let inside = KnownLayouts::inside_a_box();
    let probe = Probe {
        input,
        font_size,
        width_basis,
        vertical_sizes: vertical_sizes.overrides,
        extras: start + end,
        known: if outermost { &inside } else { known },
        outermost,
    };
    let mut intrinsic_width_unproven = false;
    let auto_width = probe.auto_width();
    // The widths of a box with a percentage width do not follow the basis of a later pass.
    let word = probe.width_word();
    let widths =
        (auto_width || word.is_some() || (width_basis.is_none() && probe.percentage_width()))
            .then(|| probe.intrinsic_widths(measurer))
            .flatten();
    let width = if !auto_width && word.is_none() {
        None
    } else if let Some(widths) = widths {
        Some(match word {
            Some(Intrinsic::MinContent) => probe.content_width(widths.0),
            Some(Intrinsic::MaxContent) => probe.content_width(widths.1),
            Some(Intrinsic::Fit) | None => probe.shrink_to_fit(widths),
        })
    } else {
        intrinsic_width_unproven = true;
        Some(match (display, fallback_width) {
            ("inline-block", Some(width)) => probe.content_width(width),
            _ => sm::StyleValue::Keyword {
                value: "fit".to_owned(),
            },
        })
    };
    let Layout {
        tree,
        mut facts,
        transforms,
    } = probe.layout(width, RootWidthSpace::Definite, measurer)?;
    let mut root = tree.root;
    if intrinsic_width_unproven {
        push_unresolved_once(
            &mut root.unresolved,
            "width: atomic inline intrinsic size is not proven",
        );
    }
    for reason in &vertical_sizes.reasons {
        push_unresolved_once(&mut root.unresolved, reason);
    }
    // An out-of-flow descendant whose containing block is outside this independent
    // subtree cannot be placed from the subtree alone, unless it takes nothing from that
    // block. Keep its box unknown rather than translating viewport/outer-ancestor
    // coordinates as if they were local to the atomic box. Descendants contained by a positioned box inside the subtree remain
    // proven by that nested layout.
    let root_positioned =
        keyword(&style.values, sm::StyleProperty::Position).is_some_and(|p| p != "static");
    mark_atomic_external_positioned_unknown(&mut root, &facts, root_positioned);
    // The nested root is the same source element as the outer atomic inline item. The
    // outer item fact carries its inline participation; descendant facts carry the
    // formatting context inside the independent atomic box.
    let own = facts.remove(&element.id);
    // A horizontal box in a vertical line has its finished boxes there.
    if let Some(turning) = own.map(|fact| fact.turning)
        && turning.upright.is_some()
    {
        let fact = NodeLayoutFacts {
            inline_item: Some(true),
            turning,
            ..NodeLayoutFacts::default()
        };
        facts.insert(element.id.clone(), fact);
    }
    let edges = probe.extras;
    Ok(AtomicLayout {
        root,
        facts,
        transforms,
        widths: widths.map(|(smallest, preferred)| (smallest + edges, preferred + edges)),
    })
}
