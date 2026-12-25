//! Evaluates `calc()` and the other math functions in substituted text.

use crate::cascade::inherit::font_state::FontSizeState;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::calculation;

pub(super) fn parse_length_text(text: &str) -> Option<sm::StyleValue> {
    let text = text.trim();
    if text == "0" {
        return Some(sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px,
        });
    }
    for (suffix, unit) in [
        ("svw", sm::LengthUnit::Svw),
        ("svh", sm::LengthUnit::Svh),
        ("lvw", sm::LengthUnit::Lvw),
        ("lvh", sm::LengthUnit::Lvh),
        ("dvw", sm::LengthUnit::Dvw),
        ("dvh", sm::LengthUnit::Dvh),
        ("vmin", sm::LengthUnit::Vmin),
        ("vmax", sm::LengthUnit::Vmax),
        ("cqmin", sm::LengthUnit::Cqmin),
        ("cqmax", sm::LengthUnit::Cqmax),
        ("cqw", sm::LengthUnit::Cqw),
        ("cqh", sm::LengthUnit::Cqh),
        ("cqi", sm::LengthUnit::Cqi),
        ("cqb", sm::LengthUnit::Cqb),
        ("rem", sm::LengthUnit::Rem),
        ("rlh", sm::LengthUnit::Rlh),
        ("rex", sm::LengthUnit::Rex),
        ("rch", sm::LengthUnit::Rch),
        ("rcap", sm::LengthUnit::Rcap),
        ("ric", sm::LengthUnit::Ric),
        ("em", sm::LengthUnit::Em),
        ("cap", sm::LengthUnit::Cap),
        ("ch", sm::LengthUnit::Ch),
        ("ex", sm::LengthUnit::Ex),
        ("ic", sm::LengthUnit::Ic),
        ("lh", sm::LengthUnit::Lh),
        ("px", sm::LengthUnit::Px),
        ("pt", sm::LengthUnit::Pt),
        ("dp", sm::LengthUnit::Dp),
        ("sp", sm::LengthUnit::Sp),
        ("vw", sm::LengthUnit::Vw),
        ("vh", sm::LengthUnit::Vh),
        ("%", sm::LengthUnit::Percent),
    ] {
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
        let start = self.at;
        let bytes = self.text.as_bytes();
        while self.at < bytes.len()
            && (bytes[self.at].is_ascii_digit()
                || bytes[self.at] == b'.'
                || ((bytes[self.at] == b'e' || bytes[self.at] == b'E')
                    && self.at > start
                    && bytes
                        .get(self.at + 1)
                        .is_some_and(|b| b.is_ascii_digit() || *b == b'-' || *b == b'+')))
        {
            if bytes[self.at] == b'e' || bytes[self.at] == b'E' {
                self.at += 1;
                if matches!(bytes.get(self.at), Some(b'-') | Some(b'+')) {
                    self.at += 1;
                }
            } else {
                self.at += 1;
            }
        }
        if self.at == start {
            return None;
        }
        let number: f64 = self.text[start..self.at].parse().ok()?;
        if !number.is_finite() {
            return None;
        }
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
        Some(match unit {
            "px" => (sm::LengthUnit::Px, 1.0),
            "pt" => (sm::LengthUnit::Px, 96.0 / 72.0),
            "rem" => (
                sm::LengthUnit::Px,
                self.root_font_px
                    .or_else(|| self.viewport.map(|viewport| viewport.initial_font_size))
                    .unwrap_or(16.0),
            ),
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

pub(super) fn evaluate_calc_text(text: &str, viewport: Option<Viewport>) -> Option<CalcNumber> {
    evaluate_calc_text_with_font_references(text, viewport, None, None, None)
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

pub(super) fn parse_calc_length_viewport(
    text: &str,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    evaluate_calc_text(text, viewport).and_then(calc_style_value)
}
