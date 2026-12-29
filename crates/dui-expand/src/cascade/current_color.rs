//! `currentcolor` in colours, borders, outlines and shadows.

use super::animation_override::{animation_uncertainty_decision, css_animation_may_override};
use super::candidates::Candidates;
use super::css_wide::css_initial_value;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, singleton};
use super::system_color::{system_color_value, used_color_scheme};
use crate::cascade::inherit::user_agent::user_agent_inherited_uncertainty;
use crate::cascade::settled_animation;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;

/// `text` with `color` in place of every `currentcolor`, read as one color. `None` for a text
/// without that word, or one that is no color even then.
fn mixed_with(text: &str, color: &sm::StyleValue) -> Option<sm::StyleValue> {
    let sm::StyleValue::Color { value, css } = color else {
        return None;
    };
    let color = css.as_deref().unwrap_or(value);
    let lower = text.to_ascii_lowercase();
    let in_name = |byte: Option<&u8>| {
        byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    };
    let mut out = String::new();
    let mut from = 0;
    for (at, word) in lower.match_indices("currentcolor") {
        let end = at + word.len();
        let before = at.checked_sub(1).and_then(|at| lower.as_bytes().get(at));
        if in_name(before) || in_name(lower.as_bytes().get(end)) {
            continue;
        }
        out.push_str(&text[from..at]);
        out.push_str(color);
        from = end;
    }
    if from == 0 {
        return None;
    }
    out.push_str(&text[from..]);
    dui_css::value::color(&out)
}

/// The color of a function with `currentcolor` in it, such as `color-mix()` (CSS Color 5 §2),
/// where that word stands for the color of `start`.
fn mixed_color(
    value: &sm::StyleValue,
    start: Option<usize>,
    ctx: ElementCascadeCtx<'_>,
) -> Option<sm::StyleValue> {
    let sm::StyleValue::Unresolved { text, .. } = value else {
        return None;
    };
    if !text.to_ascii_lowercase().contains("currentcolor") {
        return None;
    }
    mixed_with(text, &color_of(start, ctx)?)
}

fn current_color_value(ctx: ElementCascadeCtx<'_>) -> Option<sm::StyleValue> {
    // `currentcolor` uses the element's computed color. Walk the local cascade one
    // element at a time so an author `color` declaration on a link (including explicit
    // `inherit`) is honored while an unmodeled UA link color still keeps the value
    // unknown instead of silently inheriting through the link.
    let mut at = Some(ctx.element);
    while let Some(index) = at {
        let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, "color");
        let set = sm::BuiltCssCandidateSet {
            id: "current-color-candidates".into(),
            rule_ids: rule_ids.iter().cloned().collect(),
        };
        let decision = ctx
            .at(index)
            .decide_simple(Candidates::listed(&set.rule_ids, &singleton("color")));
        let ctx = ctx.at(index);
        let decision =
            ctx.resolve_custom_properties(decision, sm::StyleProperty::Color, &singleton("color"));
        // An animated `color` is the color `currentcolor` uses: its settled keyframe value
        // when proven, otherwise unknown (CSS Color 4 §4.2 uses the computed value).
        let animated = (matches!(decision, Decision::Winner { .. })
            || (matches!(decision, Decision::Absent)
                && settled_animation::keyframes_may_set(
                    ctx.table,
                    ctx.tree.table_identity,
                    "color",
                )))
            && css_animation_may_override(
                ctx.at(index),
                ctx.tree.execution_quiet_ms.is_some(),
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
                    at = ctx.tree.element(index).parent;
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
                    if let Some(scheme) = used_color_scheme(ctx.at(index))
                        && let Some(color) = system_color_value(value, Some(scheme)) =>
                {
                    return Some(color)
                        .filter(|color| accepts_style_value(sm::StyleProperty::Color, color));
                }
                // A color that no rule could read is accepted too, but may be a mix.
                value
                    if let Some(mixed) =
                        mixed_color(&value, ctx.tree.element(index).parent, ctx) =>
                {
                    return Some(mixed);
                }
                value if accepts_style_value(sm::StyleProperty::Color, &value) => {
                    return Some(value);
                }
                _ => return None,
            },
            Decision::Absent => {
                let record = ctx.tree.element(index);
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
    initial_color(ctx)
}

/// The color of an element, or the initial one above the root.
fn color_of(element: Option<usize>, ctx: ElementCascadeCtx<'_>) -> Option<sm::StyleValue> {
    match element {
        Some(element) => current_color_value(ctx.at(element)),
        None => initial_color(ctx),
    }
}

/// CSS Color 4 §6.1: the initial color is `CanvasText` in the scheme of the root.
fn initial_color(ctx: ElementCascadeCtx<'_>) -> Option<sm::StyleValue> {
    let root = ctx
        .tree
        .by_id
        .values()
        .copied()
        .find(|index| ctx.tree.element(*index).tag == "html");
    let scheme = match root {
        Some(root) => used_color_scheme(ctx.at(root)),
        None => ctx.color_scheme,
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
    ctx: ElementCascadeCtx<'_>,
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
    let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, css_property);
    let style_decision = if rule_ids.is_empty() {
        Decision::Absent
    } else {
        let properties = singleton(css_property);
        let decided = ctx.decide_simple(Candidates::interned(&rule_ids, &properties));
        ctx.resolve_custom_properties(decided, sm::StyleProperty::OutlineStyle, &properties)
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
    match current_color_value(ctx) {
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
    let decided = ctx.decide_simple(Candidates::interned(&rule_ids, &singleton(css_property)));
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
    ctx: ElementCascadeCtx<'_>,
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
            | P::OutlineColor
            | P::ShadowColor
            | P::TextDecorationColor
    ) {
        return decision;
    }
    // On the color property itself currentcolor is treated as inherit, so the walk starts at
    // the parent instead of the element.
    let start = if property == P::Color {
        ctx.tree.element(ctx.element).parent
    } else {
        Some(ctx.element)
    };
    match decision {
        Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } => {
            if matches!(&value, sm::StyleValue::Keyword { value: keyword } if keyword.eq_ignore_ascii_case("currentcolor"))
            {
                let color = if bevelled_side(property, ctx) {
                    Some(sm::StyleValue::Color {
                        value: "#eeeeee".into(),
                        css: None,
                    })
                } else {
                    color_of(start, ctx)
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
                    value: mixed_color(&value, start, ctx).unwrap_or(value),
                    from,
                    rule_id,
                    declaration_css_property,
                }
            }
        }
        decision => decision,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_word_itself_stands_for_the_color() {
        let blue = sm::StyleValue::Color {
            value: "#0000ff".into(),
            css: None,
        };
        let mixed = |text: &str| match mixed_with(text, &blue)? {
            sm::StyleValue::Color { value, .. } => Some(value),
            _ => None,
        };
        let mix = "color-mix(in srgb, CurrentColor, currentcolor 50%)";
        assert_eq!(mixed(mix).as_deref(), Some("#0000ff"));
        for text in [
            "color-mix(in srgb, red, blue)",
            "color-mix(in srgb, x-currentcolor, red)",
            "color-mix(in srgb, currentcolors, red)",
        ] {
            assert_eq!(mixed(text), None, "{text}");
        }
    }
}
