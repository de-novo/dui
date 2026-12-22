//! `currentcolor` in colours, borders, outlines and shadows.

use super::animation_override::{animation_uncertainty_decision, css_animation_may_override};
use super::css_wide::css_initial_value;
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, singleton};
use super::substitution::resolve_custom_properties;
use super::system_color::{system_color_value, used_color_scheme};
use crate::cascade::inherit::user_agent::user_agent_inherited_uncertainty;
use crate::cascade::settled_animation;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;

fn current_color_value(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<sm::StyleValue> {
    // `currentcolor` uses the element's computed color. Walk the local cascade one
    // element at a time so an author `color` declaration on a link (including explicit
    // `inherit`) is honored while an unmodeled UA link color still keeps the value
    // unknown instead of silently inheriting through the link.
    let mut at = Some(element);
    while let Some(index) = at {
        let rule_ids = exact_rule_ids(table, tree.table_identity, "color");
        let set = sm::BuiltCssCandidateSet {
            id: "current-color-candidates".into(),
            rule_ids: rule_ids.iter().cloned().collect(),
        };
        let decision = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element: index,
                viewport,
                color_scheme,
            },
            &set.rule_ids,
            &singleton("color"),
            None,
            None,
            None,
        );
        let ctx = ElementCascadeCtx {
            table,
            tree,
            element: index,
            viewport,
            color_scheme,
        };
        let decision =
            resolve_custom_properties(decision, sm::StyleProperty::Color, &singleton("color"), ctx);
        // An animated `color` is the color `currentcolor` uses: its settled keyframe value
        // when proven, otherwise unknown (CSS Color 4 §4.2 uses the computed value).
        let animated = (matches!(decision, Decision::Winner { .. })
            || (matches!(decision, Decision::Absent)
                && settled_animation::keyframes_may_set(table, "color")))
            && css_animation_may_override(
                table,
                tree,
                index,
                viewport,
                color_scheme,
                tree.execution_quiet_ms.is_some(),
                "color",
            );
        let decision = settled_animation::settle_decision(
            ctx,
            sm::StyleProperty::Color,
            "color",
            decision,
            animated,
            animation_uncertainty_decision,
        );
        match decision {
            Decision::Winner { value, .. } => match value {
                // CSS Color 4 §4.2: `currentcolor` on the color property itself is
                // treated as `inherit`, so it climbs the same way.
                sm::StyleValue::Keyword { ref value }
                    if value.eq_ignore_ascii_case("inherit")
                        || value.eq_ignore_ascii_case("unset")
                        || value.eq_ignore_ascii_case("currentcolor") =>
                {
                    at = tree.element(index).parent;
                    continue;
                }
                sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("initial") => {
                    return css_initial_value("color", "initial")
                        .ok()
                        .filter(|value| accepts_style_value(sm::StyleProperty::Color, value));
                }
                // A system color keyword resolves through the measured UA profile
                // before the generic acceptance check sees it.
                sm::StyleValue::Keyword { ref value }
                    if let Some(scheme) = used_color_scheme(ElementCascadeCtx {
                        table,
                        tree,
                        element: index,
                        viewport,
                        color_scheme,
                    }) && let Some(color) = system_color_value(value, Some(scheme)) =>
                {
                    return Some(color)
                        .filter(|color| accepts_style_value(sm::StyleProperty::Color, color));
                }
                value if accepts_style_value(sm::StyleProperty::Color, &value) => {
                    return Some(value);
                }
                _ => return None,
            },
            Decision::Absent => {
                let record = tree.element(index);
                let tag_lower = record.tag.to_ascii_lowercase();
                if (tag_lower == "a" && record.attrs.contains_key("href"))
                    || (tag_lower != "a"
                        && user_agent_inherited_uncertainty(&tag_lower, sm::StyleProperty::Color))
                {
                    return None;
                }
                at = record.parent;
            }
            Decision::Unresolved { .. } => return None,
        }
    }
    // CSS Color 4 §6.1: the initial color is `CanvasText` in the scheme of the root.
    let root = tree
        .by_id
        .values()
        .copied()
        .find(|index| tree.element(*index).tag == "html");
    let scheme = match root {
        Some(element) => used_color_scheme(ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        }),
        None => color_scheme,
    };
    system_color_value("canvastext", scheme)
}

/// CSS Basic User Interface 4 §4.4: `outline-color: auto` computes to currentColor, and
/// Chrome draws the ring of `outline-style: auto` with it too. The style decision is
/// independent evidence on the same element; only a proven style (including the initial
/// `none` when no declaration competes) proves the branch. Every other outcome keeps the
/// precise unresolved auto value.
pub(super) fn resolve_outline_color_auto(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let is_auto = matches!(
        &decision,
        Decision::Winner {
            value: sm::StyleValue::Unresolved { text, reason, .. },
            ..
        } if text.trim().eq_ignore_ascii_case("auto") && reason.starts_with("outline-color auto")
    );
    if !is_auto {
        return decision;
    }
    let css_property = "outline-style";
    let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
    let style_decision = if rule_ids.is_empty() {
        Decision::Absent
    } else {
        let properties = singleton(css_property);
        let decided = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            &rule_ids,
            &properties,
            None,
            None,
            Some(rule_ids.identity),
        );
        resolve_custom_properties(
            decided,
            sm::StyleProperty::OutlineStyle,
            &properties,
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
        )
    };
    let proven_style = match &style_decision {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => matches!(
            value.to_ascii_lowercase().as_str(),
            // Chrome draws the ring of `auto` in the color of the text too.
            "auto"
                | "none"
                | "dotted"
                | "dashed"
                | "solid"
                | "double"
                | "groove"
                | "ridge"
                | "inset"
                | "outset"
        ),
        // No competing outline-style declaration leaves the initial `none`.
        Decision::Absent => true,
        _ => false,
    };
    if !proven_style {
        return decision;
    }
    let Decision::Winner {
        from,
        rule_id,
        declaration_css_property,
        ..
    } = decision
    else {
        return decision;
    };
    match current_color_value(table, tree, element, viewport, color_scheme) {
        Some(color) => Decision::Winner {
            value: color,
            from,
            rule_id,
            declaration_css_property,
        },
        None => {
            let reason = "outline-color auto computes to currentcolor, which depends on an unproven user-agent or inherited color".to_owned();
            Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: None,
            }
        }
    }
}

/// Whether a border side is a three-dimensional line outside a table. Browsers shade such a
/// line from a light gray when its color is `currentcolor` (measured in Chrome).
fn bevelled_side(property: sm::StyleProperty, ctx: ElementCascadeCtx<'_>) -> bool {
    use sm::StyleProperty as P;
    let css_property = match property {
        P::BorderColor | P::BorderTopColor => "border-top-style",
        P::BorderRightColor => "border-right-style",
        P::BorderBottomColor => "border-bottom-style",
        P::BorderLeftColor => "border-left-style",
        _ => return false,
    };
    if matches!(
        ctx.tree.element(ctx.element).tag.as_str(),
        "table" | "td" | "th"
    ) {
        return false;
    }
    let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, css_property);
    let decided = decide_simple(
        ctx,
        &rule_ids,
        &singleton(css_property),
        None,
        None,
        Some(rule_ids.identity),
    );
    matches!(
        decided,
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if matches!(value.as_str(), "groove" | "ridge" | "inset" | "outset")
    )
}

pub(super) fn resolve_current_color(
    decision: Decision,
    property: sm::StyleProperty,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    use sm::StyleProperty as P;
    // CSS Color 4 §4.2: currentcolor computes to the value of the color property on
    // the same element, for every property whose grammar accepts it. The union model
    // holds bare keywords for the color-typed scalar properties; colors nested inside
    // composite values (gradient stops, fill layers) never reach this point as bare
    // keywords and stay unresolved instead of being guessed.
    if !matches!(
        property,
        P::Color
            | P::Background
            | P::BorderColor
            | P::BorderTopColor
            | P::BorderRightColor
            | P::BorderBottomColor
            | P::BorderLeftColor
            | P::DotColor
            | P::ShadowColor
            | P::TextDecorationColor
    ) {
        return decision;
    }
    match decision {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } => {
            if matches!(&value, sm::StyleValue::Keyword { value: keyword } if keyword.eq_ignore_ascii_case("currentcolor"))
            {
                // On the color property itself currentcolor is treated as inherit, so
                // the walk starts at the parent instead of the element.
                let start = if property == P::Color {
                    tree.element(element).parent
                } else {
                    Some(element)
                };
                let color = if bevelled_side(
                    property,
                    ElementCascadeCtx {
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                    },
                ) {
                    Some(sm::StyleValue::Color {
                        value: "#eeeeee".into(),
                        css: None,
                    })
                } else {
                    start.and_then(|start| {
                        current_color_value(table, tree, start, viewport, color_scheme)
                    })
                };
                if let Some(color) = color {
                    Decision::Winner {
                        value: color,
                        from,
                        rule_id,
                        declaration_css_property,
                    }
                } else {
                    let reason =
                        "currentcolor depends on an unproven user-agent or inherited color"
                            .to_owned();
                    Decision::Unresolved {
                        reason: reason.clone(),
                        reasons: vec![reason],
                        winner_from: None,
                    }
                }
            } else {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                }
            }
        }
        decision => decision,
    }
}
