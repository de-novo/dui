//! Mask layers out of separately cascaded mask longhands (CSS Masking 1 §7).
//!
//! `mask-image` decides how many layers exist. Every other mask longhand cascades on its
//! own and then applies across those layers, the way the background longhands apply to the
//! background image list. The `mask` shorthand already reached the rule table as its eight
//! longhands, so each competes with separately declared longhands in one cascade.

use super::{
    Decision, ElementCascadeCtx, ElementTree, FILL_LONGHAND_DECISION_CACHE, Viewport,
    cascade_css_property_id, decide_simple, element_context_id, inferred_candidate_rule_ids,
    resolve_css_wide_keyword_before_mapping, resolve_custom_properties, singleton, sm,
    style_value_css_text, winner_is_important, winner_is_user_agent_important,
};
use dui_css::mask::Geometry;

/// The one mask longhand a decision is about.
fn target(css_properties: &std::collections::BTreeSet<String>) -> Option<&str> {
    if css_properties.contains("mask-image") {
        return Some("mask-image");
    }
    let mut names = css_properties.iter();
    let only = names.next()?;
    names.next().is_none().then_some(only.as_str())
}

/// A mask longhand after `var()` substitution. Geometry longhands keep their text, which
/// `compose_decision` reads once the layer count is known; a substituted `mask` shorthand
/// is split into its longhands first. `None` leaves the value to the general path.
pub(super) fn substituted(
    declaration_css_property: &str,
    text: &str,
    css_properties: &std::collections::BTreeSet<String>,
) -> Option<sm::StyleValue> {
    let target = target(css_properties)?;
    if !dui_css::mask::LONGHANDS.contains(&target) {
        return None;
    }
    let unresolved = |text: String, reason: &str| sm::StyleValue::Unresolved {
        text,
        reason: reason.to_owned(),
        refinement: None,
    };
    let longhand = if declaration_css_property == "mask" {
        let Some(longhands) = dui_css::mask::shorthand_longhands(text) else {
            return Some(unresolved(
                text.to_owned(),
                "the mask shorthand after custom-property substitution is outside the modeled grammar",
            ));
        };
        longhands
            .into_iter()
            .find(|(name, _)| *name == target)
            .map(|(_, value)| value)?
    } else if declaration_css_property == target {
        text.to_owned()
    } else {
        return None;
    };
    if target == "mask-image" {
        return Some(match dui_css::mask::parse_images(&longhand) {
            Some(layers) => sm::StyleValue::FillLayers { layers },
            None => unresolved(longhand, "mask-image value is outside the modeled grammar"),
        });
    }
    Some(unresolved(
        longhand,
        "mask geometry is applied once the mask layers are known",
    ))
}

/// A mask geometry longhand whose substitution failed computes to its initial value
/// (CSS Variables 1 §3.1). The image list keeps the general handling.
pub(super) fn invalid_substitution(
    css_properties: &std::collections::BTreeSet<String>,
) -> Option<sm::StyleValue> {
    let target = target(css_properties)?;
    (target != "mask-image" && dui_css::mask::LONGHANDS.contains(&target)).then(|| {
        sm::StyleValue::Keyword {
            value: "initial".to_owned(),
        }
    })
}

fn longhand_decision(
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, css_property);
    if rule_ids.is_empty() {
        return Decision::Absent;
    }
    let context = element_context_id(table, tree, element, viewport, color_scheme);
    // The CSS property is part of the key, so mask and background longhands never meet.
    let key = (
        tree.table_identity,
        context,
        cascade_css_property_id(css_property),
    );
    if let Some(cached) =
        FILL_LONGHAND_DECISION_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    let ctx = || ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    };
    let properties = singleton(css_property);
    let cache_key = Some(rule_ids.identity);
    let decision = decide_simple(ctx(), &rule_ids, &properties, None, None, cache_key);
    let decision =
        resolve_custom_properties(decision, sm::StyleProperty::MaskLayers, &properties, ctx());
    let decision = resolve_css_wide_keyword_before_mapping(
        decision,
        sm::StyleProperty::MaskLayers,
        css_property,
        &properties,
        None,
        &rule_ids,
        None,
        cache_key,
        table,
        tree,
        element,
        viewport,
        color_scheme,
        0,
    );
    FILL_LONGHAND_DECISION_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, decision.clone());
    });
    decision
}

/// Applies one cascaded longhand value to the layers. `None` means the value is outside
/// the modeled grammar.
fn apply(geometry: Geometry, layers: &mut [sm::FillLayer], value: &sm::StyleValue) -> Option<()> {
    match value {
        sm::StyleValue::FillLayers { layers: from } => {
            geometry.copy(layers, from);
            Some(())
        }
        sm::StyleValue::Unresolved { text, .. } => geometry.apply(layers, text),
        sm::StyleValue::Keyword { value: keyword }
            if matches!(
                keyword.to_ascii_lowercase().as_str(),
                "initial" | "unset" | "revert" | "revert-layer"
            ) =>
        {
            geometry.apply(layers, geometry.initial())
        }
        sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. } => {
            style_value_css_text(value).and_then(|text| geometry.apply(layers, &text))
        }
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Token { .. } => None,
    }
}

/// The winning image list with every mask longhand applied, or an unresolved value naming
/// the first longhand that cannot be decided or read.
pub(super) fn compose_decision(
    decision: Decision,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let Decision::Winner {
        value: sm::StyleValue::FillLayers { mut layers },
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let mut failure = None;
    for geometry in Geometry::ALL {
        if layers.is_empty() {
            break;
        }
        let css_property = geometry.css_property();
        let applied =
            match longhand_decision(css_property, table, tree, element, viewport, color_scheme) {
                Decision::Absent => Some(()),
                Decision::Unresolved { reason, .. } => {
                    failure = Some((format!("{css_property}: {reason}"), reason));
                    break;
                }
                Decision::Winner { value, .. } => apply(geometry, &mut layers, &value),
            };
        if applied.is_none() {
            let reason = format!("{css_property} requires unsupported mask-layer evaluation");
            failure = Some((format!("{css_property}: {reason}"), reason));
            break;
        }
    }
    let value = match failure {
        Some((text, reason)) => sm::StyleValue::Unresolved {
            text,
            reason,
            refinement: None,
        },
        None => sm::StyleValue::FillLayers { layers },
    };
    Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    }
}

/// An inline block that declares only some mask longhands, composed with the stylesheet
/// winners of the others (CSS Cascading 5 §6: each longhand cascades on its own).
/// Whether the stylesheet winner of a longhand beats an inline declaration of it whose
/// importance is `important`: an important rule beats a normal inline declaration, and a
/// user-agent important rule beats any (CSS Cascading 5 §6.1).
fn sheet_wins(
    decision: &Decision,
    important: bool,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
) -> bool {
    winner_is_important(table, tree.table_identity, decision)
        && (!important || winner_is_user_agent_important(table, tree.table_identity, decision))
}

/// Whether the stylesheet wins any mask longhand over an inline block of `important`.
pub(super) fn sheet_wins_a_longhand(
    important: bool,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    dui_css::mask::LONGHANDS.iter().any(|css_property| {
        let decision =
            longhand_decision(css_property, table, tree, element, viewport, color_scheme);
        sheet_wins(&decision, important, table, tree)
    })
}

/// The inline mask longhands `text` (as `MaskInput::css_text` writes them), of importance
/// `important`, over the stylesheet's: each longhand comes from whichever wins it.
pub(super) fn compose_inline(
    text: &str,
    important: bool,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> sm::StyleValue {
    let input = dui_css::mask::MaskInput::parse(text);
    let unresolved = |text: String, reason: String| sm::StyleValue::Unresolved {
        text,
        reason,
        refinement: None,
    };
    let decided = |css_property: &str| {
        longhand_decision(css_property, table, tree, element, viewport, color_scheme)
    };
    // An inline longhand counts only where the stylesheet does not win it.
    let declared = |css_property: &str| {
        input
            .declared(css_property)
            .filter(|_| !sheet_wins(&decided(css_property), important, table, tree))
    };
    let mut layers = match declared("mask-image") {
        Some(raw) => match dui_css::mask::parse_images(raw) {
            Some(layers) => layers,
            None => {
                return unresolved(
                    format!("mask-image: {raw}"),
                    "mask-image requires unsupported mask-layer evaluation".into(),
                );
            }
        },
        None => match decided("mask-image") {
            Decision::Absent => Vec::new(),
            Decision::Winner {
                value: sm::StyleValue::FillLayers { layers },
                ..
            } => layers,
            Decision::Winner { value, .. } => {
                return unresolved(
                    format!("mask-image: {value:?}"),
                    "the stylesheet mask-image is not a readable mask layer list".into(),
                );
            }
            Decision::Unresolved { reason, .. } => {
                return unresolved(format!("mask-image: {reason}"), reason);
            }
        },
    };
    for geometry in Geometry::ALL {
        if layers.is_empty() {
            break;
        }
        let css_property = geometry.css_property();
        let applied = match declared(css_property) {
            Some(raw) => geometry.apply(&mut layers, raw),
            None => match decided(css_property) {
                Decision::Absent => Some(()),
                Decision::Unresolved { reason, .. } => {
                    return unresolved(format!("{css_property}: {reason}"), reason);
                }
                Decision::Winner { value, .. } => apply(geometry, &mut layers, &value),
            },
        };
        if applied.is_none() {
            return unresolved(
                format!("{css_property}: {text}"),
                format!("{css_property} requires unsupported mask-layer evaluation"),
            );
        }
    }
    sm::StyleValue::FillLayers { layers }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_layers() -> Vec<sm::FillLayer> {
        dui_css::mask::parse_images("url(a.svg), url(b.svg)").expect("images")
    }

    #[test]
    fn typed_longhand_values_apply_through_their_css_text() {
        let mut layers = image_layers();
        let size = sm::StyleValue::Length {
            value: 12.0,
            unit: sm::LengthUnit::Px,
        };
        assert_eq!(apply(Geometry::Size, &mut layers, &size), Some(()));
        assert!(layers.iter().all(|layer| {
            layer.size
                == Some(sm::FillSize::Explicit {
                    width: Some(
                        sm::Length {
                            value: 12.0,
                            unit: sm::LengthUnit::Px,
                        }
                        .into(),
                    ),
                    height: None,
                })
        }));
        let mode = sm::StyleValue::Keyword {
            value: "luminance".into(),
        };
        assert_eq!(apply(Geometry::Mode, &mut layers, &mode), Some(()));
        assert!(
            layers
                .iter()
                .all(|layer| layer.mode == Some(sm::MaskMode::Luminance))
        );
        let reset = sm::StyleValue::Keyword {
            value: "initial".into(),
        };
        assert_eq!(apply(Geometry::Mode, &mut layers, &reset), Some(()));
        assert!(
            layers
                .iter()
                .all(|layer| layer.mode == Some(sm::MaskMode::MatchSource))
        );
        let color = sm::StyleValue::Color {
            value: "#ff0000".into(),
            css: None,
        };
        assert_eq!(apply(Geometry::Composite, &mut layers, &color), None);
    }
}
