//! Mask layers out of separately cascaded mask longhands (CSS Masking 1 §7).
//!
//! `mask-image` decides how many layers exist. Every other mask longhand cascades on its
//! own and then applies across those layers, the way the background longhands apply to the
//! background image list. The `mask` shorthand already reached the rule table as its eight
//! longhands, so each competes with separately declared longhands in one cascade.

use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Decision;
use super::longhand::{cached_part_decision, decide_longhand, decide_position_axis};
use super::user_agent::{winner_is_important, winner_is_user_agent_important};
use super::value_text::style_value_css_text;
use dui_core::source_model as sm;
use dui_css::mask::Geometry;

fn longhand_decision(css_property: &str, ctx: ElementCascadeCtx<'_>) -> Decision {
    cached_part_decision(ctx, css_property, |rule_ids| {
        if dui_css::mask::POSITION_AXES.contains(&css_property) {
            return decide_position_axis(
                ctx,
                rule_ids,
                sm::StyleProperty::MaskLayers,
                css_property,
                "mask-position",
            );
        }
        decide_longhand(ctx, rule_ids, sm::StyleProperty::MaskLayers, css_property)
    })
}

/// Both coordinates can be overwritten even when the losing pair would need
/// an inherited value or unsupported math. In that case never read the pair.
fn replaced_pair(
    ctx: ElementCascadeCtx<'_>,
    inline: Option<(&dui_css::mask::MaskInput<'_>, bool)>,
) -> bool {
    dui_css::mask::POSITION_AXES.into_iter().all(|axis| {
        let decision = longhand_decision(axis, ctx);
        if let Some((input, important)) = inline
            && !sheet_wins(&decision, important, ctx.table, ctx.tree)
        {
            if input.declared(axis).is_some() {
                return !sheet_wins(&longhand_decision("mask-position", ctx), important, ctx.table, ctx.tree);
            }
            if input.declared("mask-position").is_some() {
                return false;
            }
        }
        matches!(decision, Decision::Winner { declaration_css_property, .. } if declaration_css_property == axis)
    })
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
pub(super) fn compose_decision(decision: Decision, ctx: ElementCascadeCtx<'_>) -> Decision {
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
        if geometry == Geometry::Position && replaced_pair(ctx, None) {
            continue;
        }
        let applied = match longhand_decision(css_property, ctx) {
            // The whole position was already applied. Only a winning axis replaces it.
            Decision::Winner {
                declaration_css_property,
                ..
            } if dui_css::mask::POSITION_AXES.contains(&css_property)
                && declaration_css_property != css_property =>
            {
                continue;
            }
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
pub(super) fn sheet_wins_a_longhand(important: bool, ctx: ElementCascadeCtx<'_>) -> bool {
    dui_css::mask::inputs().any(|css_property| {
        let decision = longhand_decision(css_property, ctx);
        sheet_wins(&decision, important, ctx.table, ctx.tree)
    })
}

/// The inline mask longhands `text` (as `MaskInput::css_text` writes them), of importance
/// `important`, over the stylesheet's: each longhand comes from whichever wins it.
pub(super) fn compose_inline(
    text: &str,
    important: bool,
    ctx: ElementCascadeCtx<'_>,
) -> sm::StyleValue {
    let input = dui_css::mask::MaskInput::parse(text);
    let unresolved = |text: String, reason: String| sm::StyleValue::Unresolved {
        text,
        reason,
        refinement: None,
    };
    let decided = |css_property: &str| {
        let decision = longhand_decision(css_property, ctx);
        // Even without an axis rule, a sheet's important pair beats an inline axis.
        if matches!(decision, Decision::Absent)
            && dui_css::mask::POSITION_AXES.contains(&css_property)
        {
            return longhand_decision("mask-position", ctx);
        }
        decision
    };
    // An inline longhand counts only where the stylesheet does not win it.
    let declared = |css_property: &str| {
        input
            .declared(css_property)
            .filter(|_| !sheet_wins(&decided(css_property), important, ctx.table, ctx.tree))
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
        if geometry == Geometry::Position && replaced_pair(ctx, Some((&input, important))) {
            continue;
        }
        let sheet = decided(css_property);
        let axis = dui_css::mask::POSITION_AXES.contains(&css_property);
        let inline_wins = !sheet_wins(&sheet, important, ctx.table, ctx.tree);
        let applied = match input.declared(css_property).filter(|_| inline_wins) {
            Some(raw) => geometry.apply(&mut layers, raw),
            None if axis && inline_wins && input.declared("mask-position").is_some() => continue,
            None => match sheet {
                Decision::Winner {
                    declaration_css_property,
                    ..
                } if axis && declaration_css_property != css_property => continue,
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
