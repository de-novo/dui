//! Exact evaluation of viewport-dependent CSS lengths at the expansion viewport.

use crate::cascade::PageGutter;
use crate::environment::EnvironmentSubstitution;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::calculation::{
    LENGTH_LIMIT, between, constant, greatest, least, result_within,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Number {
    Number(f64),
    Length { px: f64, viewport: bool },
}

#[derive(Clone, Debug)]
enum Token {
    Number(Number),
    Plus { spaced: bool },
    Minus { spaced: bool },
    Star,
    Slash,
    LeftParen,
    RightParen,
    Comma,
    Function(String),
}

/// What relative units count from, in CSS pixels. Without a height, or while the width that
/// viewport units take is not proven, the lengths that need it keep their units.
#[derive(Clone, Copy, Debug)]
struct Basis {
    width: Option<f64>,
    height: Option<f64>,
    root_font_size: f64,
}

fn unit_scale(unit: &str, viewport: Basis) -> Option<(f64, bool)> {
    let width = viewport.width;
    let height = viewport.height;
    let root = viewport.root_font_size;
    Some(match unit {
        "px" => (1.0, false),
        "rem" => (root, false),
        "vw" | "svw" | "lvw" | "dvw" => (width? / 100.0, true),
        "vh" | "svh" | "lvh" | "dvh" => (height? / 100.0, true),
        "vmin" => (width?.min(height?) / 100.0, true),
        "vmax" => (width?.max(height?) / 100.0, true),
        _ => return None,
    })
}

fn tokenize(input: &str, viewport: Basis) -> Option<Vec<Token>> {
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let before_space = at > 0 && bytes[at - 1].is_ascii_whitespace();
        if bytes[at].is_ascii_whitespace() {
            at += 1;
            continue;
        }
        let c = bytes[at] as char;
        match c {
            '+' | '-' | '*' | '/' | '(' | ')' | ',' => {
                let token = match c {
                    '+' => Token::Plus {
                        spaced: before_space
                            && at + 1 < bytes.len()
                            && bytes[at + 1].is_ascii_whitespace(),
                    },
                    '-' => Token::Minus {
                        spaced: before_space
                            && at + 1 < bytes.len()
                            && bytes[at + 1].is_ascii_whitespace(),
                    },
                    '*' => Token::Star,
                    '/' => Token::Slash,
                    '(' => Token::LeftParen,
                    ')' => Token::RightParen,
                    _ => Token::Comma,
                };
                out.push(token);
                at += 1;
            }
            '0'..='9' | '.' => {
                let start = at;
                while at < bytes.len() && (bytes[at].is_ascii_digit() || bytes[at] == b'.') {
                    at += 1;
                }
                let number: f64 = input[start..at].parse().ok()?;
                if !number.is_finite() {
                    return None;
                }
                let unit_start = at;
                while at < bytes.len() && (bytes[at].is_ascii_alphabetic() || bytes[at] == b'%') {
                    at += 1;
                }
                let unit = &input[unit_start..at];
                let value = if unit.is_empty() {
                    Number::Number(number)
                } else if unit == "%" {
                    return None;
                } else {
                    let (scale, viewport_unit) = unit_scale(&unit.to_ascii_lowercase(), viewport)?;
                    Number::Length {
                        px: number * scale,
                        viewport: viewport_unit,
                    }
                };
                out.push(Token::Number(value));
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                let start = at;
                while at < bytes.len()
                    && (bytes[at].is_ascii_alphanumeric() || matches!(bytes[at], b'-' | b'_'))
                {
                    at += 1;
                }
                if bytes.get(at) != Some(&b'(') {
                    let value = constant(&input[start..at].to_ascii_lowercase())?;
                    out.push(Token::Number(Number::Number(value)));
                    continue;
                }
                out.push(Token::Function(input[start..at].to_ascii_lowercase()));
            }
            _ => return None,
        }
    }
    Some(out)
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.at)
    }
    fn take(&mut self) -> Option<&'a Token> {
        let token = self.peek()?;
        self.at += 1;
        Some(token)
    }
    fn expression(&mut self) -> Option<Number> {
        let mut value = self.term()?;
        loop {
            let (add, spaced) = match self.peek() {
                Some(Token::Plus { spaced }) => (true, *spaced),
                Some(Token::Minus { spaced }) => (false, *spaced),
                _ => break,
            };
            if !spaced {
                return None;
            }
            self.take()?;
            let right = self.term()?;
            value = math_value(value, right, if add { '+' } else { '-' })?;
        }
        Some(value)
    }
    fn term(&mut self) -> Option<Number> {
        let mut value = self.factor()?;
        loop {
            let multiply = match self.peek() {
                Some(Token::Star) => true,
                Some(Token::Slash) => false,
                _ => break,
            };
            self.take()?;
            let right = self.factor()?;
            value = math_value(value, right, if multiply { '*' } else { '/' })?;
        }
        Some(value)
    }
    fn factor(&mut self) -> Option<Number> {
        match self.take()? {
            Token::Number(value) => Some(*value),
            Token::Plus { .. } => self.factor(),
            Token::Minus { .. } => {
                let value = self.factor()?;
                negate(value)
            }
            Token::LeftParen => {
                let value = self.expression()?;
                matches!(self.take(), Some(Token::RightParen)).then_some(value)
            }
            Token::Function(name) => {
                let name = name.clone();
                let value = self.function(&name)?;
                Some(value)
            }
            _ => None,
        }
    }
    fn arguments(&mut self) -> Option<Vec<Number>> {
        let mut args = Vec::new();
        loop {
            args.push(self.expression()?);
            match self.take() {
                Some(Token::Comma) => {}
                Some(Token::RightParen) => return Some(args),
                _ => return None,
            }
        }
    }
    fn function(&mut self, name: &str) -> Option<Number> {
        if !matches!(self.take(), Some(Token::LeftParen)) {
            return None;
        }
        match name {
            "calc" => {
                let value = self.expression()?;
                matches!(self.take(), Some(Token::RightParen)).then_some(value)
            }
            "min" | "max" | "clamp" => {
                let args = self.arguments()?;
                let lengths: Option<Vec<(f64, bool)>> = args
                    .iter()
                    .map(|value| match value {
                        Number::Length { px, viewport } => Some((*px, *viewport)),
                        Number::Number(_) => None,
                    })
                    .collect();
                let lengths = lengths?;
                let viewport = lengths.iter().any(|(_, viewport)| *viewport);
                let values = lengths.iter().map(|(px, _)| *px).collect::<Vec<_>>();
                let value = match (name, values.as_slice()) {
                    ("min", [first, rest @ ..]) if !rest.is_empty() => {
                        rest.iter().fold(*first, |a, b| least(a, *b))
                    }
                    ("max", [first, rest @ ..]) if !rest.is_empty() => {
                        rest.iter().fold(*first, |a, b| greatest(a, *b))
                    }
                    ("clamp", [min, preferred, max]) => between(*min, *preferred, *max),
                    _ => return None,
                };
                Some(Number::Length {
                    px: value,
                    viewport,
                })
            }
            _ => None,
        }
    }
}

fn negate(value: Number) -> Option<Number> {
    Some(match value {
        Number::Number(value) => Number::Number(-value),
        Number::Length { px, viewport } => Number::Length { px: -px, viewport },
    })
}

fn math_value(left: Number, right: Number, operator: char) -> Option<Number> {
    use Number as N;
    match (left, right, operator) {
        (N::Number(a), N::Number(b), '+') => Some(N::Number(a + b)),
        (N::Number(a), N::Number(b), '-') => Some(N::Number(a - b)),
        (N::Number(a), N::Number(b), '*') => Some(N::Number(a * b)),
        (N::Number(a), N::Number(b), '/') => Some(N::Number(a / b)),
        (
            N::Length {
                px: a,
                viewport: av,
            },
            N::Length {
                px: b,
                viewport: bv,
            },
            '+',
        ) => Some(N::Length {
            px: a + b,
            viewport: av || bv,
        }),
        (
            N::Length {
                px: a,
                viewport: av,
            },
            N::Length {
                px: b,
                viewport: bv,
            },
            '-',
        ) => Some(N::Length {
            px: a - b,
            viewport: av || bv,
        }),
        (N::Length { px, viewport }, N::Number(factor), '*')
        | (N::Number(factor), N::Length { px, viewport }, '*') => Some(N::Length {
            px: px * factor,
            viewport,
        }),
        (N::Length { px, viewport }, N::Number(divisor), '/') => Some(N::Length {
            px: px / divisor,
            viewport,
        }),
        _ => None,
    }
}

fn canonical_px(value: f64) -> f64 {
    let integer = value.round();
    if (value - integer).abs() < 1e-9 {
        integer
    } else {
        (value * 1e9).round() / 1e9
    }
}

fn declaration_value_text(text: &str) -> &str {
    let mut value = text.trim().trim_end_matches(';').trim();
    if let Some((property, rest)) = value.split_once(':')
        && !property.trim().is_empty()
        && property
            .trim()
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        value = rest.trim();
    }
    value
        .strip_suffix("!important")
        .map(str::trim)
        .unwrap_or(value)
}

fn parse_math_length(text: &str, frame: Frame) -> Option<(f64, bool, bool)> {
    let viewport = frame.viewport;
    let (substituted, used_environment) = match crate::environment::substitute_environment_variables(
        declaration_value_text(text),
        frame.safe_area,
    ) {
        EnvironmentSubstitution::Value {
            text,
            used_environment,
        } => (text, used_environment),
        EnvironmentSubstitution::Invalid | EnvironmentSubstitution::Unknown => return None,
    };
    let tokens = tokenize(&substituted, viewport)?;
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
    };
    let value = parser.expression()?;
    if parser.at != tokens.len() {
        return None;
    }
    match value {
        Number::Length { px, viewport } => Some((
            canonical_px(result_within(px, LENGTH_LIMIT)),
            viewport,
            used_environment,
        )),
        Number::Number(_) => None,
    }
}

fn length_px(length: &sm::Length, viewport: Basis) -> Option<(f64, bool, bool)> {
    let (scale, viewport_unit) = unit_scale(
        match length.unit {
            sm::LengthUnit::Px => "px",
            sm::LengthUnit::Rem => "rem",
            sm::LengthUnit::Vw => "vw",
            sm::LengthUnit::Vh => "vh",
            sm::LengthUnit::Svw => "svw",
            sm::LengthUnit::Svh => "svh",
            sm::LengthUnit::Lvw => "lvw",
            sm::LengthUnit::Lvh => "lvh",
            sm::LengthUnit::Dvw => "dvw",
            sm::LengthUnit::Dvh => "dvh",
            sm::LengthUnit::Vmin => "vmin",
            sm::LengthUnit::Vmax => "vmax",
            _ => return None,
        },
        viewport,
    )?;
    Some((canonical_px(length.value * scale), viewport_unit, false))
}

fn typed_length_px(value: &sm::StyleValue, viewport: Basis) -> Option<(f64, bool, bool)> {
    match value {
        sm::StyleValue::Length { value, unit } => length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            viewport,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let (min, min_viewport, _) = length_px(min, viewport)?;
            let (preferred, preferred_viewport, _) = length_px(preferred, viewport)?;
            let (max, max_viewport, _) = length_px(max, viewport)?;
            Some((
                between(min, preferred, max),
                min_viewport || preferred_viewport || max_viewport,
                false,
            ))
        }
        _ => None,
    }
}

fn resolve_declaration(declaration: &mut sm::StyleDeclaration, frame: Frame) -> bool {
    let resolved = match &declaration.value {
        sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. } => {
            typed_length_px(&declaration.value, frame.viewport)
        }
        sm::StyleValue::Unresolved {
            text, refinement, ..
        } => refinement
            .as_deref()
            .and_then(|value| typed_length_px(value, frame.viewport))
            .or_else(|| parse_math_length(text, frame))
            .or_else(|| parse_math_length(&declaration.from.text, frame)),
        _ => None,
    };
    let Some((px, viewport_dependent, environment_dependent)) = resolved else {
        return false;
    };
    if !viewport_dependent && !environment_dependent {
        return false;
    }
    let replacement = sm::StyleValue::Length {
        value: px,
        unit: sm::LengthUnit::Px,
    };
    if !sm::accepts_style_value(declaration.property, &replacement) {
        return false;
    }
    declaration.value = replacement;
    declaration.provenance = Some(if environment_dependent {
        sm::StyleDeclarationProvenance::Environment
    } else {
        sm::StyleDeclarationProvenance::Viewport
    });
    declaration.cascade = None;
    true
}

fn resolve_declarations(declarations: &mut [sm::StyleDeclaration], frame: Frame) -> u64 {
    let mut count = 0;
    for declaration in declarations {
        if resolve_declaration(declaration, frame) {
            count += 1;
        }
    }
    count
}

fn resolve_node(node: &mut sm::Node, frame: Frame) -> u64 {
    match node {
        sm::Node::Element(element) => {
            let mut count = resolve_declarations(&mut element.style, frame);
            for child in &mut element.children {
                count += resolve_node(child, frame);
            }
            count
        }
        sm::Node::Layer(layer) => {
            let mut count = resolve_declarations(&mut layer.style, frame);
            for child in &mut layer.children {
                count += resolve_node(child, frame);
            }
            count
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter_mut()
            .map(|child| resolve_node(child, frame))
            .sum(),
        sm::Node::Instance(instance) => instance
            .children
            .iter_mut()
            .map(|child| resolve_node(child, frame))
            .sum(),
        sm::Node::Branch(branch) => branch
            .arms
            .iter_mut()
            .flat_map(|arm| arm.children.iter_mut())
            .map(|child| resolve_node(child, frame))
            .sum(),
        sm::Node::List(list) => list
            .children
            .iter_mut()
            .map(|child| resolve_node(child, frame))
            .sum(),
        sm::Node::RenderFunction(function) => function
            .children
            .iter_mut()
            .map(|child| resolve_node(child, frame))
            .sum(),
        sm::Node::CreateElement(create) => create
            .children
            .iter_mut()
            .map(|child| resolve_node(child, frame))
            .sum(),
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => 0,
    }
}

/// The screen lengths resolve against: the viewport and the safe-area insets that
/// `env(safe-area-inset-*)` reads.
#[derive(Clone, Copy)]
struct Frame {
    viewport: Basis,
    safe_area: sm::SafeAreaInsets,
}

/// Resolve viewport-dependent length values in the expanded artifact. Values that do not
/// use a viewport unit keep their source form; without a viewport nothing is changed.
/// Without a proven `gutter`, layout says which lengths depend on it.
pub(crate) fn resolve_viewport_lengths(
    model: &mut sm::SourceModel,
    viewport: Option<Viewport>,
    gutter: PageGutter,
    root_font_size: Option<f64>,
    safe_area: sm::SafeAreaInsets,
) -> u64 {
    let Some(viewport) = viewport else {
        return 0;
    };
    // This is the final length pass, after the executed document may have
    // established a new rem basis. Keep the viewport used by the cascade
    // unchanged for the document element's own font-size.
    let basis = |root_font_size| Basis {
        width: gutter.length_width(viewport),
        height: viewport.height,
        root_font_size,
    };
    let own_font = basis(viewport.initial_font_size);
    let frame = Frame {
        viewport: basis(root_font_size.unwrap_or(viewport.initial_font_size)),
        safe_area,
    };
    let mut count = 0;
    for component in &mut model.components {
        count += resolve_node(&mut component.root, frame);
    }
    if let Some(document) = &mut model.document_style {
        if let Some(root) = &mut document.root {
            for declaration in &mut root.style {
                let basis = if declaration.property == sm::StyleProperty::FontSize {
                    Frame {
                        viewport: own_font,
                        ..frame
                    }
                } else {
                    frame
                };
                count += u64::from(resolve_declaration(declaration, basis));
            }
        }
        if let Some(body) = &mut document.body {
            count += resolve_declarations(&mut body.style, frame);
        }
        for classes in document.display_classes.values_mut() {
            for class in classes {
                count += resolve_declarations(std::slice::from_mut(&mut class.declaration), frame);
            }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(viewport: Viewport) -> Frame {
        Frame {
            viewport: Basis {
                width: Some(viewport.width),
                height: viewport.height,
                root_font_size: viewport.initial_font_size,
            },
            safe_area: sm::SafeAreaInsets::default(),
        }
    }

    const VIEWPORT: Viewport = Viewport {
        width: 1440.0,
        height: Some(920.0),
        initial_font_size: 13.0,
        color_scheme: None,
        media: crate::MediaEnvironment {
            screen_size: None,
            hover: dui_core::source_model::MediaHover::Hover,
            pointer: dui_core::source_model::MediaPointer::Fine,
            prefers_reduced_motion: dui_core::source_model::MediaReducedMotion::NoPreference,
            prefers_contrast: dui_core::source_model::MediaContrast::NoPreference,
            forced_colors: dui_core::source_model::MediaForcedColors::None,
            prefers_color_scheme: None,
        },
    };

    fn px(text: &str) -> Option<f64> {
        parse_math_length(text, frame(VIEWPORT)).map(|(px, _, _)| px)
    }

    #[test]
    fn parses_viewport_units_and_math() {
        assert_eq!(px("100vh"), Some(920.0));
        assert_eq!(px("100svh"), Some(920.0));
        assert_eq!(px("100lvh"), Some(920.0));
        assert_eq!(px("100dvh"), Some(920.0));
        assert_eq!(px("50vw"), Some(720.0));
        assert_eq!(px("50svw"), Some(720.0));
        assert_eq!(px("50lvw"), Some(720.0));
        assert_eq!(px("50dvw"), Some(720.0));
        assert_eq!(px("100vmin"), Some(920.0));
        assert_eq!(px("100vmax"), Some(1440.0));
        assert_eq!(px("2rem"), Some(26.0));
        assert_eq!(px("min(60dvh, 520px)"), Some(520.0));
        assert_eq!(px("max(60dvh, 520px)"), Some(552.0));
        assert_eq!(px("clamp(60px, 12vw, 150px)"), Some(150.0));
        assert_eq!(px("calc(100dvh - 2rem)"), Some(894.0));
        assert_eq!(px("calc((50vw + 10px) * 2)"), Some(1460.0));
        assert_eq!(px("height:min(60dvh,520px);"), Some(520.0));
        assert_eq!(px("calc(100dvh-10px)"), None);
        assert_eq!(px("calc(100% - 16px)"), None);
    }

    #[test]
    fn environment_lengths_and_math_evaluate_exactly() {
        assert_eq!(px("env(safe-area-inset-top, 8px)"), Some(0.0));
        assert_eq!(px("env(project-safe-pad, 8px)"), Some(8.0));
        assert_eq!(px("env(project-safe-pad)"), None);
        assert_eq!(px("env(keyboard-inset-height, 7px)"), Some(0.0));
        assert_eq!(px("env(keyboard-inset-height)"), Some(0.0));
        assert_eq!(px("calc(8px + env(safe-area-inset-top))"), Some(8.0));
        assert_eq!(
            px("max(1rem, env(safe-area-inset-bottom, 0px))"),
            Some(13.0)
        );
        assert_eq!(
            parse_math_length("env(safe-area-inset-top)", frame(VIEWPORT)),
            Some((0.0, false, true))
        );
    }

    #[test]
    fn missing_height_keeps_height_units_unresolved() {
        let viewport = Viewport {
            height: None,
            ..VIEWPORT
        };
        assert_eq!(parse_math_length("100vh", frame(viewport)), None);
        assert_eq!(
            parse_math_length("50vw", frame(viewport)).map(|(px, _, _)| px),
            Some(720.0)
        );
        assert_eq!(parse_math_length("10vmin", frame(viewport)), None);
    }
}
