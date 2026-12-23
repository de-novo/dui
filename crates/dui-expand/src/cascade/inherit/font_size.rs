//! The computed font size of an element, with the user agent's minimum sizes.

use super::computed_math::{ComputedMathContext, computed_length_expression_value};
use super::font_state::{FontInheritanceEnv, FontSizeState};
use super::length::{LengthReference, length_unit_compounds_on_inheritance};
use crate::cascade::calc::evaluate_font_calc_text;
use crate::cascade::font_size;
use dui_core::source_model as sm;

/// CSS Fonts 3 §3.5 makes absolute-size keywords entries in a user-agent table and
/// relative-size keywords relative to the parent's specified font-size input. The
/// reference engine's 16px-medium table is the long-standing HTML table measured on
/// neutral fixtures; other user defaults stay unknown rather than guessing how the
/// agent scales that table. Its `larger`/`smaller` interpolation factor is 1.2 in
/// both directions. The returned boolean is Chromium's absolutely-sized provenance:
/// even the named "absolute-size" keywords are not absolutely sized for the smart
/// logical minimum, while relative keywords copy the parent's bit.
fn font_size_keyword_specified(
    keyword: &str,
    parent_font_size: Option<FontSizeState>,
    base_initial_font_size: f64,
) -> Result<Option<(f64, bool)>, String> {
    let lower = keyword.to_ascii_lowercase();
    if lower == "medium" {
        return Ok(Some((base_initial_font_size, false)));
    }
    let absolute = match lower.as_str() {
        "xx-small" => Some(9.0),
        "x-small" => Some(10.0),
        "small" => Some(13.0),
        "large" => Some(18.0),
        "x-large" => Some(24.0),
        "xx-large" => Some(32.0),
        "xxx-large" => Some(48.0),
        _ => None,
    };
    if let Some(px) = absolute {
        if (base_initial_font_size - 16.0).abs() <= 1e-9 {
            return Ok(Some((px, false)));
        }
        return Err(
            "absolute font-size keyword depends on the user agent font-size table".to_owned(),
        );
    }
    let factor = match lower.as_str() {
        "larger" => 1.2,
        "smaller" => 1.0 / 1.2,
        _ => return Ok(None),
    };
    parent_font_size
        .and_then(|parent| {
            let specified = parent.specified * factor;
            (specified.is_finite() && specified >= 0.0)
                .then_some((specified, parent.absolutely_sized))
        })
        .map(Some)
        .ok_or_else(|| "relative font-size keyword requires a proven parent font size".to_owned())
}

/// Chromium propagates the absolutely-sized bit through non-math font-relative
/// font sizes. Absolute lengths, root-relative lengths, and viewport lengths are
/// absolute for minimum-font purposes.
fn font_size_length_absolutely_sized(
    unit: sm::LengthUnit,
    parent_font_size: Option<FontSizeState>,
) -> bool {
    match unit {
        sm::LengthUnit::Em
        | sm::LengthUnit::Percent
        | sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh
        | sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => parent_font_size
            .map(|parent| parent.absolutely_sized)
            .unwrap_or(false),
        sm::LengthUnit::Px
        | sm::LengthUnit::Dp
        | sm::LengthUnit::Pt
        | sm::LengthUnit::Rem
        | sm::LengthUnit::Vw
        | sm::LengthUnit::Svw
        | sm::LengthUnit::Lvw
        | sm::LengthUnit::Dvw
        | sm::LengthUnit::Vh
        | sm::LengthUnit::Svh
        | sm::LengthUnit::Lvh
        | sm::LengthUnit::Dvh
        | sm::LengthUnit::Vmin
        | sm::LengthUnit::Vmax
        | sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Sp => true,
    }
}

pub(super) fn unresolved_inherited_value(from: &sm::StyleSource, reason: String) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: from.text.clone(),
        reason,
        refinement: None,
    }
}

pub(super) fn is_css_math_expression(text: &str) -> bool {
    let lower = text.trim_start().to_ascii_lowercase();
    ["calc(", "min(", "max(", "clamp("]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

/// Recover the font-size math expression from either the unresolved value itself or
/// the source declaration text. Declaration splitting is the shared CSS parser's
/// balanced splitter, not delimiter guessing.
fn font_size_math_text(value: &sm::StyleValue, from: &sm::StyleSource) -> Option<String> {
    if let sm::StyleValue::Unresolved { text, .. } = value
        && is_css_math_expression(text)
    {
        return Some(text.trim().to_owned());
    }
    for declaration in dui_css::split_declarations(&from.text) {
        let Some((property, raw_value)) = declaration.split_once(':') else {
            continue;
        };
        if !property.trim().eq_ignore_ascii_case("font-size") {
            continue;
        }
        let (raw_value, _) = dui_css::syntax::split_declaration_importance(raw_value.trim());
        let raw_value = raw_value.trim();
        if is_css_math_expression(raw_value) {
            return Some(raw_value.to_owned());
        }
    }
    let trimmed = from.text.trim().trim_end_matches(';').trim();
    is_css_math_expression(trimmed).then(|| trimmed.to_owned())
}

/// Compute Chromium's dual font-size state for one winning declaration in the element's own
/// font family.
pub(super) fn compute_font_size_inherited(
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    parent_font_size: Option<FontSizeState>,
    env: FontInheritanceEnv,
) -> ComputedFontSize {
    let declared = DeclaredFontSize {
        value,
        from,
        parent: parent_font_size,
        env,
    };
    let computed = declared
        .compute(0)
        .unwrap_or_else(|reason| (unresolved_inherited_value(from, reason), None));
    font_size::fit_declared(value, computed, parent_font_size, env)
}

/// The value a child inherits, and its two sizes when they are proven.
type ComputedFontSize = (sm::StyleValue, Option<FontSizeState>);

/// One winning `font-size` declaration. The specified size remains the reference for
/// descendant `em`, percentage font sizes, and relative keywords even when the
/// inherited/`getComputedStyle` value is raised by a minimum.
#[derive(Clone, Copy)]
struct DeclaredFontSize<'a> {
    value: &'a sm::StyleValue,
    from: &'a sm::StyleSource,
    parent: Option<FontSizeState>,
    env: FontInheritanceEnv,
}

impl DeclaredFontSize<'_> {
    fn compute(self, depth: usize) -> Result<ComputedFontSize, String> {
        if depth > 8 {
            return Err("Token recursion while computing inherited font size".into());
        }
        match self.value {
            sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
                Some(value) => DeclaredFontSize { value, ..self }.compute(depth + 1),
                None => Ok(self.as_declared()),
            },
            sm::StyleValue::Keyword { value } => self.keyword(value),
            sm::StyleValue::Length { value, unit } => self.length(&sm::Length {
                value: *value,
                unit: *unit,
            }),
            sm::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => self.clamp([min, preferred, max]),
            sm::StyleValue::Unresolved { .. } => Ok(self.unread_calculation()),
            sm::StyleValue::LengthExpression { expression } => Ok(self.expression(expression)),
            sm::StyleValue::Number { .. }
            | sm::StyleValue::Color { .. }
            | sm::StyleValue::Tracks { .. }
            | sm::StyleValue::GridAreas { .. }
            | sm::StyleValue::GridLine { .. }
            | sm::StyleValue::Transforms { .. }
            | sm::StyleValue::FillLayers { .. }
            | sm::StyleValue::Filters { .. }
            | sm::StyleValue::Image { .. }
            | sm::StyleValue::ClipShape { .. }
            | sm::StyleValue::ScrollbarColor { .. }
            | sm::StyleValue::FontFeatures { .. }
            | sm::StyleValue::FontVariationAxes { .. }
            | sm::StyleValue::DashPattern { .. }
            | sm::StyleValue::NineSlice { .. }
            | sm::StyleValue::ImageSlice { .. }
            | sm::StyleValue::Reflection { .. }
            | sm::StyleValue::TextShadows { .. }
            | sm::StyleValue::BorderSpacing { .. }
            | sm::StyleValue::Position { .. } => Ok(self.as_declared()),
        }
    }

    fn as_declared(&self) -> ComputedFontSize {
        (self.value.clone(), None)
    }

    fn state(&self, specified: f64, absolutely_sized: bool) -> Option<FontSizeState> {
        FontSizeState::new(specified, absolutely_sized, self.env.minimums)
    }

    /// The computed size as an absolute length, or the declaration when it is unproven.
    fn in_pixels(&self, state: Option<FontSizeState>) -> ComputedFontSize {
        state.map_or_else(
            || self.as_declared(),
            |state| (font_size::pixels(state), Some(state)),
        )
    }

    /// Math functions are absolutely sized. A purely percentage-typed calculation is the
    /// sole exception that follows the percentage provenance path.
    fn math_absolutely_sized(&self, percentage_typed: bool) -> bool {
        !percentage_typed || self.parent.is_some_and(|parent| parent.absolutely_sized)
    }

    fn lengths(&self) -> LengthReference {
        LengthReference::new(sm::StyleProperty::FontSize, self.parent, self.env)
    }

    fn keyword(&self, keyword: &str) -> Result<ComputedFontSize, String> {
        let base = self.env.base_initial_font_size;
        let size = font_size_keyword_specified(keyword, self.parent, base)?;
        let state =
            size.and_then(|(specified, absolutely_sized)| self.state(specified, absolutely_sized));
        Ok(self.in_pixels(state))
    }

    fn length(&self, length: &sm::Length) -> Result<ComputedFontSize, String> {
        let specified = self.lengths().px(length)?.filter(|px| px.is_finite());
        // Extraction may fold a single-term math function such as `calc(.25em)` into a
        // plain length. The declared math function still decides Chromium's provenance:
        // length-typed math is absolutely sized, and only a percentage-typed result follows
        // the percentage path.
        let absolutely_sized = || {
            length.unit != sm::LengthUnit::Percent
                && font_size_math_text(self.value, self.from).is_some()
                || font_size_length_absolutely_sized(length.unit, self.parent)
        };
        let Some(state) = specified.and_then(|size| self.state(size, absolutely_sized())) else {
            return Ok(self.as_declared());
        };
        if length_unit_compounds_on_inheritance(length.unit)
            || (state.computed - state.specified).abs() > 1e-9
        {
            return Ok(self.in_pixels(Some(state)));
        }
        Ok((self.value.clone(), Some(state)))
    }

    fn clamp(&self, arguments: [&sm::Length; 3]) -> Result<ComputedFontSize, String> {
        let lengths = self.lengths();
        let [min, preferred, max] = arguments;
        let pixels = [lengths.px(min)?, lengths.px(preferred)?, lengths.px(max)?]
            .map(|px| px.filter(|px| px.is_finite()));
        let [Some(min), Some(preferred), Some(max)] = pixels else {
            return Ok(self.as_declared());
        };
        let percentage_typed =
            (arguments.iter()).all(|argument| argument.unit == sm::LengthUnit::Percent);
        Ok(self.in_pixels(self.state(
            preferred.min(max).max(min),
            self.math_absolutely_sized(percentage_typed),
        )))
    }

    /// A calculation that extraction kept as text.
    fn unread_calculation(&self) -> ComputedFontSize {
        let env = self.env;
        let size = font_size_math_text(self.value, self.from).and_then(|text| {
            evaluate_font_calc_text(&text, false, self.parent, env.root_font_size, env.viewport)
        });
        self.in_pixels(size.and_then(|(specified, percentage_typed)| {
            self.state(specified, self.math_absolutely_sized(percentage_typed))
        }))
    }

    /// CSS Fonts 4 §2.5: the computed value of font-size is an absolute length. `em` and
    /// percentage terms resolve against the parent font, `rem` against the root font, and
    /// viewport units against the proven viewport; everything else stays symbolic per CSS
    /// Values 4 §10.11.
    fn expression(&self, expression: &sm::LengthExpressionNode) -> ComputedFontSize {
        let parent = self.parent.map(|parent| parent.specified);
        let context = ComputedMathContext {
            em_px: parent,
            percent_px: parent,
            root_px: self.env.root_font_size.map(|root| root.specified),
            viewport: self.env.viewport,
        };
        let computed = computed_length_expression_value(expression, &context);
        if let Some(sm::StyleValue::Length {
            value: specified,
            unit: sm::LengthUnit::Px,
        }) = computed
        {
            // Classify with the font references removed so only genuinely
            // percentage-typed calculations qualify as percentages.
            let without_fonts = ComputedMathContext {
                em_px: None,
                percent_px: None,
                ..context
            };
            let percentage_typed = without_fonts.eval(expression, 0).is_percentage();
            let state = self.state(specified, self.math_absolutely_sized(percentage_typed));
            if state.is_some() {
                return self.in_pixels(state);
            }
        }
        (computed.unwrap_or_else(|| self.value.clone()), None)
    }
}
