//! CSS math-function parsing into the source model's typed length expression.
//!
//! The parser implements the calc()/min()/max()/clamp() slice of CSS Values and
//! Units 4 §10. It keeps basis-dependent units symbolic; only type checking is
//! performed here. Unsupported functions, units and keywords are errors with
//! evidence text rather than partial evaluation.

mod tokens;
mod types;

use dui_core::source_model::{LengthExpressionNode as Node, LengthUnit, RoundStrategy};
use tokens::{Token, tokenize};
use types::expression_type;

/// `infinity` in the finite numbers of the model. CSS Values 4 §10.9 clamps an infinite result
/// to the largest value of its type; this is far beyond any length, and its product with a
/// root font size or a viewport still fits the painter's 32-bit numbers.
const INFINITY: f64 = 1e30;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MathError {
    reason: String,
}

impl MathError {
    fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn take(&mut self) -> Option<&Token> {
        let tokens = self.tokens;
        let token = tokens.get(self.at)?;
        self.at += 1;
        Some(token)
    }

    fn close(&mut self) -> bool {
        if self.peek() == Some(&Token::Close) {
            self.at += 1;
            return true;
        }
        false
    }

    fn sum(&mut self) -> Result<Node, MathError> {
        if self.depth > 96 {
            return Err(MathError::new(
                "CSS math exceeds the supported nesting depth",
            ));
        }
        self.depth += 1;
        let first = self.product()?;
        let mut terms = vec![first];
        while let Some(Token::Operator {
            operator,
            space_before,
            space_after,
        }) = self.peek()
        {
            if !matches!(operator, '+' | '-') {
                break;
            }
            if !space_before || !space_after {
                self.depth -= 1;
                return Err(MathError::new(
                    "CSS math + and - operators require whitespace on both sides",
                ));
            }
            let operator = *operator;
            self.at += 1;
            let right = self.product()?;
            terms.push(if operator == '-' {
                Node::Negate {
                    value: Box::new(right),
                }
            } else {
                right
            });
            if terms.len() > 256 {
                self.depth -= 1;
                return Err(MathError::new("CSS math exceeds the supported term count"));
            }
        }
        self.depth -= 1;
        Ok(if terms.len() == 1 {
            terms.pop().unwrap_or_else(|| unreachable!())
        } else {
            Node::Sum { terms }
        })
    }

    fn product(&mut self) -> Result<Node, MathError> {
        let first = self.value()?;
        let mut factors = vec![first];
        while let Some(Token::Operator { operator, .. }) = self.peek() {
            if !matches!(operator, '*' | '/') {
                break;
            }
            let operator = *operator;
            self.at += 1;
            let right = self.value()?;
            factors.push(if operator == '/' {
                Node::Invert {
                    value: Box::new(right),
                }
            } else {
                right
            });
            if factors.len() > 256 {
                return Err(MathError::new(
                    "CSS math exceeds the supported factor count",
                ));
            }
        }
        Ok(if factors.len() == 1 {
            factors.pop().unwrap_or_else(|| unreachable!())
        } else {
            Node::Product { factors }
        })
    }

    fn comma_sums(&mut self) -> Result<Vec<Node>, MathError> {
        let mut values = vec![self.sum()?];
        while self.peek() == Some(&Token::Comma) {
            self.at += 1;
            values.push(self.sum()?);
            if values.len() > 256 {
                return Err(MathError::new(
                    "CSS math exceeds the supported argument count",
                ));
            }
        }
        if !self.close() {
            return Err(MathError::new(
                "CSS math function is missing a closing parenthesis",
            ));
        }
        Ok(values)
    }

    /// `anchor( <anchor-name>? && <anchor-side>, <length-percentage>? )` and
    /// `anchor-size( <anchor-name>? || <anchor-size>, <length-percentage>? )`
    /// (CSS Anchor Positioning 1 §3.2 and §4.1).
    fn anchor(&mut self, size: bool) -> Result<Node, MathError> {
        let mut name = None;
        let mut side: Option<String> = None;
        loop {
            match self.peek() {
                Some(Token::Ident(word)) if word.starts_with("--") && name.is_none() => {
                    name = Some(word.clone());
                }
                Some(Token::Ident(word)) if side.is_none() => side = Some(word.clone()),
                Some(Token::Percentage(value)) if !size && side.is_none() => {
                    side = Some(format!("{value}%"));
                }
                _ => break,
            }
            self.at += 1;
        }
        let fallback = if self.peek() == Some(&Token::Comma) {
            self.at += 1;
            Some(Box::new(self.sum()?))
        } else {
            None
        };
        if !self.close() {
            return Err(MathError::new(
                "anchor() or anchor-size() is missing a closing parenthesis",
            ));
        }
        let side = side.unwrap_or_default();
        if !dui_core::source_model::anchor_side_valid(size, &side) {
            return Err(MathError::new(format!(
                "anchor side `{side}` is outside CSS Anchor Positioning 1"
            )));
        }
        Ok(Node::Anchor {
            size,
            name,
            side,
            fallback,
        })
    }

    /// `round( <rounding-strategy>?, <calc-sum>, <calc-sum>? )` (CSS Values 4 §10.3).
    fn round(&mut self) -> Result<Node, MathError> {
        let strategy = match self.peek() {
            Some(Token::Ident(word)) => match word.as_str() {
                "nearest" => Some(RoundStrategy::Nearest),
                "up" => Some(RoundStrategy::Up),
                "down" => Some(RoundStrategy::Down),
                "to-zero" => Some(RoundStrategy::ToZero),
                _ => None,
            },
            _ => None,
        };
        if strategy.is_some() {
            self.at += 1;
            if self.take() != Some(&Token::Comma) {
                return Err(MathError::new("round() needs a value after its strategy"));
            }
        }
        let mut values = self.comma_sums()?.into_iter();
        let (Some(value), step, None) = (values.next(), values.next(), values.next()) else {
            return Err(MathError::new("round() takes a value and a step"));
        };
        let step = match step {
            Some(step) => step,
            // Only a plain number has a step of its own, which is one.
            None if expression_type(&value)?.matches_number() => Node::Number { value: 1.0 },
            None => return Err(MathError::new("round() of a length needs a step")),
        };
        Ok(Node::Round {
            strategy: strategy.unwrap_or(RoundStrategy::Nearest),
            value: Box::new(value),
            step: Box::new(step),
        })
    }

    fn function(&mut self, name: &str) -> Result<Node, MathError> {
        match name {
            "calc" => {
                let value = self.sum()?;
                if !self.close() {
                    return Err(MathError::new("calc() is missing a closing parenthesis"));
                }
                Ok(value)
            }
            "min" | "max" => {
                let values = self.comma_sums()?;
                if values.len() == 1 {
                    return Ok(if name == "min" {
                        Node::Min { values }
                    } else {
                        Node::Max { values }
                    });
                }
                Ok(if name == "min" {
                    Node::Min { values }
                } else {
                    Node::Max { values }
                })
            }
            "clamp" => {
                let values = self.comma_sums()?;
                let [min, preferred, max] = values.as_slice() else {
                    return Err(MathError::new(
                        "clamp() requires exactly three calculations",
                    ));
                };
                Ok(Node::Clamp {
                    min: Box::new(min.clone()),
                    preferred: Box::new(preferred.clone()),
                    max: Box::new(max.clone()),
                })
            }
            "round" => self.round(),
            "anchor" | "anchor-size" => self.anchor(name == "anchor-size"),
            "attr" => Err(MathError::new(
                "CSS attr() in a math function requires element attribute evaluation",
            )),
            _ => Err(MathError::new(format!(
                "CSS math function `{name}()` is outside the representable calc/min/max/clamp/round set"
            ))),
        }
    }

    fn value(&mut self) -> Result<Node, MathError> {
        match self.take() {
            Some(Token::Number(value)) => Ok(Node::Number { value: *value }),
            Some(Token::Dimension(value, unit)) => Ok(Node::Dimension {
                value: *value,
                unit: *unit,
            }),
            Some(Token::Percentage(value)) => Ok(Node::Dimension {
                value: *value,
                unit: LengthUnit::Percent,
            }),
            Some(Token::Ident(ident)) => match ident.as_str() {
                "pi" => Ok(Node::Number {
                    value: std::f64::consts::PI,
                }),
                "e" => Ok(Node::Number {
                    value: std::f64::consts::E,
                }),
                "infinity" => Ok(Node::Number { value: INFINITY }),
                "-infinity" => Ok(Node::Number { value: -INFINITY }),
                "nan" => Err(MathError::new(
                    "the CSS math constant NaN has no finite number",
                )),
                _ => Err(MathError::new(format!(
                    "CSS math keyword `{ident}` is unsupported"
                ))),
            },
            Some(Token::Function(function)) => {
                let function = function.clone();
                self.function(&function)
            }
            Some(Token::Open) => {
                let value = self.sum()?;
                if !self.close() {
                    return Err(MathError::new(
                        "CSS math parenthesis is missing a closing parenthesis",
                    ));
                }
                Ok(value)
            }
            Some(Token::Close | Token::Comma) | None => Err(MathError::new(
                "CSS math expects a number, dimension, percentage or nested calculation",
            )),
            Some(Token::Operator { operator, .. }) => Err(MathError::new(format!(
                "CSS math operator `{operator}` has no left operand"
            ))),
        }
    }
}

/// Whether the complete value text starts with one of the modeled math functions.
pub fn math_function_value(raw: &str) -> bool {
    let lower = raw.trim_start().to_ascii_lowercase();
    [
        "calc(",
        "min(",
        "max(",
        "clamp(",
        "round(",
        "anchor(",
        "anchor-size(",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

/// Whether the text is exactly one top-level math function. Multi-component
/// values such as border spacing may begin with calc() without being one length.
pub fn complete_math_function_value(raw: &str) -> bool {
    if !math_function_value(raw) {
        return false;
    }
    let Ok(tokens) = tokenize(raw) else {
        // A tokenization failure cannot prove trailing components. Treat the text as
        // one candidate calculation so its precise math error survives.
        return true;
    };
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Function(_) | Token::Open => depth += 1,
            Token::Close => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                if depth == 0 {
                    return index + 1 == tokens.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// The numeric result type a consuming property's grammar expects from a math
/// function. CSS Values and Units 4 §10.9 types calculations independently of
/// the property; the expectation only decides which results are acceptable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MathTypeExpectation {
    /// `<length>` or `<length-percentage>`: a length or a percentage that
    /// resolves against a length basis.
    LengthPercentage,
    /// `<number>` or `<integer>`: a dimensionless number. The type algebra does
    /// not distinguish integers; `<integer>` consumers round the numeric result
    /// at the end of the conversion per CSS Values and Units 4 §10.9.
    Number,
}

/// Parse one complete calc(), min(), max() or clamp() value as a length-percentage
/// calculation. Type checking follows CSS Values and Units 4 §10.9 with percentages
/// resolving to lengths, as they do in length-percentage properties.
pub fn length_expression(raw: &str) -> Result<Node, MathError> {
    typed_expression(raw, MathTypeExpectation::LengthPercentage)
}

/// Parse one complete calc(), min(), max() or clamp() value, type checking the
/// calculation against the consuming property grammar's numeric expectation.
pub fn typed_expression(raw: &str, expectation: MathTypeExpectation) -> Result<Node, MathError> {
    let trimmed = raw.trim();
    if trimmed
        .as_bytes()
        .windows(5)
        .any(|window| window.eq_ignore_ascii_case(b"attr("))
    {
        return Err(MathError::new(
            "CSS attr() in a math function requires element attribute evaluation",
        ));
    }
    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return Err(MathError::new("CSS math value is empty"));
    }
    if !matches!(tokens.first(), Some(Token::Function(_))) {
        return Err(MathError::new(
            "CSS math value must be one complete math function",
        ));
    }
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        depth: 0,
    };
    let node = parser.value()?;
    if parser.at != tokens.len() {
        return Err(MathError::new(
            "CSS math has trailing tokens after the complete function",
        ));
    }
    let result_type = expression_type(&node)?;
    let (matches, expected) = match expectation {
        MathTypeExpectation::LengthPercentage => (
            result_type.matches_length_percentage(),
            "a length or length-resolving percentage",
        ),
        MathTypeExpectation::Number => (result_type.matches_number(), "a number"),
    };
    if !matches {
        return Err(MathError::new(format!(
            "CSS math type mismatch: expected {expected}, got {}",
            result_type.describe()
        )));
    }
    Ok(node)
}

#[cfg(test)]
mod tests;
