//! OpenType features composed from the `font-variant` longhands and `font-feature-settings`.

use super::composition::Composition;
use super::states::{FontInputState, effective_style_declaration};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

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
    let mut features = Composition::new("font features");
    for css_property in ORDER {
        if let Some(input) = state.get(css_property) {
            add_feature_input(&mut features, css_property, input);
        }
    }

    // CSS Fonts 4 §7.2: letter-spacing is not normal disables every ligature
    // feature, at the high-level precedence step before font-variant-alternates.
    // Ligature disabling is a projection of the letter-spacing scalar. When the
    // scalar is unresolved its own letterSpacing declaration already degrades
    // measurement; no separate union error is fabricated.
    if let FontScalar::Value(true, from) = &scalars.letter_spacing_nonzero {
        let disabled = ["liga", "clig", "dlig", "hlig"].map(|tag| (tag.to_owned(), 0));
        features.insert(disabled, from);
    }

    // CSS Fonts 4 §7.2 gives low-level font-feature-settings precedence over
    // every high-level and letter-spacing feature input. Apply it last in the
    // tag-keyed map.
    if let Some(input) = state.get("font-feature-settings") {
        add_feature_input(&mut features, "font-feature-settings", input);
    }
    features.finish(element, |entries| sm::StyleValue::FontFeatures {
        settings: entries
            .into_iter()
            .map(|(tag, value)| sm::FontFeatureSetting { tag, value })
            .collect(),
    })
}

fn add_feature_input(features: &mut Composition<u32>, css_property: &str, input: &FontInputState) {
    let (value, from) = match input {
        FontInputState::Value { value, from } => (value, from),
        FontInputState::Unresolved { reason, from } => {
            features.unresolved(reason.clone(), from.clone());
            return;
        }
    };
    let keyword = if let sm::StyleValue::Keyword { value } = value {
        Some(value.as_str())
    } else {
        None
    };
    match (css_property, keyword) {
        ("font-kerning", Some("auto")) => {}
        ("font-kerning", Some("normal")) => features.insert([("kern".to_owned(), 1)], from),
        ("font-kerning", Some("none")) => features.insert([("kern".to_owned(), 0)], from),
        (_, Some("normal")) => {}
        ("font-variant-emoji", Some(presentation)) => features.reject(
            css_property,
            &format!(
                "`{presentation}` selects text or emoji presentation outside the OpenType feature model"
            ),
            from,
        ),
        _ => {
            if let sm::StyleValue::FontFeatures { settings } = value {
                let settings = settings
                    .iter()
                    .map(|setting| (setting.tag.clone(), setting.value));
                features.insert(settings, from);
            } else {
                features.reject(
                    css_property,
                    "the input value is not a resolved feature map or `normal`",
                    from,
                );
            }
        }
    }
}
