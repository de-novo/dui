//! Replaces a declaration's `var()` references and reads the result with the property's grammar.

use super::calc::parse_calc_length_viewport;
use super::custom_properties::{Substitution, substitute_vars};
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::fill_geometry::FillGeometry;
use super::line_widths::{border_width_keyword_value, outline_width_keyword_value};
use super::shadow::{
    declaration_value_without_importance, parse_backdrop_blur_text, parse_box_shadow_text,
    typed_math_substitution,
};
use super::substituted_value::{
    css_token_stream_empty, decomposed_shorthand_value, invalid_substitution_value,
    normalize_font_family_list, parse_substituted_value,
};
use super::value_text::{css_wide_keyword_name, raw_text};
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::BTreeSet;

pub(super) fn resolve_custom_properties(
    decision: Decision,
    property: sm::StyleProperty,
    css_properties: &BTreeSet<String>,
    ctx: ElementCascadeCtx<'_>,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    let sm::StyleValue::Unresolved { text, reason, .. } = &value else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    if !text.to_ascii_lowercase().contains("var(") {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let pending_shorthand =
        reason == "CSS custom property substitution is required before shorthand decomposition";
    let mut active = BTreeSet::new();
    let substitution = substitute_vars(
        text,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &mut active,
        0,
    );
    match substitution {
        Substitution::Invalid => match (property == sm::StyleProperty::MaskLayers)
            .then(|| super::substitution::invalid_substitution(css_properties))
            .flatten()
        {
            Some(value) => Decision::Winner {
                value,
                from,
                rule_id,
                declaration_css_property,
            },
            None => Decision::Absent,
        },
        Substitution::Unknown => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
        Substitution::Value {
            text, exact_typed, ..
        } => {
            // `!important` is declaration metadata, not part of the declaration value
            // (CSS Cascading 5 §4.3). Extraction can retain it in opaque shorthand text;
            // remove a trailing flag before substitution-time parsing.
            let text = declaration_value_without_importance(&text).to_owned();
            if property == sm::StyleProperty::MaskLayers
                && let Some(value) = super::substitution::substituted(
                    &declaration_css_property,
                    &text,
                    css_properties,
                )
            {
                return Decision::Winner {
                    value,
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            // A layer-aligned longhand keeps its text: the fill layers apply it per layer,
            // and one substituted keyword such as `screen` is no fill layer value.
            if declaration_css_property == "background-size"
                || property == sm::StyleProperty::FillLayers
                    && FillGeometry::ALL
                        .iter()
                        .any(|geometry| geometry.css_property() == declaration_css_property)
            {
                return Decision::Winner {
                    value: sm::StyleValue::Unresolved {
                        text,
                        reason: "Cannot determine style value locally from built CSS".into(),
                        refinement: None,
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            if css_token_stream_empty(&text) {
                if let Some(value) = invalid_substitution_value(property) {
                    return Decision::Winner {
                        value,
                        from,
                        rule_id,
                        declaration_css_property,
                    };
                }
                return Decision::Winner {
                    value: sm::StyleValue::Unresolved {
                        text,
                        reason: "CSS custom property substitution makes the declaration invalid at computed-value time".into(),
                        refinement: None,
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            // A substituted reflection without the declared shape is invalid at
            // computed-value time and computes to the initial `none`.
            if property == sm::StyleProperty::Reflection && dui_css::reflection::invalid(&text) {
                return Decision::Winner {
                    value: sm::StyleValue::Keyword {
                        value: "none".into(),
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                };
            }
            let exact_typed =
                exact_typed.filter(|value| !matches!(value, sm::StyleValue::Unresolved { .. }));
            let typed = if pending_shorthand {
                Some(
                    decomposed_shorthand_value(
                        &declaration_css_property,
                        &text,
                        css_properties,
                        &from,
                        viewport,
                    )
                    .unwrap_or_else(|| sm::StyleValue::Unresolved {
                        text: text.clone(),
                        reason: "Cannot decompose CSS shorthand locally".into(),
                        refinement: None,
                    }),
                )
            } else if matches!(
                declaration_css_property.as_str(),
                "display"
                    | "zoom"
                    | "grid-auto-flow"
                    | "grid-auto-columns"
                    | "grid-auto-rows"
                    | "color"
                    | "background-color"
                    | "border-color"
                    | "border-top-color"
                    | "border-right-color"
                    | "border-bottom-color"
                    | "border-left-color"
                    | "border-image-slice"
                    | "border-image-width"
                    | "border-image-outset"
                    | "border-image-repeat"
            ) {
                // A custom property's scalar value must still match the consuming grammar.
                // A single length becomes a one-track implicit pattern, a bare identifier
                // can name a color without being one in other contexts, and display/zoom
                // preserve canonicalization and unsupported-value errors rather than
                // dropping the declaration.
                Some(dui_css::cascade::typed_value(
                    &declaration_css_property,
                    &text,
                ))
            } else {
                // A parse must fit the consuming grammar before it can win.
                // Scalar-shaped first parses of a compound value (such as a
                // border-spacing pair) fall through to the property-aware
                // parser instead of dropping the substituted declaration.
                let fits_property = |value: &sm::StyleValue| {
                    accepts_style_value(property, value)
                        || border_width_keyword_value(property, value)
                        || (matches!(
                            property,
                            sm::StyleProperty::DotRadius
                                | sm::StyleProperty::DotColor
                                | sm::StyleProperty::TileWidth
                                | sm::StyleProperty::TileHeight
                        ) && matches!(value, sm::StyleValue::FillLayers { .. }))
                };
                let mut first_unfit = None;
                let mut accepted = None;
                for candidate in [
                    exact_typed,
                    (property == sm::StyleProperty::FontFamily)
                        .then(|| normalize_font_family_list(&text))
                        .flatten()
                        .map(|value| sm::StyleValue::Keyword { value }),
                    parse_calc_length_viewport(&text, viewport),
                    typed_math_substitution(&declaration_css_property, &text).and_then(Result::ok),
                    dui_css::declaration(&declaration_css_property, &text)
                        .map(|(_, value)| value)
                        .filter(|value| !matches!(value, sm::StyleValue::Unresolved { .. })),
                    parse_substituted_value(&text, viewport),
                    (property == sm::StyleProperty::BoxShadow)
                        .then(|| parse_box_shadow_text(&text))
                        .flatten(),
                    (property == sm::StyleProperty::BackdropBlur)
                        .then(|| parse_backdrop_blur_text(&text, viewport))
                        .flatten(),
                ]
                .into_iter()
                .flatten()
                {
                    if fits_property(&candidate) {
                        accepted = Some(candidate);
                        break;
                    }
                    if first_unfit.is_none() {
                        first_unfit = Some(candidate);
                    }
                }
                accepted.or(first_unfit)
            };
            if let Some(typed) = typed {
                let fill_scalar_context = matches!(
                    property,
                    sm::StyleProperty::DotRadius
                        | sm::StyleProperty::DotColor
                        | sm::StyleProperty::TileWidth
                        | sm::StyleProperty::TileHeight
                ) && matches!(typed, sm::StyleValue::FillLayers { .. });
                let display_or_zoom_passthrough = matches!(
                    property,
                    sm::StyleProperty::Display | sm::StyleProperty::Zoom
                ) && (css_wide_keyword_name(&typed).is_some()
                    || matches!(typed, sm::StyleValue::Unresolved { .. }));
                // A border-image or mask-box-image part is checked when it is written
                // into the source winner.
                let border_image_part = property == sm::StyleProperty::BorderImage
                    && css_properties
                        .iter()
                        .any(|name| super::property_names::is_part(name))
                    || property == sm::StyleProperty::MaskBorder
                        && css_properties.iter().any(|name| {
                            dui_css::mask_border::longhand(name)
                                && name != "-webkit-mask-box-image-source"
                        });
                if accepts_style_value(property, &typed)
                    || border_width_keyword_value(property, &typed)
                    || outline_width_keyword_value(property, &typed)
                    || fill_scalar_context
                    || display_or_zoom_passthrough
                    || border_image_part
                {
                    Decision::Winner {
                        value: typed,
                        from,
                        rule_id,
                        declaration_css_property,
                    }
                } else if matches!(
                    property,
                    sm::StyleProperty::Display | sm::StyleProperty::Zoom
                ) {
                    Decision::Winner {
                        value: sm::StyleValue::Unresolved {
                            text,
                            reason: format!(
                                "Unsupported {declaration_css_property} value after custom-property substitution"
                            ),
                            refinement: None,
                        },
                        from,
                        rule_id,
                        declaration_css_property,
                    }
                } else {
                    Decision::Absent
                }
            } else {
                let reason = typed_math_substitution(&declaration_css_property, &text)
                    .and_then(Result::err)
                    .unwrap_or_else(|| {
                        "CSS value after custom-property substitution requires unsupported evaluation"
                            .into()
                    });
                Decision::Winner {
                    value: sm::StyleValue::Unresolved {
                        text,
                        reason,
                        refinement: None,
                    },
                    from,
                    rule_id,
                    declaration_css_property,
                }
            }
        }
    }
}

/// The winning value text of a property on this element, with `var()` substituted. `None`
/// when nothing declares it.
pub(super) fn property_text(
    ctx: super::element_ctx::ElementCascadeCtx<'_>,
    property: &str,
) -> Result<Option<String>, String> {
    let rule_ids = super::rule_lookup::exact_rule_ids(ctx.table, ctx.tree.table_identity, property);
    if rule_ids.is_empty() {
        return Ok(None);
    }
    let decision = super::decide_simple::decide_simple(
        ctx,
        &rule_ids,
        &super::rule_lookup::singleton_cached(property),
        None,
        None,
        Some(rule_ids.identity),
    );
    let unproven = || format!("the {property} value is not proven");
    let value = match decision {
        super::evidence::Decision::Absent => return Ok(None),
        super::evidence::Decision::Unresolved { reason, .. } => return Err(reason),
        super::evidence::Decision::Winner { value, .. } => value,
    };
    let raw = raw_text(&value).ok_or_else(unproven)?;
    if super::custom_properties::find_var_call(raw).is_none() {
        return Ok(Some(raw.to_owned()));
    }
    match super::custom_properties::substitute_vars(raw, ctx, &mut BTreeSet::new(), 0) {
        super::custom_properties::Substitution::Value { text, .. } => Ok(Some(text)),
        super::custom_properties::Substitution::Invalid => Ok(Some("unset".to_owned())),
        super::custom_properties::Substitution::Unknown => Err(unproven()),
    }
}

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
