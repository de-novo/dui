//! Map static style syntax and retain the source of each unsupported declaration.
pub(crate) mod built;
pub(crate) mod cascade;
pub(crate) mod directives;
pub(crate) mod document;
mod fill;
pub(crate) mod modules;
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

fn with_alpha(value: &str, fraction: f64) -> Option<V> {
    if !(0.0..=1.0).contains(&fraction) {
        return None;
    }
    let alpha = match value.len() {
        7 => 255,
        9 => u8::from_str_radix(&value[7..], 16).ok()?,
        _ => return None,
    };
    Some(V::Color {
        value: format!(
            "{}{:02x}",
            &value[..7],
            (f64::from(alpha) * fraction).round() as u8
        ),
    })
}

pub(crate) fn color(s: &str) -> Option<V> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let hex = match h.len() {
            3 | 4 => h.chars().flat_map(|c| [c, c]).collect(),
            6 | 8 => h.to_owned(),
            _ => return None,
        };
        return Some(V::Color {
            value: format!("#{}", hex.to_ascii_lowercase()),
        });
    }
    oklch_color(s)
}

fn oklch_color(s: &str) -> Option<V> {
    let inner = s.strip_prefix("oklch(")?.strip_suffix(')')?;
    let mut alpha_parts = inner.split('/');
    let color_part = alpha_parts.next()?;
    let alpha = match alpha_parts.next().map(str::trim) {
        None => 1.,
        Some(raw) if raw.ends_with('%') => raw.strip_suffix('%')?.parse::<f64>().ok()? / 100.,
        Some(raw) => raw.parse::<f64>().ok()?,
    };
    if alpha_parts.next().is_some() || !(0.0..=1.0).contains(&alpha) {
        return None;
    }
    let mut parts = color_part.split_ascii_whitespace();
    let raw_l = parts.next()?;
    let lightness = if let Some(percent) = raw_l.strip_suffix('%') {
        percent.parse::<f64>().ok()? / 100.
    } else {
        raw_l.parse::<f64>().ok()?
    };
    let chroma = parts.next()?.parse::<f64>().ok()?;
    let hue = parts
        .next()?
        .trim_end_matches("deg")
        .parse::<f64>()
        .ok()?
        .to_radians();
    let a = chroma * hue.cos();
    let b = chroma * hue.sin();
    let l = (lightness + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (lightness - 0.1055613458 * a - 0.0638541729 * b).powi(3);
    let ss = (lightness - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let linear = [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * ss,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * ss,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * ss,
    ];
    let mut hex = String::from("#");
    for channel in linear {
        let gamma = if channel <= 0.0031308 {
            12.92 * channel
        } else {
            1.055 * channel.powf(1. / 2.4) - 0.055
        };
        hex.push_str(&format!(
            "{:02x}",
            (gamma.clamp(0., 1.) * 255.).round() as u8
        ));
    }
    if alpha < 1. {
        hex.push_str(&format!("{:02x}", (alpha * 255.).round() as u8));
    }
    Some(V::Color { value: hex })
}
fn numeric_length(s: &str) -> Option<m::Length> {
    let s = s.trim();
    if s == "0" {
        return Some(m::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    for (suffix, unit) in [
        ("svw", m::LengthUnit::Svw),
        ("svh", m::LengthUnit::Svh),
        ("lvw", m::LengthUnit::Lvw),
        ("lvh", m::LengthUnit::Lvh),
        ("dvw", m::LengthUnit::Dvw),
        ("dvh", m::LengthUnit::Dvh),
        ("vmin", m::LengthUnit::Vmin),
        ("vmax", m::LengthUnit::Vmax),
        ("vw", m::LengthUnit::Vw),
        ("vh", m::LengthUnit::Vh),
        ("rem", m::LengthUnit::Rem),
        ("em", m::LengthUnit::Em),
        ("px", m::LengthUnit::Px),
        ("%", m::LengthUnit::Percent),
    ] {
        if let Some(value) = s
            .strip_suffix(suffix)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|n| n.is_finite())
        {
            return Some(m::Length { value, unit });
        }
    }
    None
}

// Parse a bounded clamp() of three literal lengths. Nested or calculated expressions stay unsupported.
fn clamp_length(s: &str) -> Option<V> {
    let inner = s.trim().strip_prefix("clamp(")?.strip_suffix(')')?;
    let parts: Vec<_> = inner.split(',').collect();
    let [min, preferred, max] = parts.as_slice() else {
        return None;
    };
    Some(V::Clamp {
        min: numeric_length(min)?,
        preferred: numeric_length(preferred)?,
        max: numeric_length(max)?,
    })
}

fn length(s: &str) -> Option<V> {
    if s.trim_start().starts_with("clamp(") {
        return clamp_length(s);
    }
    numeric_length(s).map(|length| V::Length {
        value: length.value,
        unit: length.unit,
    })
}

fn viewport_unit(unit: m::LengthUnit) -> bool {
    matches!(
        unit,
        m::LengthUnit::Vw
            | m::LengthUnit::Vh
            | m::LengthUnit::Svw
            | m::LengthUnit::Svh
            | m::LengthUnit::Lvw
            | m::LengthUnit::Lvh
            | m::LengthUnit::Dvw
            | m::LengthUnit::Dvh
            | m::LengthUnit::Vmin
            | m::LengthUnit::Vmax
    )
}

fn needs_refinement(value: &V) -> bool {
    match value {
        V::Length { unit, .. } => viewport_unit(*unit),
        V::Clamp { .. } => true,
        V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => false,
    }
}

// New v1 value shapes stay optional refinements beside the unresolved fallback so
// consumers written before the shapes existed keep the fallback they already handled.
pub(crate) fn export_value(value: V, text: &str) -> V {
    if !needs_refinement(&value) {
        return value;
    }
    V::Unresolved {
        text: text.into(),
        reason: "Viewport or clamp length is only available as a typed refinement".into(),
        refinement: Some(Box::new(value)),
    }
}

/// Split a CSS component value on whitespace, keeping parenthesized calc()/var() contents intact.
pub(super) fn css_components(raw: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, c) in raw.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            c if c.is_whitespace() && depth == 0 => {
                if let Some(first) = start.take() {
                    parts.push(&raw[first..index]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(index);
                }
            }
        }
    }
    if depth != 0 {
        return None;
    }
    if let Some(first) = start {
        parts.push(&raw[first..]);
    }
    Some(parts)
}

fn grid_track(raw: &str) -> Option<m::GridTrack> {
    let raw = raw.trim();
    if let Some(inner) = raw
        .strip_prefix("minmax(")
        .and_then(|inner| inner.strip_suffix(')'))
    {
        let (min, max) = inner.split_once(',')?;
        return Some(m::GridTrack::MinMax(m::MinMaxTrack {
            min: Box::new(grid_track(min)?),
            max: Box::new(grid_track(max)?),
        }));
    }
    if raw.eq_ignore_ascii_case("auto") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::Auto));
    }
    if raw.eq_ignore_ascii_case("min-content") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MinContent));
    }
    if raw.eq_ignore_ascii_case("max-content") {
        return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MaxContent));
    }
    if let Some(fraction) = raw.strip_suffix("fr") {
        let fr = fraction.parse::<f64>().ok()?;
        return (fr.is_finite() && fr >= 0.)
            .then_some(m::GridTrack::Fraction(m::FractionTrack { fr }));
    }
    let length = numeric_length(raw)?;
    (length.value >= 0.).then_some(m::GridTrack::Length(length))
}

pub(super) fn grid_tracks(raw: &str) -> Option<V> {
    let parts = css_components(raw.trim())?;
    if parts.is_empty() {
        return None;
    }
    Some(V::Tracks {
        tracks: parts
            .into_iter()
            .map(grid_track)
            .collect::<Option<Vec<_>>>()?,
    })
}

pub(super) fn grid_line_value(raw: &str, allow_negative: bool) -> Option<V> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("auto") || raw.eq_ignore_ascii_case("inherit") {
        return Some(V::Keyword {
            value: raw.to_ascii_lowercase(),
        });
    }
    let line = raw.parse::<i32>().ok()?;
    if line == 0 || (!allow_negative && line < 0) {
        return None;
    }
    Some(V::Number {
        value: f64::from(line),
    })
}

pub(super) fn grid_area_lines(raw: &str) -> Option<[&str; 4]> {
    if !raw.contains('/') {
        return None;
    }
    let mut parts = raw.split('/').map(str::trim);
    let row_start = parts.next().filter(|part| !part.is_empty())?;
    let column_start = parts.next().filter(|part| !part.is_empty())?;
    let row_end = parts.next().unwrap_or("auto");
    let column_end = parts.next().unwrap_or("auto");
    if parts.next().is_some() || row_end.is_empty() || column_end.is_empty() {
        return None;
    }
    Some([row_start, column_start, row_end, column_end])
}

/// Parse the bounded two-dimensional CSS `translate` property into the model transform value.

pub(super) fn transform_origin(raw: &str) -> Option<(V, V)> {
    let parts = raw.split_ascii_whitespace().collect::<Vec<_>>();
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let length_value = |part: &str| {
        numeric_length(part).map(|length| V::Length {
            value: length.value,
            unit: length.unit,
        })
    };
    let center = || V::Length {
        value: 50.0,
        unit: m::LengthUnit::Percent,
    };
    let horizontal = |part: &str| match part {
        "left" => Some(V::Length {
            value: 0.0,
            unit: m::LengthUnit::Percent,
        }),
        "right" => Some(V::Length {
            value: 100.0,
            unit: m::LengthUnit::Percent,
        }),
        "center" => Some(center()),
        _ => length_value(part),
    };
    let vertical = |part: &str| match part {
        "top" => Some(V::Length {
            value: 0.0,
            unit: m::LengthUnit::Percent,
        }),
        "bottom" => Some(V::Length {
            value: 100.0,
            unit: m::LengthUnit::Percent,
        }),
        "center" => Some(center()),
        _ => length_value(part),
    };
    match parts.as_slice() {
        [x] => Some((horizontal(x)?, center())),
        [x, y] => Some((horizontal(x)?, vertical(y)?)),
        _ => None,
    }
}

pub(super) fn translate_value(
    raw: &str,
    parse_length: impl Fn(&str) -> Option<m::Length>,
) -> Option<V> {
    let parts = css_components(raw.trim())?;
    let zero = || m::Length {
        value: 0.,
        unit: m::LengthUnit::Px,
    };
    let (x, y) = match parts.as_slice() {
        [x] => (parse_length(x)?, zero()),
        [x, y] => (parse_length(x)?, parse_length(y)?),
        _ => return None,
    };
    Some(V::Transforms {
        operations: vec![m::TransformOperation::Translate(m::TranslateOperation {
            translate: m::TranslateAxes { x, y },
        })],
    })
}

pub(crate) fn nonnegative_length(value: &V) -> bool {
    match value {
        V::Length { value, .. } => *value >= 0.,
        V::Clamp {
            min,
            preferred,
            max,
        } => min.value >= 0. && preferred.value >= 0. && max.value >= 0.,
        _ => false,
    }
}
fn letter_spacing(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.parse::<f64>().ok() == Some(0.) {
        return Some(V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    length(raw)
}

fn line_height(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if let Ok(value) = raw.parse::<f64>() {
        return (value.is_finite() && value >= 0.).then_some(V::Number { value });
    }
    length(raw).filter(nonnegative_length)
}

fn size_property(name: &str) -> Option<P> {
    Some(match name {
        "width" => P::Width,
        "height" => P::Height,
        "border-width" => P::BorderWidth,
        "min-width" => P::MinWidth,
        "max-width" => P::MaxWidth,
        "min-height" => P::MinHeight,
        "max-height" => P::MaxHeight,
        _ => return None,
    })
}
fn size_value(property: P, raw: &str) -> Option<V> {
    let raw = raw.trim();
    if property == P::BorderWidth {
        return uniform_length(raw, 4, false);
    }
    if raw.eq_ignore_ascii_case("fit-content") && matches!(property, P::Width | P::Height) {
        return Some(V::Keyword {
            value: "fit".into(),
        });
    }
    if raw.eq_ignore_ascii_case("auto") && !matches!(property, P::MaxWidth | P::MaxHeight) {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    if raw.parse::<f64>().ok() == Some(0.) {
        return Some(V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    length(raw).filter(nonnegative_length)
}
fn grow_factor(raw: &str) -> Option<V> {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
        .map(|value| V::Number { value })
}

// A scalar model property can preserve shorthand only if all sides agree.
fn uniform_length(raw: &str, max_values: usize, allow_percent: bool) -> Option<V> {
    let parse = |word: &str| {
        if word.parse::<f64>().ok() == Some(0.) {
            return Some(V::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            });
        }
        length(word).filter(|v| {
            nonnegative_length(v)
                && (allow_percent
                    || !matches!(v, V::Length { unit, .. } if *unit == m::LengthUnit::Percent))
        })
    };
    let mut words = raw.split_ascii_whitespace();
    let first = parse(words.next()?)?;
    for (index, word) in words.enumerate() {
        if index + 1 >= max_values || parse(word)? != first {
            return None;
        }
    }
    Some(first)
}

fn uniform_gap(raw: &str) -> Option<V> {
    uniform_length(raw, 2, true)
}

pub fn theme(f: &File) -> Vec<m::Token> {
    let mut tokens = BTreeMap::new();
    let mut pending = vec![f.tree.root_node()];
    let mut nodes = Vec::new();
    while let Some(node) = pending.pop() {
        nodes.push(node);
        pending.extend(children(node));
    }
    for decl in nodes.into_iter().filter(|n| n.kind() == "declaration") {
        let parts = children(decl);
        let [name, value, rest @ ..] = parts.as_slice() else {
            continue;
        };
        let name = f.text(*name);
        if !name.starts_with("--") {
            continue;
        }
        let val = &f.src[value.start_byte()..rest.last().unwrap_or(value).end_byte()];
        let group = if name.starts_with("--color-") || color(val).is_some() {
            m::TokenGroup::Color
        } else if name == "--spacing" || name.starts_with("--spacing-") {
            m::TokenGroup::Spacing
        } else if name.starts_with("--radius") {
            m::TokenGroup::Radius
        } else {
            continue;
        };
        let parsed = if group == m::TokenGroup::Color {
            color(val)
        } else if group == m::TokenGroup::Spacing && val.parse::<f64>().ok() == Some(0.) {
            Some(V::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            })
        } else {
            length(val)
        };
        let value = parsed
            .map(|value| export_value(value, val))
            .unwrap_or_else(|| V::Unresolved {
                text: val.into(),
                reason: "Unsupported theme value".into(),
                refinement: None,
            });
        tokens.insert(
            name.to_owned(),
            m::Token {
                id: format!("{}#{name}", f.path),
                name: name.into(),
                group,
                value,
                modes: Default::default(),
                syntax: m::StyleSyntax::Theme,
                location: Some(f.loc(decl)),
                package: None,
            },
        );
    }
    resolve_aliases(&mut tokens);
    tokens.into_values().collect()
}
// Resolve only single-argument var() references inside one parsed @theme stylesheet.
// Cache the terminal value, but keep the immediate target ID for consumers editing tokens.
fn resolve_aliases(tokens: &mut BTreeMap<String, m::Token>) {
    let mut links = BTreeMap::new();
    for (name, token) in tokens.iter() {
        let V::Unresolved { text, .. } = &token.value else {
            continue;
        };
        let Some(target) = text
            .strip_prefix("var(")
            .and_then(|s| s.strip_suffix(')'))
            .map(str::trim)
        else {
            continue;
        };
        if let Some(other) = tokens.get(target)
            && other.group == token.group
        {
            links.insert(name.clone(), target.to_owned());
        }
    }
    let mut resolved: BTreeMap<String, Option<V>> = BTreeMap::new();
    for start in links.keys() {
        let mut seen = BTreeSet::new();
        let mut current = start;
        let terminal = loop {
            if let Some(cached) = resolved.get(current) {
                break cached.clone();
            }
            let Some(next) = links.get(current) else {
                break tokens.get(current).and_then(|t| match &t.value {
                    v @ (V::Color { .. } | V::Length { .. } | V::Clamp { .. }) => Some(v.clone()),
                    V::Number { .. }
                    | V::Keyword { .. }
                    | V::Tracks { .. }
                    | V::Transforms { .. }
                    | V::FillLayers { .. }
                    | V::Token { .. }
                    | V::Unresolved { .. } => None,
                });
            };
            if !seen.insert(current.clone()) {
                break None;
            }
            current = next;
        };
        for name in seen {
            resolved.insert(name, terminal.clone());
        }
    }
    for (name, target) in links {
        if let Some(Some(value)) = resolved.remove(&name) {
            let id = tokens[&target].id.clone();
            if let Some(token) = tokens.get_mut(&name) {
                token.value = V::Token {
                    token: id,
                    resolved: Some(Box::new(value)),
                };
            }
        }
    }
}
const PADDING: &[P] = &[
    P::PaddingTop,
    P::PaddingEnd,
    P::PaddingBottom,
    P::PaddingStart,
];
// Both spellings use CSS property names here. Start/end stay logical, including in RTL.
fn spacing(name: &str) -> Option<&'static [P]> {
    Some(match name {
        "padding" => PADDING,
        "padding-inline" => &[P::PaddingStart, P::PaddingEnd],
        "padding-block" => &[P::PaddingTop, P::PaddingBottom],
        "padding-top" => &[P::PaddingTop],
        "padding-bottom" => &[P::PaddingBottom],
        "padding-inline-start" => &[P::PaddingStart],
        "padding-inline-end" => &[P::PaddingEnd],
        "margin" => &[P::MarginTop, P::MarginEnd, P::MarginBottom, P::MarginStart],
        "margin-inline" => &[P::MarginStart, P::MarginEnd],
        "margin-block" => &[P::MarginTop, P::MarginBottom],
        "margin-top" => &[P::MarginTop],
        "margin-bottom" => &[P::MarginBottom],
        "margin-inline-start" => &[P::MarginStart],
        "margin-inline-end" => &[P::MarginEnd],
        _ => return None,
    })
}

fn spacing_value(name: &str, raw: &str) -> Option<V> {
    if name.starts_with("margin") && raw == "auto" {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    let value = if raw == "0" {
        V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        }
    } else {
        length(raw)?
    };
    if name.starts_with("padding") && !nonnegative_length(&value) {
        return None;
    }
    Some(value)
}

// Physical left/right only have a direction-independent logical mapping when equal.
fn shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    if name == "transform-origin" {
        let (x, y) = transform_origin(raw)?;
        return Some(vec![(P::TransformOriginX, x), (P::TransformOriginY, y)]);
    }
    if matches!(
        name,
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block"
    ) && raw.trim().starts_with("calc(")
        && raw.trim().ends_with(')')
    {
        let value = spacing_value(name, raw.trim())?;
        return Some(
            spacing(name)?
                .iter()
                .copied()
                .map(|p| (p, value.clone()))
                .collect(),
        );
    }
    if matches!(
        name,
        "padding-inline" | "margin-inline" | "padding-block" | "margin-block"
    ) {
        let mut words = raw.split_ascii_whitespace();
        let start = spacing_value(name, words.next()?)?;
        let end = match words.next() {
            Some(word) => spacing_value(name, word)?,
            None => start.clone(),
        };
        if words.next().is_some() {
            return None;
        }
        return Some(spacing(name)?.iter().copied().zip([start, end]).collect());
    }
    if !matches!(name, "margin" | "padding") {
        return None;
    }
    let values: Vec<_> = raw
        .split_ascii_whitespace()
        .map(|word| spacing_value(name, word))
        .collect::<Option<_>>()?;
    let sides = match values.as_slice() {
        [vertical, horizontal] => [vertical, horizontal, vertical, horizontal],
        [top, horizontal, bottom] => [top, horizontal, bottom, horizontal],
        [top, right, bottom, left] if right == left => [top, right, bottom, left],
        _ => return None,
    };
    Some(
        spacing(name)?
            .iter()
            .copied()
            .zip(sides.into_iter().cloned())
            .collect(),
    )
}
fn scaled_spacing(class: &str, step: u16, tokens: &[m::Token]) -> V {
    let mut bases = tokens.iter().filter(|token| token.name == "--spacing");
    let scale = f64::from(step);
    let Some(base) = bases.next() else {
        return V::Length {
            value: scale / 4.,
            unit: m::LengthUnit::Rem,
        };
    };
    let length = if let V::Token { resolved, .. } = &base.value {
        resolved.as_deref()
    } else {
        Some(&base.value)
    };
    if bases.next().is_none()
        && let Some(V::Length { value, unit }) = length
        && (value * scale).is_finite()
    {
        return V::Length {
            value: value * scale,
            unit: *unit,
        };
    }
    V::Unresolved {
        text: class.into(),
        reason: "Cannot resolve the --spacing scale".into(),
        refinement: None,
    }
}

fn token_value(token: &m::Token) -> V {
    V::Token {
        token: token.id.clone(),
        resolved: match &token.value {
            V::Token { resolved, .. } => resolved.clone(),
            V::Unresolved { .. } => None,
            value @ (V::Length { .. }
            | V::Clamp { .. }
            | V::Color { .. }
            | V::Number { .. }
            | V::Keyword { .. }
            | V::Tracks { .. }
            | V::Transforms { .. }
            | V::FillLayers { .. }) => Some(Box::new(value.clone())),
        },
    }
}

fn unique_token<'a>(tokens: &'a [m::Token], name: &str) -> Option<&'a m::Token> {
    let mut matches = tokens.iter().filter(|t| t.name == name);
    let token = matches.next()?;
    matches.next().is_none().then_some(token)
}

fn utility_length(key: &str, tokens: &[m::Token]) -> Option<V> {
    match key {
        "full" => {
            return Some(V::Length {
                value: 100.,
                unit: m::LengthUnit::Percent,
            });
        }
        "svh" => {
            return Some(V::Length {
                value: 100.,
                unit: m::LengthUnit::Svh,
            });
        }
        "vh" => {
            return Some(V::Length {
                value: 100.,
                unit: m::LengthUnit::Vh,
            });
        }
        "auto" => {
            return Some(V::Keyword {
                value: "auto".into(),
            });
        }
        _ => {}
    }
    if let Some(raw) = key.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        return length(&raw.replace('_', " "));
    }
    let step = key
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)?;
    Some(scaled_spacing(key, step as u16, tokens))
}

fn tailwind_alignment(s: &str) -> Option<(Vec<P>, V)> {
    let keyword = |value: &str| V::Keyword {
        value: value.into(),
    };
    let one = |property, value| Some((vec![property], keyword(value)));
    let two = |a, b, value| Some((vec![a, b], keyword(value)));
    let part = s.strip_prefix("items-");
    if let Some(key) = part {
        return match key {
            "start" | "end" | "center" | "stretch" | "baseline" => one(P::AlignItems, key),
            _ => None,
        };
    }
    if let Some(key) = s.strip_prefix("justify-items-") {
        return match key {
            "start" | "end" | "center" | "stretch" | "baseline" => one(P::JustifyItems, key),
            _ => None,
        };
    }
    if let Some(key) = s.strip_prefix("justify-self-") {
        return match key {
            "auto" | "start" | "end" | "center" | "stretch" | "baseline" => {
                one(P::JustifySelf, key)
            }
            _ => None,
        };
    }
    if let Some(key) = s.strip_prefix("self-") {
        return match key {
            "auto" | "start" | "end" | "center" | "stretch" | "baseline" => one(P::AlignSelf, key),
            _ => None,
        };
    }
    if let Some(key) = s.strip_prefix("content-") {
        let value = match key {
            "start" | "end" | "center" | "stretch" | "baseline" => key,
            "between" => "spaceBetween",
            "around" => "spaceAround",
            "evenly" => "spaceEvenly",
            _ => return None,
        };
        return one(P::AlignContent, value);
    }
    if let Some(key) = s.strip_prefix("place-items-") {
        return match key {
            "start" | "end" | "center" | "stretch" | "baseline" => {
                two(P::AlignItems, P::JustifyItems, key)
            }
            _ => None,
        };
    }
    if let Some(key) = s.strip_prefix("place-self-") {
        return match key {
            "auto" | "start" | "end" | "center" | "stretch" | "baseline" => {
                two(P::AlignSelf, P::JustifySelf, key)
            }
            _ => None,
        };
    }
    if let Some(key) = s.strip_prefix("place-content-") {
        let value = match key {
            "start" | "end" | "center" | "stretch" | "baseline" => key,
            "between" => "spaceBetween",
            "around" => "spaceAround",
            "evenly" => "spaceEvenly",
            _ => return None,
        };
        return two(P::AlignContent, P::JustifyContent, value);
    }
    if let Some(key) = s.strip_prefix("justify-") {
        let value = match key {
            "start" | "end" | "center" => key,
            "between" => "spaceBetween",
            "around" => "spaceAround",
            "evenly" => "spaceEvenly",
            _ => return None,
        };
        return one(P::JustifyContent, value);
    }
    None
}

fn classes(s: &str, tokens: &[m::Token]) -> Option<(Vec<P>, V)> {
    if let Some(mapped) = tailwind_alignment(s) {
        return Some(mapped);
    }
    match s {
        "flex" | "flex-row" => {
            return Some((
                vec![P::Direction],
                V::Keyword {
                    value: "row".into(),
                },
            ));
        }
        "inline-flex" => {
            return Some((
                vec![P::Display],
                V::Keyword {
                    value: "inline-flex".into(),
                },
            ));
        }
        "flex-col" => {
            return Some((
                vec![P::Direction],
                V::Keyword {
                    value: "column".into(),
                },
            ));
        }
        "items-center" => {
            return Some((
                vec![P::AlignItems],
                V::Keyword {
                    value: "center".into(),
                },
            ));
        }
        "justify-center" => {
            return Some((
                vec![P::JustifyContent],
                V::Keyword {
                    value: "center".into(),
                },
            ));
        }
        "justify-between" => {
            return Some((
                vec![P::JustifyContent],
                V::Keyword {
                    value: "spaceBetween".into(),
                },
            ));
        }
        "text-center" => {
            return Some((
                vec![P::TextAlign],
                V::Keyword {
                    value: "center".into(),
                },
            ));
        }
        "whitespace-nowrap" => {
            return Some((
                vec![P::WhiteSpace],
                V::Keyword {
                    value: "nowrap".into(),
                },
            ));
        }
        "border" => {
            return Some((
                vec![P::BorderWidth],
                V::Length {
                    value: 1.,
                    unit: m::LengthUnit::Px,
                },
            ));
        }
        "font-bold" => return Some((vec![P::FontWeight], V::Number { value: 700. })),
        "font-medium" => return Some((vec![P::FontWeight], V::Number { value: 500. })),
        "font-normal" => return Some((vec![P::FontWeight], V::Number { value: 400. })),
        "leading-tight" => return Some((vec![P::LineHeight], V::Number { value: 1.25 })),
        "leading-none" => return Some((vec![P::LineHeight], V::Number { value: 1. })),
        "m-auto" => {
            return Some((
                vec![P::MarginTop, P::MarginEnd, P::MarginBottom, P::MarginStart],
                V::Keyword {
                    value: "auto".into(),
                },
            ));
        }
        "mx-auto" => {
            return Some((
                vec![P::MarginStart, P::MarginEnd],
                V::Keyword {
                    value: "auto".into(),
                },
            ));
        }
        _ => {}
    }
    let (prefix, key) = s.split_once('-')?;
    if let Some(props) = match prefix {
        "h" => Some(vec![P::Height]),
        "min-h" if s.starts_with("min-h-") => Some(vec![P::MinHeight]),
        "w" => Some(vec![P::Width]),
        "mt" => Some(vec![P::MarginTop]),
        "mb" => Some(vec![P::MarginBottom]),
        "ms" => Some(vec![P::MarginStart]),
        "me" => Some(vec![P::MarginEnd]),
        _ => None,
    } {
        return utility_length(key, tokens).map(|value| (props, value));
    }
    if prefix == "text" {
        if let Some(raw) = key.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            return length(&raw.replace('_', " ")).map(|value| (vec![P::FontSize], value));
        }
        if key == "sm" {
            return Some((
                vec![P::FontSize],
                V::Length {
                    value: 0.875,
                    unit: m::LengthUnit::Rem,
                },
            ));
        }
    }
    let (props, group): (&[P], &str) = match prefix {
        "gap" => (&[P::Gap], "spacing"),
        "p" => (PADDING, "spacing"),
        "px" => (&[P::PaddingStart, P::PaddingEnd], "spacing"),
        "py" => (&[P::PaddingTop, P::PaddingBottom], "spacing"),
        "text" => (&[P::Color], "color"),
        "bg" => (&[P::Background], "color"),
        "rounded" => (&[P::BorderRadius], "radius"),
        _ => return None,
    };
    if group == "color"
        && let Some((name, opacity)) = key.split_once('/')
    {
        let opacity = opacity.parse::<u8>().ok()?;
        let token = unique_token(tokens, &format!("--color-{name}"))?;
        let value = token_value(token);
        let V::Token {
            resolved: Some(resolved),
            ..
        } = value
        else {
            return None;
        };
        let V::Color { value } = *resolved else {
            return None;
        };
        return Some((props.into(), with_alpha(&value, f64::from(opacity) / 100.)?));
    }
    let name = format!("--{group}-{key}");
    if let Some(token) = unique_token(tokens, &name) {
        return Some((props.into(), token_value(token)));
    }
    if group == "spacing" {
        let step = key.parse::<u16>().ok()?;
        return Some((props.into(), scaled_spacing(s, step, tokens)));
    }
    if group == "radius" {
        if key == "md" {
            if let Some(base) = unique_token(tokens, "--radius") {
                return Some((props.into(), token_value(base)));
            }
        }
        if key == "none" {
            return Some((
                props.into(),
                V::Length {
                    value: 0.,
                    unit: m::LengthUnit::Px,
                },
            ));
        }
    }
    None
}
pub(crate) fn alignment_keyword(name: &str, value: &str) -> Option<&'static str> {
    match (name, value) {
        (
            "align-items" | "justify-items" | "align-self" | "justify-self",
            "start" | "flex-start",
        ) => Some("start"),
        ("align-items" | "justify-items" | "align-self" | "justify-self", "end" | "flex-end") => {
            Some("end")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "center") => {
            Some("center")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "stretch") => {
            Some("stretch")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "baseline") => {
            Some("baseline")
        }
        ("align-self" | "justify-self", "auto") => Some("auto"),
        ("justify-content" | "align-content", "start" | "flex-start") => Some("start"),
        ("justify-content" | "align-content", "end" | "flex-end") => Some("end"),
        ("justify-content" | "align-content", "center") => Some("center"),
        ("align-content", "stretch") => Some("stretch"),
        ("align-content", "baseline") => Some("baseline"),
        ("justify-content" | "align-content", "space-between") => Some("spaceBetween"),
        ("justify-content" | "align-content", "space-around") => Some("spaceAround"),
        ("justify-content" | "align-content", "space-evenly") => Some("spaceEvenly"),
        _ => None,
    }
}

fn flex_keyword(name: &str, literal: Option<&str>, source: &str) -> Option<(Vec<P>, V)> {
    let property = match name {
        "align-items" => P::AlignItems,
        "justify-items" => P::JustifyItems,
        "justify-self" => P::JustifySelf,
        "align-self" => P::AlignSelf,
        "align-content" => P::AlignContent,
        "justify-content" => P::JustifyContent,
        "flex-direction" => P::Direction,
        "flex-wrap" => P::Wrap,
        _ => return None,
    };
    let value = literal.map(str::trim).map(str::to_ascii_lowercase);
    let keyword = match name {
        "flex-direction" => match value.as_deref() {
            Some(v @ ("row" | "column")) => Some(v),
            _ => None,
        },
        "flex-wrap" => match value.as_deref() {
            Some(v @ ("wrap" | "nowrap")) => Some(v),
            _ => None,
        },
        _ => value.as_deref().and_then(|v| alignment_keyword(name, v)),
    };
    let value = match keyword {
        Some(v) => V::Keyword { value: v.into() },
        None => V::Unresolved {
            text: source.into(),
            reason: "Unsupported flex layout value".into(),
            refinement: None,
        },
    };
    Some((vec![property], value))
}

fn unresolved_alignment(raw: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: "Unsupported alignment shorthand value".into(),
        refinement: None,
    }
}

/// Decompose the CSS place-* shorthands. A missing second value repeats the first.
/// Values outside the simple keyword subset stay unresolved on both longhands rather
/// than guessing how multi-keyword baseline or overflow-position grammar splits.
pub(crate) fn alignment_shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    let (first, second) = match name {
        "place-items" => (P::AlignItems, P::JustifyItems),
        "place-self" => (P::AlignSelf, P::JustifySelf),
        "place-content" => (P::AlignContent, P::JustifyContent),
        _ => return None,
    };
    let first_css = match name {
        "place-items" => "align-items",
        "place-self" => "align-self",
        _ => "align-content",
    };
    let second_css = match name {
        "place-items" => "justify-items",
        "place-self" => "justify-self",
        _ => "justify-content",
    };
    let words: Vec<_> = raw.split_ascii_whitespace().collect();
    let parsed = match words.as_slice() {
        [one] => Some((*one, *one)),
        [first_value, second_value] => Some((*first_value, *second_value)),
        _ => None,
    }
    .filter(|(a, b)| {
        alignment_keyword(first_css, a).is_some() && alignment_keyword(second_css, b).is_some()
    });
    if let Some((a, b)) = parsed {
        return Some(vec![
            (
                first,
                V::Keyword {
                    value: alignment_keyword(first_css, a)?.into(),
                },
            ),
            (
                second,
                V::Keyword {
                    value: alignment_keyword(second_css, b)?.into(),
                },
            ),
        ]);
    }
    let unresolved = unresolved_alignment(raw);
    Some(vec![(first, unresolved.clone()), (second, unresolved)])
}

fn css_property_name(name: &str) -> String {
    let mut css_name = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            css_name.push('-');
            css_name.push(c.to_ascii_lowercase());
        } else {
            css_name.push(c);
        }
    }
    css_name
}
fn inline(f: &File, pair: Ast<'_>) -> Option<(Vec<P>, V)> {
    let name = f.name(pair, "key")?;
    let raw = field(pair, "value")?;
    if name == "flexGrow" {
        let source = f.text(raw);
        let value = match unwrap_expr(raw).kind() {
            "string" => crate::literal(f, raw).and_then(|v| grow_factor(v.as_str()?)),
            "number" | "unary_expression" => grow_factor(f.text(unwrap_expr(raw))),
            _ => None,
        }
        .unwrap_or_else(|| V::Unresolved {
            text: source.into(),
            reason: "Expected a nonnegative flex grow factor".into(),
            refinement: None,
        });
        return Some((vec![P::Grow], value));
    }
    // React spells standard CSS properties in camelCase and numeric lengths in logical pixels.
    let css_name = css_property_name(name);
    if let Some(props) = spacing(&css_name) {
        let value = match crate::literal(f, raw) {
            Some(serde_json::Value::String(text)) => spacing_value(&css_name, &text)?,
            _ if matches!(raw.kind(), "number" | "unary_expression") => {
                let n = f.text(raw).parse::<f64>().ok().filter(|v| v.is_finite())?;
                if css_name.starts_with("padding") && n < 0. {
                    return None;
                }
                V::Length {
                    value: n,
                    unit: m::LengthUnit::Px,
                }
            }
            _ => return None,
        };
        return Some((props.to_vec(), value));
    }
    let literal = crate::literal(f, raw);
    if let Some(property) = size_property(&css_name) {
        let value = literal
            .as_ref()
            .and_then(|v| {
                if let Some(n) = v.as_f64().filter(|n| *n >= 0.) {
                    Some(V::Length {
                        value: n,
                        unit: m::LengthUnit::Px,
                    })
                } else {
                    size_value(property, v.as_str()?)
                }
            })
            .unwrap_or_else(|| V::Unresolved {
                text: f.text(raw).into(),
                reason: "Unsupported size value".into(),
                refinement: None,
            });
        return Some((vec![property], value));
    }
    if let Some(parts) = alignment_shorthand(
        &css_name,
        literal.as_ref().and_then(|v| v.as_str()).unwrap_or(""),
    ) {
        return Some((parts.iter().map(|(p, _)| *p).collect(), {
            let first = parts[0].1.clone();
            if parts.iter().all(|(_, value)| *value == first) {
                first
            } else {
                unresolved_alignment(f.text(raw))
            }
        }));
    }
    if let Some(mapped) = flex_keyword(
        &css_name,
        literal.as_ref().and_then(|v| v.as_str()),
        f.text(raw),
    ) {
        return Some(mapped);
    }
    if name == "letterSpacing" {
        let expr = unwrap_expr(raw);
        let value = match expr.kind() {
            "number" | "unary_expression" => f
                .text(expr)
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map(|value| V::Length {
                    value,
                    unit: m::LengthUnit::Px,
                }),
            _ => literal
                .as_ref()
                .and_then(|v| v.as_str())
                .and_then(letter_spacing),
        }
        .unwrap_or_else(|| V::Unresolved {
            text: f.text(raw).into(),
            reason: "Unsupported letter spacing".into(),
            refinement: None,
        });
        return Some((vec![P::LetterSpacing], value));
    }
    if name == "lineHeight" {
        let value = line_height(
            literal
                .as_ref()
                .and_then(|v| v.as_str())
                .unwrap_or(f.text(raw)),
        )
        .unwrap_or_else(|| V::Unresolved {
            text: f.text(raw).into(),
            reason: "Unsupported line height".into(),
            refinement: None,
        });
        return Some((vec![P::LineHeight], value));
    }
    let val = literal?;
    let props = match name {
        "gap" => {
            let value = if let Some(n) = val.as_f64().filter(|n| *n >= 0.) {
                V::Length {
                    value: n,
                    unit: m::LengthUnit::Px,
                }
            } else {
                uniform_gap(val.as_str()?)?
            };
            return Some((vec![P::Gap], value));
        }
        "borderRadius" => vec![P::BorderRadius],
        "fontSize" => vec![P::FontSize],
        "color" | "backgroundColor" => {
            return Some((
                vec![if name == "color" {
                    P::Color
                } else {
                    P::Background
                }],
                color(val.as_str()?)?,
            ));
        }
        "order" => {
            let n = val
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .or_else(|| val.as_str()?.trim().parse::<i32>().ok())?;
            return Some((
                vec![P::Order],
                V::Number {
                    value: f64::from(n),
                },
            ));
        }
        "fontWeight" | "opacity" => {
            return Some((
                vec![if name == "opacity" {
                    P::Opacity
                } else {
                    P::FontWeight
                }],
                V::Number {
                    value: val.as_f64()?,
                },
            ));
        }
        _ => return None,
    };
    let value = if let Some(n) = val.as_f64() {
        V::Length {
            value: n,
            unit: m::LengthUnit::Px,
        }
    } else {
        length(val.as_str()?)?
    };
    Some((props, value))
}
/// Lower one class or inline-style value when its source syntax is already known.
/// JSX attributes call this through `attribute`; package render rules use the same
/// value-level mapping so a delegated intrinsic element does not silently lose style evidence.
pub(crate) fn value_attribute(
    f: &File,
    class: bool,
    value: Option<Ast<'_>>,
    source_text: &str,
    source_location: m::Location,
    tokens: &[m::Token],
    tailwind: bool,
    element: &mut m::Element,
) {
    let syntax = if class {
        m::StyleSyntax::Class
    } else {
        m::StyleSyntax::Inline
    };
    let mut record = |text: &str, location: m::Location, mapped: Option<(Vec<P>, V)>| {
        if let Some((props, value)) = mapped {
            for property in props {
                element.style.push(m::StyleDeclaration {
                    property,
                    value: export_value(value.clone(), text),
                    when: None,
                    provenance: None,
                    cascade: None,
                    from: m::StyleSource {
                        syntax,
                        text: text.into(),
                        location: location.clone(),
                    },
                })
            }
        } else {
            element.unresolved_style.push(m::UnresolvedStyle {
                syntax,
                text: text.into(),
                reason: "Unsupported style syntax".into(),
                location,
            })
        }
    };
    if let Some(value) = value {
        if class && value.kind() == "string" {
            let quoted = f.text(value);
            let mut at = 1;
            for word in quoted[1..quoted.len() - 1].split_whitespace() {
                let offset = at + quoted[at..].find(word).unwrap_or(0);
                let mut loc = f.loc(value);
                let before = &quoted[..offset];
                let lines = before.matches('\n').count() as u32;
                if let Some((_, last)) = before.rsplit_once('\n') {
                    loc.line += lines;
                    loc.column = 1 + last.chars().count() as u32
                } else {
                    loc.column += before.chars().count() as u32
                }
                loc.start += offset as u32;
                loc.end = loc.start + word.len() as u32;
                record(
                    word,
                    loc,
                    if tailwind {
                        classes(word, tokens)
                    } else {
                        None
                    },
                );
                at = offset + word.len();
            }
            return;
        }
        if !class && first(value).is_some() && unwrap_expr(value).kind() == "object" {
            for pair in children(unwrap_expr(value)) {
                let expanded = f.name(pair, "key").and_then(|name| {
                    let val = crate::literal(f, field(pair, "value")?)?;
                    shorthand(&css_property_name(name), val.as_str()?)
                });
                if let Some(sides) = expanded {
                    for (property, value) in sides {
                        record(f.text(pair), f.loc(pair), Some((vec![property], value)))
                    }
                } else {
                    record(f.text(pair), f.loc(pair), inline(f, pair))
                }
            }
            return;
        }
    }
    record(source_text, source_location, None)
}

pub fn attribute(
    f: &File,
    attr: Ast<'_>,
    tokens: &[m::Token],
    tailwind: bool,
    element: &mut m::Element,
) {
    let parts = children(attr);
    let class = parts.first().is_some_and(|n| f.text(*n) == "className");
    value_attribute(
        f,
        class,
        parts.get(1).copied(),
        f.text(attr),
        f.loc(attr),
        tokens,
        tailwind,
        element,
    );
}
