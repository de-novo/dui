//! Evaluates `calc()` and the other math functions in substituted text.

use crate::cascade::inherit::font_state::FontSizeState;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::calculation;

/// Substitution can run before the document has proved its rem basis.
/// Keep such lengths relative until the selected root is known.
#[derive(Clone, Copy, Default)]
pub(super) struct LengthContext {
    pub(super) viewport: Option<Viewport>,
    pub(super) root_px: Option<f64>,
}

pub(super) fn parse_length_text(text: &str) -> Option<sm::StyleValue> {
    let text = text.trim();
    if let Some(sm::Length { value, unit }) = dui_css::value::numeric_length(text) {
        return Some(sm::StyleValue::Length { value, unit });
    }
    // These two model units are not CSS dimensions.
    for (suffix, unit) in [("dp", sm::LengthUnit::Dp), ("sp", sm::LengthUnit::Sp)] {
        if let Some(number) = text.strip_suffix(suffix)
            && let Ok(value) = number.parse::<f64>()
            && value.is_finite()
        {
            return Some(sm::StyleValue::Length { value, unit });
        }
    }
    None
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CalcDimension {
    Number,
    Length(sm::LengthUnit),
    Percent,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct CalcNumber {
    pub(super) value: f64,
    pub(super) dimension: CalcDimension,
}

impl CalcNumber {
    pub(super) fn add(self, other: Self, sign: f64) -> Option<Self> {
        (self.dimension == other.dimension).then_some(Self {
            value: self.value + sign * other.value,
            dimension: self.dimension,
        })
    }
    fn multiply(self, other: Self) -> Option<Self> {
        match (self.dimension, other.dimension) {
            (CalcDimension::Number, dimension) => Some(Self {
                value: self.value * other.value,
                dimension,
            }),
            (dimension, CalcDimension::Number) => Some(Self {
                value: self.value * other.value,
                dimension,
            }),
            _ => None,
        }
    }
    fn divide(self, other: Self) -> Option<Self> {
        (other.dimension == CalcDimension::Number).then_some(Self {
            value: self.value / other.value,
            dimension: self.dimension,
        })
    }
}

struct CssCalcParser<'a> {
    pub(super) text: &'a str,
    pub(super) at: usize,
    pub(super) viewport: Option<Viewport>,
    font_em_px: Option<f64>,
    font_percent_px: Option<f64>,
    root_font_px: Option<f64>,
}

impl CssCalcParser<'_> {
    fn skip_ws(&mut self) {
        while self.text[self.at..]
            .chars()
            .next()
            .is_some_and(char::is_whitespace)
        {
            self.at += self.text[self.at..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
        }
    }
    fn consume(&mut self, expected: char) -> bool {
        self.skip_ws();
        if self.text[self.at..].starts_with(expected) {
            self.at += expected.len_utf8();
            true
        } else {
            false
        }
    }
    fn expect_end(&mut self) -> bool {
        self.skip_ws();
        self.at == self.text.len()
    }
    fn parse_sum(&mut self) -> Option<CalcNumber> {
        let mut value = self.parse_product()?;
        loop {
            self.skip_ws();
            let sign = if self.consume('+') {
                1.0
            } else if self.consume('-') {
                -1.0
            } else {
                break;
            };
            value = value.add(self.parse_product()?, sign)?;
        }
        Some(value)
    }
    fn parse_product(&mut self) -> Option<CalcNumber> {
        let mut value = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.consume('*') {
                value = value.multiply(self.parse_unary()?)?;
            } else if self.consume('/') {
                value = value.divide(self.parse_unary()?)?;
            } else {
                break;
            }
        }
        Some(value)
    }
    fn parse_unary(&mut self) -> Option<CalcNumber> {
        self.skip_ws();
        if self.consume('+') {
            return self.parse_unary();
        }
        if self.consume('-') {
            let mut value = self.parse_unary()?;
            value.value = -value.value;
            return Some(value);
        }
        self.parse_primary()
    }
    fn parse_primary(&mut self) -> Option<CalcNumber> {
        self.skip_ws();
        if self.consume('(') {
            let value = self.parse_sum()?;
            return self.consume(')').then_some(value);
        }
        let rest = &self.text[self.at..];
        for function in ["calc", "min", "max", "clamp"] {
            let prefix = format!("{function}(");
            if rest.len() >= prefix.len() && rest[..prefix.len()].eq_ignore_ascii_case(&prefix) {
                self.at += prefix.len();
                return self.parse_function(function);
            }
        }
        self.parse_constant().or_else(|| self.parse_numeric_token())
    }
    /// `infinity`, `NaN`, `pi` and `e`; the sign of `-infinity` is read as an operator.
    fn parse_constant(&mut self) -> Option<CalcNumber> {
        let rest = &self.text[self.at..];
        let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '(');
        let end = rest.find(|c| !name(c)).unwrap_or(rest.len());
        let value = calculation::constant(&rest[..end].to_ascii_lowercase())?;
        self.at += end;
        Some(CalcNumber {
            value,
            dimension: CalcDimension::Number,
        })
    }
    fn parse_function(&mut self, function: &str) -> Option<CalcNumber> {
        if function == "calc" {
            let value = self.parse_sum()?;
            return self.consume(')').then_some(value);
        }
        let mut args = Vec::new();
        loop {
            args.push(self.parse_sum()?);
            self.skip_ws();
            if self.consume(',') {
                continue;
            }
            if self.consume(')') {
                break;
            }
            return None;
        }
        let same = |args: &[CalcNumber]| {
            args.first()
                .is_some_and(|first| args.iter().all(|arg| arg.dimension == first.dimension))
        };
        match (function, args.as_slice()) {
            ("min", [first, rest @ ..]) if same(&args) => {
                rest.iter().try_fold(*first, |best, arg| {
                    Some(CalcNumber {
                        value: calculation::least(best.value, arg.value),
                        dimension: best.dimension,
                    })
                })
            }
            ("max", [first, rest @ ..]) if same(&args) => {
                rest.iter().try_fold(*first, |best, arg| {
                    Some(CalcNumber {
                        value: calculation::greatest(best.value, arg.value),
                        dimension: best.dimension,
                    })
                })
            }
            ("clamp", [min, preferred, max])
                if min.dimension == preferred.dimension && preferred.dimension == max.dimension =>
            {
                Some(CalcNumber {
                    value: calculation::between(min.value, preferred.value, max.value),
                    dimension: preferred.dimension,
                })
            }
            _ => None,
        }
    }
    fn parse_numeric_token(&mut self) -> Option<CalcNumber> {
        self.skip_ws();
        let bytes = self.text.as_bytes();
        let number = dui_css::css_text::scan_number(self.text, &mut self.at)?;
        let unit_start = self.at;
        while self.at < bytes.len() && bytes[self.at].is_ascii_alphabetic() {
            self.at += 1;
        }
        let unit = self.text[unit_start..self.at].to_ascii_lowercase();
        let percent = if unit.is_empty() && bytes.get(self.at) == Some(&b'%') {
            self.at += 1;
            true
        } else {
            false
        };
        if percent {
            if let Some(reference) = self.font_percent_px {
                return Some(CalcNumber {
                    value: number * reference / 100.0,
                    dimension: CalcDimension::Length(sm::LengthUnit::Px),
                });
            }
            return Some(CalcNumber {
                value: number,
                dimension: CalcDimension::Percent,
            });
        }
        if unit.is_empty() {
            return Some(CalcNumber {
                value: number,
                dimension: CalcDimension::Number,
            });
        }
        let (length_unit, factor) = self.length_unit(&unit)?;
        Some(CalcNumber {
            value: number * factor,
            dimension: CalcDimension::Length(length_unit),
        })
    }

    /// The unit a length is kept in, with the factor to it. Units the context resolves become
    /// pixels.
    fn length_unit(&self, unit: &str) -> Option<(sm::LengthUnit, f64)> {
        if let Some(scale) = dui_css::value::absolute_unit_px(unit) {
            return Some((sm::LengthUnit::Px, scale));
        }
        Some(match unit {
            "rem" => self
                .root_font_px
                .map_or((sm::LengthUnit::Rem, 1.0), |px| (sm::LengthUnit::Px, px)),
            "vw" | "svw" | "lvw" | "dvw" => (sm::LengthUnit::Px, self.viewport?.width / 100.0),
            "vh" | "svh" | "lvh" | "dvh" => (sm::LengthUnit::Px, self.viewport?.height? / 100.0),
            "vmin" => (
                sm::LengthUnit::Px,
                self.viewport?.width.min(self.viewport?.height?) / 100.0,
            ),
            "vmax" => (
                sm::LengthUnit::Px,
                self.viewport?.width.max(self.viewport?.height?) / 100.0,
            ),
            "cqw" => (sm::LengthUnit::Cqw, 1.0),
            "cqh" => (sm::LengthUnit::Cqh, 1.0),
            "cqi" => (sm::LengthUnit::Cqi, 1.0),
            "cqb" => (sm::LengthUnit::Cqb, 1.0),
            "cqmin" => (sm::LengthUnit::Cqmin, 1.0),
            "cqmax" => (sm::LengthUnit::Cqmax, 1.0),
            "em" => self
                .font_em_px
                .map_or((sm::LengthUnit::Em, 1.0), |reference| {
                    (sm::LengthUnit::Px, reference)
                }),
            "ch" => (sm::LengthUnit::Ch, 1.0),
            "ex" => (sm::LengthUnit::Ex, 1.0),
            "cap" => (sm::LengthUnit::Cap, 1.0),
            "ic" => (sm::LengthUnit::Ic, 1.0),
            "lh" => (sm::LengthUnit::Lh, 1.0),
            "rlh" => (sm::LengthUnit::Rlh, 1.0),
            "rex" => (sm::LengthUnit::Rex, 1.0),
            "rch" => (sm::LengthUnit::Rch, 1.0),
            "rcap" => (sm::LengthUnit::Rcap, 1.0),
            "ric" => (sm::LengthUnit::Ric, 1.0),
            _ => return None,
        })
    }
}

fn evaluate_calc_text_with_font_references(
    text: &str,
    viewport: Option<Viewport>,
    font_em_px: Option<f64>,
    font_percent_px: Option<f64>,
    root_font_px: Option<f64>,
) -> Option<CalcNumber> {
    let mut parser = CssCalcParser {
        text: text.trim(),
        at: 0,
        viewport,
        font_em_px,
        font_percent_px,
        root_font_px,
    };
    let value = parser.parse_sum()?;
    let limit = match value.dimension {
        CalcDimension::Number => calculation::NUMBER_LIMIT,
        CalcDimension::Length(_) | CalcDimension::Percent => calculation::LENGTH_LIMIT,
    };
    parser.expect_end().then(|| CalcNumber {
        value: calculation::result_within(value.value, limit),
        ..value
    })
}

pub(super) fn evaluate_calc_text(text: &str, lengths: LengthContext) -> Option<CalcNumber> {
    evaluate_calc_text_with_font_references(text, lengths.viewport, None, None, lengths.root_px)
}

/// Evaluate a font-relative calculation after resolving its references. The first pass
/// leaves percentages unconverted so a homogeneous percentage calculation keeps
/// Chromium's percentage-typed exception; the second pass produces absolute CSS pixels.
pub(super) fn evaluate_font_calc_text(
    text: &str,
    percent_uses_computed_font_size: bool,
    reference_font: Option<FontSizeState>,
    root_font: Option<FontSizeState>,
    viewport: Option<Viewport>,
) -> Option<(f64, bool)> {
    let reference = reference_font?;
    let em_reference = reference.specified;
    let percent_reference = if percent_uses_computed_font_size {
        reference.computed
    } else {
        reference.specified
    };
    let root_reference = root_font.map(|root| root.specified);
    let percentage_typed =
        evaluate_calc_text_with_font_references(text, viewport, None, None, root_reference)
            .is_some_and(|classification| classification.dimension == CalcDimension::Percent);
    let evaluated = evaluate_calc_text_with_font_references(
        text,
        viewport,
        Some(em_reference),
        Some(percent_reference),
        root_reference,
    )?;
    let CalcDimension::Length(sm::LengthUnit::Px) = evaluated.dimension else {
        return None;
    };
    (evaluated.value.is_finite() && evaluated.value >= 0.0)
        .then_some((evaluated.value, percentage_typed))
}

fn calc_style_value(number: CalcNumber) -> Option<sm::StyleValue> {
    match number.dimension {
        CalcDimension::Length(unit) => Some(sm::StyleValue::Length {
            value: number.value,
            unit,
        }),
        CalcDimension::Percent => Some(sm::StyleValue::Length {
            value: number.value,
            unit: sm::LengthUnit::Percent,
        }),
        CalcDimension::Number if number.value == 0.0 => Some(sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        }),
        CalcDimension::Number => Some(sm::StyleValue::Number {
            value: number.value,
        }),
    }
}

pub(super) fn parse_calc_length(text: &str, lengths: LengthContext) -> Option<sm::StyleValue> {
    evaluate_calc_text(text, lengths).and_then(calc_style_value)
}
