//! Root font size, scrollbars and layout effects that can change a container's content width.

use super::size::{container_horizontal_side_decision, container_side_decision};
use crate::cascade::animation_override::{animation_override_evidence, css_animation_may_override};
use crate::cascade::decide_simple::decide_simple;
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{AnimationLookup, AnimationOverrideEvidence, Decision};
use crate::cascade::inherit::font_state::FontSizeState;
use crate::cascade::rule_lookup::singleton_cached;
use crate::cascade::unmodeled::{
    author_css_properties, is_layout_applied_css_property, unmodeled_candidate_rule_ids,
};
use crate::options::Viewport;
use dui_core::source_model as sm;

/// The root element's font-relative size as compile-time evidence: a proven absolute
/// winner or, when nothing declares it, the browser initial value carried by the viewport.
/// Chromium resolves `rem` from the unclamped specified size, not from the value raised
/// by minimum-font settings and exposed through `getComputedStyle`.
pub(super) fn proven_root_font_size(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<f64> {
    let clamped = |value: f64, absolutely_sized: bool| {
        FontSizeState::new(value, absolutely_sized, tree.font_minimums).map(|state| state.specified)
    };
    let fallback = viewport.and_then(|viewport| clamped(viewport.initial_font_size, false));
    let root = tree
        .elements
        .iter()
        .position(|element| element.parent.is_none())?;
    let record = tree.element(root);
    if record.inline_style_possible
        || record.attrs_open
        || css_animation_may_override(
            table,
            tree,
            root,
            viewport,
            color_scheme,
            false,
            "font-size",
        )
    {
        return None;
    }
    match container_side_decision(table, tree, root, "font-size", viewport, color_scheme) {
        Decision::Absent => fallback,
        Decision::Winner {
            value:
                sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                },
            ..
        } => clamped(value, true),
        _ => None,
    }
}

fn container_overflow_keyword(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    css_property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<String> {
    match container_horizontal_side_decision(
        table,
        tree,
        container,
        css_property,
        viewport,
        color_scheme,
    ) {
        Decision::Absent => Some("visible".to_owned()),
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => {
            let value = value.to_ascii_lowercase();
            matches!(
                value.as_str(),
                "visible" | "hidden" | "clip" | "scroll" | "auto" | "overlay"
            )
            .then_some(value)
        }
        _ => None,
    }
}

/// Whether a classic scrollbar gutter can consume inline space in the container. Overflow
/// uses the computed-value pair conversion from CSS Overflow 3 §3.1: a scrollable value in
/// either axis turns `visible`/`clip` in the other into `auto`/`hidden`. In a horizontal
/// writing mode the inline-edge gutter is controlled by `overflow-y` (the block axis) and
/// `scrollbar-gutter` (§5.1/§5.2). Overlay scrollbars consume no space, but their use is
/// UA-defined; any state that permits a classic gutter is outside the compile-time proof.
pub(super) fn container_scrollbar_may_consume_inline_space(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    if tree
        .scrollbar
        .as_ref()
        .is_some_and(|environment| environment.kind == sm::ScrollbarType::Overlay)
    {
        return false;
    }
    if let Decision::Winner {
        value: sm::StyleValue::Keyword { value },
        ..
    } = container_horizontal_side_decision(
        table,
        tree,
        container,
        "scrollbar-width",
        viewport,
        color_scheme,
    ) && value.eq_ignore_ascii_case("none")
    {
        return false;
    }
    let mut axes = Vec::new();
    for property in ["overflow-x", "overflow-y"] {
        let Some(value) =
            container_overflow_keyword(table, tree, container, property, viewport, color_scheme)
        else {
            return true;
        };
        axes.push(if value == "overlay" {
            "auto".to_owned()
        } else {
            value
        });
    }
    let specified_scrollable = axes
        .iter()
        .map(|value| !matches!(value.as_str(), "visible" | "clip"))
        .collect::<Vec<_>>();
    let mut computed = axes.clone();
    for axis in 0..2 {
        let other = 1 - axis;
        if specified_scrollable[other] {
            if axes[axis] == "visible" {
                computed[axis] = "auto".to_owned();
            } else if axes[axis] == "clip" {
                computed[axis] = "hidden".to_owned();
            }
        }
    }
    let block = computed[1].as_str();
    if matches!(block, "auto" | "scroll") {
        return true;
    }
    let gutter = match container_horizontal_side_decision(
        table,
        tree,
        container,
        "scrollbar-gutter",
        viewport,
        color_scheme,
    ) {
        Decision::Absent => "auto".to_owned(),
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => value.to_ascii_lowercase(),
        _ => return true,
    };
    if matches!(gutter.as_str(), "auto" | "initial" | "unset") {
        return false;
    }
    if gutter == "stable" {
        return matches!(block, "hidden" | "auto" | "scroll");
    }
    // `both-edges`, inherited or reverting values, and unrepresented keyword lists cannot
    // prove the absence of a classic gutter here.
    true
}

pub(super) fn container_compile_animation_uncertain(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    [
        "all",
        "width",
        "inline-size",
        "size",
        "min-width",
        "min-inline-size",
        "min-size",
        "max-width",
        "max-inline-size",
        "max-size",
        "box-sizing",
        "padding",
        "padding-left",
        "padding-right",
        "padding-inline",
        "padding-inline-start",
        "padding-inline-end",
        "border",
        "border-width",
        "border-style",
        "border-left",
        "border-right",
        "border-left-width",
        "border-right-width",
        "border-left-style",
        "border-right-style",
        "border-inline",
        "border-inline-width",
        "border-inline-style",
        "flex",
        "flex-shrink",
        "flex-grow",
        "flex-basis",
        "overflow",
        "overflow-x",
        "overflow-y",
        "overflow-inline",
        "overflow-block",
        "scrollbar-gutter",
        "scrollbar-width",
        "display",
        "container",
        "container-type",
        "container-name",
        "writing-mode",
        "direction",
    ]
    .into_iter()
    .any(|property| {
        css_animation_may_override(
            table,
            tree,
            container,
            viewport,
            color_scheme,
            false,
            property,
        )
    })
}

fn animation_control_css_property(css_property: &str) -> bool {
    let unprefixed = css_property
        .strip_prefix("-webkit-")
        .unwrap_or(css_property);
    unprefixed == "animation" || unprefixed.starts_with("animation-")
}

/// Keyframes can write properties the model does not understand even when the ordinary
/// winner is fully modeled. Those writes are outside the compile-time proof; custom
/// properties are excluded here because every substitution consumer applies its own
/// animated-custom-property guard.
pub(super) fn container_unmodeled_animation_layout_uncertain(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    match animation_override_evidence(
        table,
        tree,
        container,
        viewport,
        color_scheme,
        AnimationLookup::Property {
            settled_execution: false,
        },
    )
    .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties.iter().any(|property| {
            !property.starts_with("--")
                && !is_layout_applied_css_property(property)
                && dui_css::property_effects::classify(property).affects_layout
        }),
    }
}

/// Compile-time width proof cannot inspect the rendering effect of an unmodeled winner.
/// Evaluate the same author-cascade subset that later materializes `unmodeledStyle`; any
/// winner or unresolved candidate whose property can affect layout invalidates the proof.
pub(super) fn container_unmodeled_layout_uncertain(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    author_css_properties(table, is_layout_applied_css_property)
        .into_iter()
        .filter(|css_property| {
            // Scrollbar and logical-overflow effects are already part of the explicit
            // content-box proof below. Counting them here as opaque unmodeled evidence
            // would double-handle the same spec facts and erase the proven cases.
            !matches!(
                css_property.as_str(),
                "overflow-x"
                    | "overflow-y"
                    | "overflow-inline"
                    | "overflow-block"
                    | "scrollbar-gutter"
                    | "scrollbar-width"
            ) && !animation_control_css_property(css_property)
                && dui_css::property_effects::classify(css_property).affects_layout
        })
        .any(|css_property| {
            let rule_ids = unmodeled_candidate_rule_ids(table, tree.table_identity, &css_property);
            if rule_ids.is_empty() {
                return false;
            }
            let properties = singleton_cached(&css_property);
            !matches!(
                decide_simple(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: container,
                        viewport,
                        color_scheme
                    },
                    &rule_ids,
                    &properties,
                    None,
                    None,
                    Some(rule_ids.identity)
                ),
                Decision::Absent
            )
        })
}
