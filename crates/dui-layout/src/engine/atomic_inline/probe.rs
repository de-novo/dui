//! Lays an atomic inline box out on its own.

use super::height_basis::AtomicOuterHeightBasis;
use crate::{
    engine::{
        container_units::length_evidence::container_property_name,
        inline::{
            edges::{inline_box_extras_with_percent_basis, inline_item_physical_margins},
            items::{InlineItem, InlineToken, TransformStyles},
        },
        inline_align,
        layout_pass::{Layout, layout_impl},
        output::{BoxNode, LayoutError, LayoutFacts, LayoutInput},
        percentages::length_evidence::pending_percentage_length_expression,
        reasons::push_unresolved_once,
        root_sizing::{RootPercentageBases, RootSizing, RootWidthSpace},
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

fn inline_subtree_layout_pass(
    model: &sm::SourceModel,
    input: &LayoutInput,
    outer: units::Outer<'_>,
    width_space: RootWidthSpace,
    width_basis: Option<f64>,
    measurer: &mut dyn TextMeasurer,
) -> Result<Layout, LayoutError> {
    layout_impl(
        model,
        input,
        measurer,
        &BTreeSet::new(),
        true,
        RootSizing {
            outer: Some(outer),
            width_space,
            width_basis,
            percentage_bases: RootPercentageBases {
                width: width_basis,
                height: None,
                atomic_probe: true,
            },
        },
    )
}

fn mark_atomic_external_positioned_unknown(
    node: &mut BoxNode,
    facts: &LayoutFacts,
    positioned_ancestor_inside: bool,
) {
    let fact = facts.get(&node.id);
    let position = fact.and_then(|fact| fact.position.as_deref());
    let external_absolute = position == Some("absolute") && !positioned_ancestor_inside;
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

pub(in crate::engine) struct AtomicInlineProbeInput<'a> {
    pub(in crate::engine) element: &'a sm::Element,
    pub(in crate::engine) style: &'a ComputedStyle,
    pub(in crate::engine) inherited: &'a ComputedStyle,
    pub(in crate::engine) env: LayoutEnvironment,
    pub(in crate::engine) display: &'a str,
}

pub(in crate::engine) fn inline_atomic_subtree_probe(
    input: AtomicInlineProbeInput<'_>,
    width_basis: Option<f64>,
    fallback_width: Option<f64>,
    outer_height_basis: AtomicOuterHeightBasis,
    measurer: &mut dyn TextMeasurer,
) -> Result<(BoxNode, LayoutFacts, TransformStyles), LayoutError> {
    use sm::StyleProperty as P;
    let AtomicInlineProbeInput {
        element,
        style,
        inherited,
        env,
        display,
    } = input;
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let percent_base = width_basis.unwrap_or(env.width);
    let zoom = positive_zoom(env.zoom);
    let local_zoom = local_zoom_factor(&style.values).0;
    let inherited_zoom = positive_zoom(zoom / positive_zoom(local_zoom));
    let (horizontal_start, horizontal_end, _, _) =
        inline_box_extras_with_percent_basis(style, env, font_size, percent_base);
    let border_box = keyword(&style.values, P::BoxSizing) == Some("border-box");
    let fallback_length = |width: f64| {
        let width = if border_box {
            width + horizontal_start + horizontal_end
        } else {
            width
        };
        Some(sm::StyleValue::Length {
            value: unzoomed_used_length(width.max(0.0), zoom),
            unit: sm::LengthUnit::Px,
        })
    };
    let horizontal_extras = horizontal_start + horizontal_end;
    let horizontal_margins = inline_item_physical_margins(style, env, font_size)
        .map(|(left, right, _, _)| left + right)
        .unwrap_or(0.0);
    // Intrinsic probes report the root border box. CSS Sizing 3 §2.3 sizes
    // fit-content as a content-box size, while the available stretch fit already
    // excludes the atomic box's margins, border and padding.
    let content_width_length = |content_width: f64| {
        let width = if border_box {
            content_width + horizontal_extras
        } else {
            content_width
        };
        Some(sm::StyleValue::Length {
            value: unzoomed_used_length(width.max(0.0), zoom),
            unit: sm::LengthUnit::Px,
        })
    };
    let fit_width = || {
        Some(sm::StyleValue::Keyword {
            value: "fit".to_owned(),
        })
    };
    let input = LayoutInput {
        component: "inline-subtree".to_owned(),
        width: env.width,
        height: env.height,
        root_font_size: Some(env.root_font_size),
        font_scale: Some(env.font_scale),
        zoom: Some(inherited_zoom),
        color_scheme: Some(if env.dark { "dark" } else { "light" }.to_owned()),
    };
    // A percentage vertical size of the atomic root depends on the outer block
    // containing block, not on the viewport-height input of this independent probe.
    // A proven indefinite containing block makes the percentage auto (CSS2 §10.5);
    // a definite flex/grid or specified basis supplies the percentage basis. Only
    // a genuinely unproven basis keeps explicit unresolved evidence.
    let mut vertical_size_reasons = Vec::new();
    let mut vertical_size_overrides = Vec::new();
    for property in [P::Height, P::MinHeight, P::MaxHeight] {
        let typed_value = style
            .values
            .get(&property)
            .filter(|value| length_contains_percentage(value));
        let expression = pending_percentage_length_expression(style, property);
        if typed_value.is_none() && expression.is_none() {
            continue;
        }
        let resolved = match outer_height_basis {
            AtomicOuterHeightBasis::Definite(basis) => {
                if let Some(value) = typed_value {
                    value_length_px(value, env, font_size, basis)
                } else if let Some(expression) = expression {
                    // Element-relative font metrics are not established for this
                    // standalone probe. Percent, viewport, px, rem/em and other
                    // metrics-independent terms still resolve exactly.
                    let mut calc_env = env;
                    calc_env.font = FontUnitMetrics::default();
                    length_expression_px(expression, calc_env, font_size, Some(basis), None)
                } else {
                    None
                }
                .filter(|px| px.is_finite())
            }
            AtomicOuterHeightBasis::Auto | AtomicOuterHeightBasis::Unproven => None,
        };
        if let Some(px) = resolved {
            vertical_size_overrides.push((
                property,
                sm::StyleValue::Length {
                    value: unzoomed_used_length(px.max(0.0), zoom),
                    unit: sm::LengthUnit::Px,
                },
            ));
            continue;
        }
        if typed_value.is_none()
            && expression.is_some()
            && matches!(outer_height_basis, AtomicOuterHeightBasis::Definite(_))
        {
            // The basis is proven, but another calc term is not. The unresolved
            // declaration already carries that evidence and never reaches the
            // viewport-backed solver, so do not replace it with a misleading
            // basis error.
            continue;
        }
        let indefinite_value = match property {
            P::Height => sm::StyleValue::Keyword {
                value: "auto".to_owned(),
            },
            // CSS2 §10.7: with an indefinite containing-block height a percentage
            // minimum behaves as its zero initial value and a percentage maximum
            // as `none`.
            P::MinHeight => sm::StyleValue::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            },
            _ => sm::StyleValue::Keyword {
                value: "none".to_owned(),
            },
        };
        vertical_size_overrides.push((property, indefinite_value));
        if outer_height_basis == AtomicOuterHeightBasis::Unproven {
            vertical_size_reasons.push(format!(
                "{}: atomic inline percentage height basis is not proven",
                container_property_name(property)
            ));
        } else if matches!(outer_height_basis, AtomicOuterHeightBasis::Definite(_)) {
            vertical_size_reasons.push(format!(
                "{}: atomic inline percentage height term is not proven",
                container_property_name(property)
            ));
        }
    }
    let pass = |width_override: Option<sm::StyleValue>,
                width_space: RootWidthSpace,
                measurer: &mut dyn TextMeasurer| {
        let mut overrides = vertical_size_overrides.clone();
        if let Some(width) = width_override {
            overrides.push((P::Width, width));
        }
        let model = inline_subtree_model(element.clone(), overrides);
        inline_subtree_layout_pass(
            &model,
            &input,
            units::Outer::of(inherited, env),
            width_space,
            width_basis,
            measurer,
        )
    };
    let auto_width = !style.unresolved_values.contains_key(&P::Width)
        && match style.values.get(&P::Width) {
            None => true,
            Some(sm::StyleValue::Keyword { value }) => value == "auto",
            Some(_) => false,
        };
    let mut intrinsic_width_unproven = false;
    let width_override = if auto_width {
        let max_probe = pass(None, RootWidthSpace::MaxContent, measurer).ok();
        let min_probe = pass(None, RootWidthSpace::MinContent, measurer).ok();
        let intrinsic = max_probe.and_then(|max| {
            min_probe.and_then(|min| {
                let preferred = (max.tree.root.width - horizontal_extras).max(0.0);
                let preferred_minimum = (min.tree.root.width - horizontal_extras).max(0.0);
                (preferred.is_finite() && preferred_minimum.is_finite())
                    .then_some((preferred_minimum.min(preferred), preferred))
            })
        });
        if let Some((preferred_minimum, preferred)) = intrinsic {
            // CSS 2.1 §10.3.9 and CSS Sizing 3 §2.3 shrink-to-fit:
            // min(max(preferred minimum, available), preferred), with all three
            // values in the content box. This first pass uses the inline formatter's
            // current containing width; the final line pass validates that basis.
            let available =
                (width_basis.unwrap_or(env.width) - horizontal_margins - horizontal_extras)
                    .max(0.0);
            let content_width = preferred.min(preferred_minimum.max(available));
            content_width_length(content_width)
        } else {
            intrinsic_width_unproven = true;
            match (display, fallback_width) {
                ("inline-block", Some(width)) => fallback_length(width),
                _ => fit_width(),
            }
        }
    } else {
        None
    };
    let Layout {
        tree,
        mut facts,
        transforms,
    } = pass(width_override, RootWidthSpace::Definite, measurer)?;
    let mut root = tree.root;
    if intrinsic_width_unproven {
        push_unresolved_once(
            &mut root.unresolved,
            "width: atomic inline intrinsic size is not proven",
        );
    }
    for reason in vertical_size_reasons {
        if !root.unresolved.contains(&reason) {
            root.unresolved.push(reason);
        }
    }
    // An out-of-flow descendant whose containing block is outside this independent
    // subtree cannot be placed from the subtree alone. Keep its box unknown rather than
    // translating viewport/outer-ancestor coordinates as if they were local to the
    // atomic box. Descendants contained by a positioned box inside the subtree remain
    // proven by that nested layout.
    let root_positioned = keyword(&style.values, P::Position).is_some_and(|p| p != "static");
    mark_atomic_external_positioned_unknown(&mut root, &facts, root_positioned);
    // The nested root is the same source element as the outer atomic inline item. The
    // outer item fact carries its inline participation; descendant facts carry the
    // formatting context inside the independent atomic box.
    facts.remove(&element.id);
    Ok((root, facts, transforms))
}
