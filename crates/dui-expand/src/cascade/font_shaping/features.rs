//! OpenType features composed from the `font-variant` longhands and `font-feature-settings`.

use super::states::{FontInputState, effective_style_declaration};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

pub(super) fn font_composition_fallback_source(
    element: &sm::Element,
    text: &str,
) -> sm::StyleSource {
    sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: text.into(),
        location: element.location.clone(),
    }
}

fn feature_input_problem(
    css_property: &str,
    reason: impl Into<String>,
    from: Option<sm::StyleSource>,
) -> (String, Option<sm::StyleSource>) {
    (
        format!(
            "{css_property} could not be composed into font features: {}",
            reason.into()
        ),
        from,
    )
}

fn insert_feature_settings(
    entries: &mut BTreeMap<String, u32>,
    primary_source: &mut Option<sm::StyleSource>,
    settings: &[sm::FontFeatureSetting],
    from: &sm::StyleSource,
) {
    if settings.is_empty() {
        return;
    }
    for setting in settings {
        entries.insert(setting.tag.clone(), setting.value);
    }
    *primary_source = Some(from.clone());
}

#[derive(Clone, Debug)]
pub(in crate::cascade) enum FontScalar<T> {
    Value(T, sm::StyleSource),
    /// The scalar's own declaration already records why it is unresolved. Composition
    /// only needs the fact: projections of an unproven scalar stay out of the union
    /// maps instead of doubling the degradation on every inheriting element.
    Unresolved,
}

/// Inherited scalar inputs of font shaping composition. The expand-time
/// inheritance pass materializes most inherited declarations, but layout's
/// `compute_style` still inherits through elements whose user-agent behavior is
/// unproven; this tracker reproduces exactly that inheritance for the four
/// scalars shaping composition consumes.
#[derive(Clone, Debug)]
pub(in crate::cascade) struct FontScalarInheritance {
    pub(in crate::cascade) weight: FontScalar<f64>,
    pub(super) font_size_px: FontScalar<f64>,
    pub(super) italic: FontScalar<bool>,
    pub(super) letter_spacing_nonzero: FontScalar<bool>,
}

/// Environment inputs condition evaluation threads through font-scalar resolution.
#[derive(Clone, Copy)]
pub(super) struct FontScalarEnv {
    pub(in crate::cascade) viewport: Option<Viewport>,
    pub(in crate::cascade) color_scheme: Option<sm::ColorScheme>,
}

fn update_font_scalar<T: Clone>(
    element: &sm::Element,
    property: sm::StyleProperty,
    inherited: &FontScalar<T>,
    initial: &FontScalar<T>,
    environment: FontScalarEnv,
    parse: impl Fn(&sm::StyleDeclaration) -> Result<T, String>,
) -> FontScalar<T> {
    let declaration = match effective_style_declaration(
        element,
        property,
        environment.viewport,
        environment.color_scheme,
    ) {
        Ok(Some(declaration)) => declaration,
        Ok(None) => return inherited.clone(),
        Err(_) => {
            return FontScalar::Unresolved;
        }
    };
    match &declaration.value {
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") =>
        {
            inherited.clone()
        }
        sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("initial") => {
            initial.clone()
        }
        sm::StyleValue::Keyword { value }
            if value.eq_ignore_ascii_case("revert")
                || value.eq_ignore_ascii_case("revert-layer") =>
        {
            FontScalar::Unresolved
        }
        sm::StyleValue::Unresolved { .. } => FontScalar::Unresolved,
        _ => match parse(declaration) {
            Ok(value) => FontScalar::Value(value, declaration.from.clone()),
            Err(_) => FontScalar::Unresolved,
        },
    }
}

pub(super) fn font_scalar_inheritance_update(
    element: &sm::Element,
    inherited: &FontScalarInheritance,
    initial: &FontScalarInheritance,
    environment: FontScalarEnv,
) -> FontScalarInheritance {
    FontScalarInheritance {
        weight: update_font_scalar(
            element,
            sm::StyleProperty::FontWeight,
            &inherited.weight,
            &initial.weight,
            environment,
            |declaration| match &declaration.value {
                sm::StyleValue::Number { value } if value.is_finite() => Ok(*value),
                sm::StyleValue::Keyword { value } if value == "normal" => Ok(400.0),
                sm::StyleValue::Keyword { value } if value == "bold" => Ok(700.0),
                _ => Err("its computed value is not a proven numeric weight".to_owned()),
            },
        ),
        font_size_px: update_font_scalar(
            element,
            sm::StyleProperty::FontSize,
            &inherited.font_size_px,
            &initial.font_size_px,
            environment,
            |declaration| {
                if let Some(evidence) = &declaration.font_size_evidence
                    && evidence.computed_px.is_finite()
                    && evidence.computed_px >= 0.0
                {
                    return Ok(evidence.computed_px);
                }
                match declaration.value {
                    sm::StyleValue::Length {
                        value,
                        unit: sm::LengthUnit::Px | sm::LengthUnit::Dp,
                    } if value.is_finite() && value >= 0.0 => Ok(value),
                    sm::StyleValue::Length {
                        value,
                        unit: sm::LengthUnit::Pt,
                    } if value.is_finite() && value >= 0.0 => Ok(value * 96.0 / 72.0),
                    _ => Err(
                        "the computed font size does not have proven CSS-pixel evidence".to_owned(),
                    ),
                }
            },
        ),
        italic: update_font_scalar(
            element,
            sm::StyleProperty::FontStyle,
            &inherited.italic,
            &initial.italic,
            environment,
            |declaration| match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "normal" => Ok(false),
                sm::StyleValue::Keyword { value } if value == "italic" => Ok(true),
                _ => Err(
                    "oblique angles are not represented in the current font-style model".to_owned(),
                ),
            },
        ),
        letter_spacing_nonzero: update_font_scalar(
            element,
            sm::StyleProperty::LetterSpacing,
            &inherited.letter_spacing_nonzero,
            &initial.letter_spacing_nonzero,
            environment,
            |declaration| match &declaration.value {
                sm::StyleValue::Keyword { value } if value == "normal" => Ok(false),
                sm::StyleValue::Length { value, .. } if value.is_finite() => Ok(*value != 0.0),
                _ => Err("its computed value is not a proven length or `normal`".to_owned()),
            },
        ),
    }
}

pub(super) fn compose_font_features(
    element: &sm::Element,
    states: &[BTreeMap<&'static str, FontInputState>],
    element_index: usize,
    scalars: &FontScalarInheritance,
) -> Option<(sm::StyleValue, sm::StyleSource)> {
    const ORDER: [&str; 8] = [
        "font-kerning",
        "font-variant-ligatures",
        "font-variant-position",
        "font-variant-caps",
        "font-variant-numeric",
        "font-variant-alternates",
        "font-variant-east-asian",
        "font-variant-emoji",
    ];
    let state = states.get(element_index)?;
    let mut entries = BTreeMap::<String, u32>::new();
    let mut primary_source: Option<sm::StyleSource> = None;
    let mut problem: Option<(String, Option<sm::StyleSource>)> = None;
    for css_property in ORDER {
        let Some(input) = state.get(css_property) else {
            continue;
        };
        let (value, from) = match input {
            FontInputState::Value { value, from } => (value, from),
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
                continue;
            }
        };
        match (css_property, value) {
            ("font-kerning", sm::StyleValue::Keyword { value }) if value == "auto" => {}
            ("font-kerning", sm::StyleValue::Keyword { value }) if value == "normal" => {
                insert_feature_settings(
                    &mut entries,
                    &mut primary_source,
                    &[sm::FontFeatureSetting {
                        tag: "kern".into(),
                        value: 1,
                    }],
                    from,
                );
            }
            ("font-kerning", sm::StyleValue::Keyword { value }) if value == "none" => {
                insert_feature_settings(
                    &mut entries,
                    &mut primary_source,
                    &[sm::FontFeatureSetting {
                        tag: "kern".into(),
                        value: 0,
                    }],
                    from,
                );
            }
            ("font-variant-emoji", sm::StyleValue::Keyword { value }) if value == "normal" => {}
            ("font-variant-emoji", sm::StyleValue::Keyword { value }) => {
                problem = Some(feature_input_problem(
                    css_property,
                    format!(
                        "`{value}` selects text or emoji presentation outside the OpenType feature model"
                    ),
                    Some(from.clone()),
                ));
            }
            (_, sm::StyleValue::Keyword { value }) if value == "normal" => {}
            (_, sm::StyleValue::FontFeatures { settings }) => {
                insert_feature_settings(&mut entries, &mut primary_source, settings, from);
            }
            _ => {
                problem = Some(feature_input_problem(
                    css_property,
                    "the input value is not a resolved feature map or `normal`",
                    Some(from.clone()),
                ));
            }
        }
    }

    // CSS Fonts 4 §7.2: letter-spacing is not normal disables every ligature
    // feature, at the high-level precedence step before font-variant-alternates.
    match &scalars.letter_spacing_nonzero {
        FontScalar::Value(true, from) => {
            insert_feature_settings(
                &mut entries,
                &mut primary_source,
                &[
                    sm::FontFeatureSetting {
                        tag: "liga".into(),
                        value: 0,
                    },
                    sm::FontFeatureSetting {
                        tag: "clig".into(),
                        value: 0,
                    },
                    sm::FontFeatureSetting {
                        tag: "dlig".into(),
                        value: 0,
                    },
                    sm::FontFeatureSetting {
                        tag: "hlig".into(),
                        value: 0,
                    },
                ],
                from,
            );
        }
        FontScalar::Value(false, _) => {}
        // Ligature disabling is a projection of the letter-spacing scalar. When the
        // scalar is unresolved its own letterSpacing declaration already degrades
        // measurement; no separate union error is fabricated.
        FontScalar::Unresolved => {}
    }

    // CSS Fonts 4 §7.2 gives low-level font-feature-settings precedence over
    // every high-level and letter-spacing feature input. Apply it last in the
    // tag-keyed map.
    if let Some(input) = state.get("font-feature-settings") {
        match input {
            FontInputState::Value {
                value: sm::StyleValue::FontFeatures { settings },
                from,
            } => insert_feature_settings(&mut entries, &mut primary_source, settings, from),
            FontInputState::Value {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value == "normal" => {}
            FontInputState::Value { from, .. } => {
                problem = Some(feature_input_problem(
                    "font-feature-settings",
                    "the input value is not a resolved feature map or `normal`",
                    Some(from.clone()),
                ));
            }
            FontInputState::Unresolved { reason, from } => {
                problem = Some((reason.clone(), from.clone()));
            }
        }
    }

    if entries.is_empty() && problem.is_none() {
        return None;
    }
    let source = problem
        .as_ref()
        .and_then(|(_, from)| from.clone())
        .or_else(|| primary_source.clone())
        .unwrap_or_else(|| font_composition_fallback_source(element, "font features: initial"));
    if let Some((reason, from)) = problem {
        let settings = entries
            .iter()
            .map(|(tag, value)| sm::FontFeatureSetting {
                tag: tag.clone(),
                value: *value,
            })
            .collect::<Vec<_>>();
        return Some((
            sm::StyleValue::Unresolved {
                text: from
                    .as_ref()
                    .map(|from| from.text.clone())
                    .unwrap_or_else(|| "font features".into()),
                reason,
                refinement: (!settings.is_empty())
                    .then(|| Box::new(sm::StyleValue::FontFeatures { settings })),
            },
            from.unwrap_or(source),
        ));
    }
    Some((
        sm::StyleValue::FontFeatures {
            settings: entries
                .into_iter()
                .map(|(tag, value)| sm::FontFeatureSetting { tag, value })
                .collect(),
        },
        source,
    ))
}
