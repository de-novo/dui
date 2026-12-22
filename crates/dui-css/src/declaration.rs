//! CSS declaration-to-model mapping shared by stylesheet parsers.

use crate::value::{color, length, spacing, spacing_value};
use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};

pub(crate) fn numeric_or_calc_length(raw: &str) -> Option<m::Length> {
    crate::value::numeric_length(raw)
        .or_else(|| crate::evaluation::calc_length(raw, &std::collections::BTreeMap::new()))
}

fn split_top_level_commas(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                out.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth == 0 {
        out.push(text[start..].trim());
        Some(out)
    } else {
        None
    }
}

fn split_track_list(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            character if character.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&text[from..index]);
                }
            }
            _ => {}
        }
        if !character.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        out.push(&text[from..]);
    }
    out
}

fn grid_track(raw: &str) -> Option<m::GridTrack> {
    let token = raw.trim();
    if let Some(fr) = token.strip_suffix("fr").and_then(|v| v.parse::<f64>().ok())
        && fr.is_finite()
        && fr >= 0.0
    {
        return Some(m::GridTrack::Fraction(m::FractionTrack { fr }));
    }
    match token {
        "auto" => return Some(m::GridTrack::Keyword(m::GridTrackKeyword::Auto)),
        "min-content" => return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MinContent)),
        "max-content" => return Some(m::GridTrack::Keyword(m::GridTrackKeyword::MaxContent)),
        _ => {}
    }
    if let Some(inner) = token
        .strip_prefix("minmax(")
        .and_then(|text| text.strip_suffix(')'))
    {
        let parts = split_top_level_commas(inner)?;
        let [min, max] = parts.as_slice() else {
            return None;
        };
        return Some(m::GridTrack::MinMax(m::MinMaxTrack {
            min: Box::new(grid_track(min)?),
            max: Box::new(grid_track(max)?),
        }));
    }
    crate::value::grid_length(token).map(m::GridTrack::Length)
}

pub(crate) fn grid_tracks(raw: &str) -> Option<V> {
    let mut tracks = Vec::new();
    for part in split_track_list(raw) {
        if let Some(inner) = part
            .strip_prefix("repeat(")
            .and_then(|text| text.strip_suffix(')'))
        {
            let parts = split_top_level_commas(inner)?;
            let [count, track] = parts.as_slice() else {
                return None;
            };
            let count = count.parse::<usize>().ok()?;
            if count == 0 || count > 64 {
                return None;
            }
            let track = grid_track(track)?;
            for _ in 0..count {
                tracks.push(track.clone());
            }
        } else {
            tracks.push(grid_track(part)?);
        }
    }
    (!tracks.is_empty()).then_some(V::Tracks { tracks })
}

/// Preview only. Keep the surrounding explicit tracks when one slot cannot be
/// sized. A top-level variable may expand to multiple tracks, so only use a
/// literal author fallback when substitution actually produced a non-finite
/// length. An unresolved calc occupies one slot; leave its size intrinsic.
pub fn grid_preview(source: &str, unresolved: &str) -> Option<V> {
    let (name, raw) = source.split_once(':')?;
    if !name.trim().eq_ignore_ascii_case("grid-template-columns") {
        return None;
    }
    let raw = raw.trim().trim_end_matches(';').trim();
    let parts = split_track_list(raw);
    if parts.len() < 2 || raw.matches("var(").count() != 1 {
        return None;
    }
    let observed = split_track_list(unresolved);
    if parts.len() != observed.len() {
        return None;
    }
    let mut tracks = Vec::new();
    for (part, actual) in parts.into_iter().zip(observed) {
        let track = if let Some(var) = part.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
            let (name, fallback) = var.split_once(',')?;
            let non_finite = actual.split(['(', ')', ',', ' ']).any(|token| {
                token.strip_prefix("NaN").is_some_and(|unit| {
                    matches!(unit, "px" | "rem" | "em" | "%" | "vh" | "vw" | "fr")
                })
            });
            if !name.trim().starts_with("--") || !non_finite {
                return None;
            }
            grid_track(fallback.trim())?
        } else if part.starts_with("calc(")
            && part.contains("var(--")
            && part.ends_with(')')
            && unresolved == raw
        {
            split_top_level_commas(part)?;
            m::GridTrack::Keyword(m::GridTrackKeyword::Auto)
        } else {
            if part != actual {
                return None;
            }
            grid_track(part)?
        };
        tracks.push(track);
    }
    Some(V::Tracks { tracks })
}

fn auto_fit_grid_minimum(raw: &str) -> Option<V> {
    // Whitespace separates tokens. Removing it would also accept invalid
    // minima such as "2 4px" or a split "auto- fit" keyword.
    let inner = raw.trim().strip_prefix("repeat(")?.strip_suffix(')')?;
    let parts = split_top_level_commas(inner)?;
    let ["auto-fit", track] = parts.as_slice() else {
        return None;
    };
    let bounds = split_top_level_commas(track.strip_prefix("minmax(")?.strip_suffix(')')?)?;
    let [minimum, "1fr"] = bounds.as_slice() else {
        return None;
    };
    let value = length(minimum)?;
    (!matches!(value,V::Length {value, ..} if value < 0.0 || !value.is_finite())).then_some(value)
}

fn grid_template_value(raw: &str) -> Option<(Vec<P>, V)> {
    if let Some(value) = grid_tracks(raw) {
        return Some((vec![P::GridTemplateColumns], value));
    }
    auto_fit_grid_minimum(raw).map(|value| (vec![P::GridColumnMinimum], value))
}

fn css_wide_keyword(raw: &str) -> Option<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "initial" => Some("initial".into()),
        "inherit" => Some("inherit".into()),
        "unset" => Some("unset".into()),
        "revert" => Some("revert".into()),
        "revert-layer" => Some("revert-layer".into()),
        _ => None,
    }
}

fn length_or_calc(raw: &str) -> Option<V> {
    length(raw).or_else(|| {
        numeric_or_calc_length(raw).map(|length| V::Length {
            value: length.value,
            unit: length.unit,
        })
    })
}

/// CSS Text 3 §8.1. The model carries the length-percentage exactly, but has no
/// representation for the hanging or each-line line-selection modifiers.
fn text_indent_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let Some(parts) = crate::value::css_components(raw) else {
        return V::Unresolved {
            text: raw.into(),
            reason: "Unsupported text-indent value".into(),
            refinement: None,
        };
    };
    let mut length = None;
    let mut modifiers = false;
    let mut invalid = parts.is_empty();
    for part in parts {
        match part.to_ascii_lowercase().as_str() {
            "hanging" | "each-line" => modifiers = true,
            _ if length.is_none() => {
                length = length_or_calc(part);
                invalid |= length.is_none();
            }
            _ => invalid = true,
        }
    }
    if invalid {
        return V::Unresolved {
            text: raw.into(),
            reason: "Unsupported text-indent value".into(),
            refinement: None,
        };
    }
    let Some(length) = length else {
        return V::Unresolved {
            text: raw.into(),
            reason: "Unsupported text-indent value".into(),
            refinement: None,
        };
    };
    if modifiers {
        return V::Unresolved {
            text: raw.into(),
            reason: "text-indent hanging or each-line line selection is not representable".into(),
            refinement: None,
        };
    }
    length
}

fn display_comments_as_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    let mut escaped = false;
    while let Some(c) = chars.next() {
        if escaped {
            out.push(c);
            escaped = false;
            continue;
        }
        if c == '\\' {
            out.push(c);
            escaped = true;
            continue;
        }
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            out.push(' ');
            let mut prev = '\0';
            for inner in chars.by_ref() {
                if prev == '*' && inner == '/' {
                    break;
                }
                prev = inner;
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn display_tokens(raw: &str) -> Option<Vec<String>> {
    let stripped = display_comments_as_whitespace(raw);
    let mut out = Vec::new();
    for token in stripped.split_ascii_whitespace() {
        if !crate::syntax::is_css_ident_with_escapes(token) {
            return None;
        }
        out.push(crate::syntax::unescape_css(token).to_ascii_lowercase());
    }
    (!out.is_empty() && out.len() <= 3).then_some(out)
}

fn display_outside(token: &str) -> bool {
    matches!(token, "block" | "inline" | "run-in")
}

fn display_inside(token: &str) -> bool {
    matches!(
        token,
        "flow" | "flow-root" | "table" | "flex" | "grid" | "ruby"
    )
}

fn canonical_display_pair(outside: &str, inside: &str) -> String {
    match (outside, inside) {
        ("block", "flow") => "block".into(),
        ("block", "flow-root") => "flow-root".into(),
        ("inline", "flow") => "inline".into(),
        ("inline", "flow-root") => "inline-block".into(),
        ("run-in", "flow") => "run-in".into(),
        ("block", "flex") => "flex".into(),
        ("inline", "flex") => "inline-flex".into(),
        ("block", "grid") => "grid".into(),
        ("inline", "grid") => "inline-grid".into(),
        ("block", "table") => "table".into(),
        ("inline", "table") => "inline-table".into(),
        ("inline", "ruby") => "ruby".into(),
        _ => format!("{outside} {inside}"),
    }
}

fn canonical_list_item_display(outside: &str, inside: &str) -> String {
    let mut parts = Vec::new();
    if outside != "block" {
        parts.push(outside);
    }
    if inside != "flow" {
        parts.push(inside);
    }
    parts.push("list-item");
    parts.join(" ")
}

fn display_keyword(raw: &str) -> Option<String> {
    let tokens = display_tokens(raw)?;
    let single = match tokens.as_slice() {
        [token] => Some(token.as_str()),
        _ => None,
    };
    if let Some(token) = single
        && matches!(token, "-webkit-flex" | "-webkit-inline-flex")
    {
        return Some(
            if token == "-webkit-flex" {
                "flex"
            } else {
                "inline-flex"
            }
            .into(),
        );
    }
    if let Some(token) = single
        && (matches!(
            token,
            "contents"
                | "none"
                | "table-row-group"
                | "table-header-group"
                | "table-footer-group"
                | "table-row"
                | "table-cell"
                | "table-column-group"
                | "table-column"
                | "table-caption"
                | "ruby-base"
                | "ruby-text"
                | "ruby-base-container"
                | "ruby-text-container"
                | "inline-block"
                | "inline-table"
                | "inline-flex"
                | "inline-grid"
        ))
    {
        return Some(token.into());
    }
    if single == Some("list-item") {
        return Some("list-item".into());
    }

    let list_item = tokens
        .iter()
        .filter(|token| token.as_str() == "list-item")
        .count();
    if list_item > 1 {
        return None;
    }
    let mut outside = None;
    let mut inside = None;
    for token in &tokens {
        if token == "list-item" {
            continue;
        }
        if display_outside(token) && outside.is_none() {
            outside = Some(token.as_str());
            continue;
        }
        let list_item_inside = matches!(token.as_str(), "flow" | "flow-root");
        let inside_valid = if list_item == 1 {
            list_item_inside
        } else {
            display_inside(token)
        };
        if inside_valid && inside.is_none() {
            inside = Some(token.as_str());
            continue;
        }
        return None;
    }
    if list_item == 1 {
        let outside = outside.unwrap_or("block");
        let inside = inside.unwrap_or("flow");
        return Some(canonical_list_item_display(outside, inside));
    }
    if single.is_some() {
        let token = single?;
        if display_outside(token) {
            outside = Some(token);
        } else if display_inside(token) {
            inside = Some(token);
        }
    }
    match (outside, inside, tokens.len()) {
        (Some(outside), Some(inside), 2) => Some(canonical_display_pair(outside, inside)),
        (Some(outside), None, 1) => Some(canonical_display_pair(outside, "flow")),
        (None, Some(inside), 1) => {
            let outside = if inside == "ruby" { "inline" } else { "block" };
            Some(canonical_display_pair(outside, inside))
        }
        _ => None,
    }
}

fn display_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    if let Some(keyword) = display_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    V::Unresolved {
        text: raw.into(),
        reason: "Unsupported display value".into(),
        refinement: None,
    }
}

fn list_style_image_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return V::Keyword {
            value: "none".into(),
        };
    }
    if let Some(paint) = crate::fill::parse_image_paint(trimmed) {
        return V::Image {
            paint,
            intrinsic_width: None,
            intrinsic_height: None,
            intrinsic_ratio: None,
        };
    }
    V::Unresolved {
        text: raw.into(),
        reason: "Unsupported list-style-image value".into(),
        refinement: None,
    }
}

/// CSS Viewport 1 §zoom. Percentages compute to the equivalent number, the
/// web-compatibility zero computes as one, and `normal` computes to one under the
/// CSSWG resolution. `reset` is not part of the standardized property and is not
/// supported by current engines.
fn zoom_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower == "normal" {
        return V::Number { value: 1.0 };
    }
    if lower == "reset" {
        return V::Unresolved {
            text: raw.into(),
            reason: "zoom reset is not part of the standardized CSS zoom property".into(),
            refinement: None,
        };
    }
    let factor = if lower.starts_with("calc(")
        || lower.starts_with("min(")
        || lower.starts_with("max(")
        || lower.starts_with("clamp(")
    {
        match crate::evaluation::calc_value(&lower, &std::collections::BTreeMap::new()) {
            Some(crate::evaluation::CalcValue::Number(value)) => Some(value),
            Some(crate::evaluation::CalcValue::Length(length))
                if length.unit == m::LengthUnit::Percent =>
            {
                Some(length.value / 100.0)
            }
            Some(crate::evaluation::CalcValue::Length(_)) | None => None,
        }
    } else if let Some(percent) = trimmed.strip_suffix('%') {
        percent
            .trim()
            .parse::<f64>()
            .ok()
            .map(|value| value / 100.0)
    } else {
        trimmed.parse::<f64>().ok()
    };
    match factor {
        Some(value) if value.is_finite() && value > 0.0 => V::Number { value },
        Some(0.0) => V::Number { value: 1.0 },
        Some(value) if value.is_finite() && value < 0.0 => V::Unresolved {
            text: raw.into(),
            reason: "Negative zoom factors are illegal".into(),
            refinement: None,
        },
        _ => V::Unresolved {
            text: raw.into(),
            reason: "Unsupported zoom value".into(),
            refinement: None,
        },
    }
}

fn outline_unresolved(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

fn length_has_percent(value: &V) -> bool {
    match value {
        V::Length { unit, .. } => *unit == m::LengthUnit::Percent,
        V::Clamp {
            min,
            preferred,
            max,
        } => {
            min.unit == m::LengthUnit::Percent
                || preferred.unit == m::LengthUnit::Percent
                || max.unit == m::LengthUnit::Percent
        }
        _ => false,
    }
}

fn length_nonnegative(value: &V) -> bool {
    match value {
        V::Length { value, .. } => value.is_finite() && *value >= 0.0,
        V::Clamp {
            min,
            preferred,
            max,
        } => min.value >= 0.0 && preferred.value >= 0.0 && max.value >= 0.0,
        _ => false,
    }
}

/// CSS Basic User Interface 4 §4.2. The `thin`/`medium`/`thick` keyword thicknesses are
/// implementation-defined (CSS Backgrounds 3 §3.3 `<line-width>`), so the keyword stays
/// as written and expansion converts it with the reference engine's mapping, exactly as
/// border widths do. Lengths are non-negative and never percentages.
fn outline_width_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "thin" | "medium" | "thick") {
        return V::Keyword { value: lower };
    }
    match length_or_calc(raw) {
        Some(value) if length_nonnegative(&value) && !length_has_percent(&value) => value,
        Some(_) => outline_unresolved(
            raw,
            "outline-width must be a non-negative length and never uses percentages",
        ),
        None => outline_unresolved(raw, "Unsupported outline-width value"),
    }
}

/// CSS Basic User Interface 4 §4.3. `auto` is the focus ring of the browser; `hidden` is not a
/// legal outline style at all.
pub(crate) fn outline_style_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "auto"
            | "none"
            | "dotted"
            | "dashed"
            | "solid"
            | "double"
            | "groove"
            | "ridge"
            | "inset"
            | "outset"
    ) {
        return V::Keyword { value: lower };
    }
    outline_unresolved(raw, "Unsupported outline-style value")
}

/// CSS Basic User Interface 4 §4.4. When outline-style is not `auto`, `auto` computes to
/// currentColor; expansion resolves that proven case. Otherwise `auto` represents the
/// platform accent color, which the environment does not prove. `invert` was retired
/// from the specification and current engines reject it.
pub(crate) fn outline_color_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower == "auto" {
        return outline_unresolved(
            raw,
            "outline-color auto computes to currentColor unless outline-style is auto; the platform accent color is not proven",
        );
    }
    if lower == "invert" {
        return outline_unresolved(
            raw,
            "outline-color invert was retired from CSS Basic User Interface 4 and is unsupported",
        );
    }
    if lower == "currentcolor" {
        return V::Keyword {
            value: "currentcolor".into(),
        };
    }
    if let Some(value) = color(raw) {
        return value;
    }
    if !trimmed.is_empty()
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        // System color keywords resolve through the measured user-agent profile during
        // expansion, exactly as on the border color properties.
        return V::Keyword {
            value: trimmed.into(),
        };
    }
    outline_unresolved(raw, "Unsupported outline-color value")
}

/// CSS Basic User Interface 4 §4.5. The signed length may be negative, shrinking the
/// outline into the border box. The `inset` keyword (csswg-drafts issue 13765) uses the
/// negated used outline width yet computes to the keyword itself, so the used offset
/// behind it — platform-dependent for the automatic width it exists for — is not a
/// length the signed-length model can prove.
fn outline_offset_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if lower == "inset" {
        return outline_unresolved(
            raw,
            "outline-offset inset computes to the keyword itself and uses the negated used outline width, a value the reference engine does not implement",
        );
    }
    match length_or_calc(raw) {
        Some(value) if !length_has_percent(&value) => value,
        Some(_) => outline_unresolved(raw, "outline-offset never uses percentages"),
        None => outline_unresolved(raw, "Unsupported outline-offset value"),
    }
}

fn keyword_value(raw: &str, values: &[(&str, &str)]) -> Option<V> {
    if let Some(keyword) = css_wide_keyword(raw) {
        return Some(V::Keyword { value: keyword });
    }
    let lower = raw.trim().to_ascii_lowercase();
    values
        .iter()
        .find(|(css, _)| *css == lower)
        .map(|(_, model)| V::Keyword {
            value: (*model).into(),
        })
}

/// CSS Overflow 3 §5.2. `stable` and `both-edges` are a set in either source order;
/// the model keeps one canonical keyword serialization.
fn scrollbar_gutter_value(raw: &str) -> Option<V> {
    if let Some(keyword) = css_wide_keyword(raw) {
        return Some(V::Keyword { value: keyword });
    }
    let parts = split_track_list(raw)
        .into_iter()
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    let value = match parts.as_slice() {
        [one] if one == "auto" => "auto",
        [one] if one == "stable" => "stable",
        [first, second]
            if (first == "stable" && second == "both-edges")
                || (first == "both-edges" && second == "stable") =>
        {
            "stable both-edges"
        }
        _ => return None,
    };
    Some(V::Keyword {
        value: value.into(),
    })
}

/// CSS Scrollbars 1 §2: two colors, thumb first and track second. Functional
/// color notation is tokenized with its parentheses intact before each color is
/// converted by the shared color parser.
fn scrollbar_color_value(raw: &str) -> Option<V> {
    if let Some(keyword) = css_wide_keyword(raw) {
        return Some(V::Keyword { value: keyword });
    }
    if raw.trim().eq_ignore_ascii_case("auto") {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    let parts = split_track_list(raw);
    let [thumb, track] = parts.as_slice() else {
        return None;
    };
    let thumb_value = color(thumb)?;
    let track_value = color(track)?;
    let (
        V::Color {
            value: thumb,
            css: thumb_css,
        },
        V::Color {
            value: track,
            css: track_css,
        },
    ) = (thumb_value, track_value)
    else {
        return None;
    };
    Some(V::ScrollbarColor {
        thumb,
        thumb_css,
        track,
        track_css,
    })
}

pub const FONT_SHAPING_PENDING_REASON: &str =
    "font shaping input requires cascade-time union resolution";

/// Model placeholders used to carry web font-shaping inputs from element-attached
/// script style objects into expansion. They are extraction evidence only: expansion
/// removes them before composing the union values.
pub fn font_shaping_inline_properties(css_property: &str) -> Option<Vec<P>> {
    let feature = matches!(
        css_property,
        "font"
            | "font-feature-settings"
            | "font-kerning"
            | "font-variant"
            | "font-variant-alternates"
            | "font-variant-caps"
            | "font-variant-east-asian"
            | "font-variant-emoji"
            | "font-variant-ligatures"
            | "font-variant-numeric"
            | "font-variant-position"
    );
    let axes = matches!(
        css_property,
        "font" | "font-optical-sizing" | "font-stretch" | "font-variation-settings" | "font-width"
    );
    if !feature && !axes {
        return None;
    }
    let mut out = Vec::new();
    if feature {
        out.push(P::FontFeatures);
    }
    if axes {
        out.push(P::FontVariationAxes);
    }
    Some(out)
}

fn split_whitespace_respecting_functions_and_strings(text: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if character == mark {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            character if character.is_whitespace() && depth == 0 => {
                if let Some(from) = start.take() {
                    out.push(&text[from..index]);
                }
            }
            _ => {}
        }
        if !character.is_whitespace() && start.is_none() {
            start = Some(index);
        }
    }
    if depth != 0 || quote.is_some() {
        return None;
    }
    if let Some(from) = start {
        out.push(&text[from..]);
    }
    Some(out)
}

fn css_string_contents(token: &str) -> Option<String> {
    let mut chars = token.char_indices();
    let (_, quote @ ('"' | '\'')) = chars.next()? else {
        return None;
    };
    let content_start = quote.len_utf8();
    let mut end = None;
    let mut escaped = false;
    for (index, character) in token.char_indices().skip(1) {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if matches!(character, '\n' | '\r' | '\x0c') {
            return None;
        }
        if character == quote {
            if index != token.len() - 1 {
                return None;
            }
            end = Some(index);
        }
    }
    let end = end?;
    (end >= content_start).then(|| crate::syntax::unescape_css(&token[content_start..end]))
}

fn opentype_tag(token: &str) -> Option<String> {
    let tag = css_string_contents(token)?;
    (tag.len() == 4 && tag.bytes().all(|byte| matches!(byte, 0x20..=0x7e))).then_some(tag)
}

fn feature_map(entries: &[(&str, u32)]) -> V {
    let mut settings = entries
        .iter()
        .map(|(tag, value)| m::FontFeatureSetting {
            tag: (*tag).into(),
            value: *value,
        })
        .collect::<Vec<_>>();
    settings.sort_by(|left, right| left.tag.cmp(&right.tag));
    V::FontFeatures { settings }
}

fn unsupported_font_value(raw: &str, property: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: format!("Unsupported {property} value"),
        refinement: None,
    }
}

fn font_feature_settings_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    if raw.trim().eq_ignore_ascii_case("normal") {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let Some(items) = split_top_level_commas(raw) else {
        return unsupported_font_value(raw, "font-feature-settings");
    };
    let mut settings: Vec<m::FontFeatureSetting> = Vec::new();
    let mut valid = !items.is_empty();
    for item in items {
        let Some(parts) = split_whitespace_respecting_functions_and_strings(item) else {
            valid = false;
            break;
        };
        let [tag, value @ ..] = parts.as_slice() else {
            valid = false;
            break;
        };
        if value.len() > 1 {
            valid = false;
            break;
        }
        let Some(tag) = opentype_tag(tag) else {
            valid = false;
            break;
        };
        let value = match value.first().map(|value| value.to_ascii_lowercase()) {
            None => Some(1),
            Some(value) if value == "on" => Some(1),
            Some(value) if value == "off" => Some(0),
            Some(value) => value.parse::<u32>().ok(),
        };
        let Some(value) = value else {
            valid = false;
            break;
        };
        if let Some(index) = settings.iter().position(|setting| setting.tag == tag) {
            settings[index].value = value;
        } else {
            settings.push(m::FontFeatureSetting { tag, value });
        }
    }
    if !valid || settings.is_empty() {
        return unsupported_font_value(raw, "font-feature-settings");
    }
    settings.sort_by(|left, right| left.tag.cmp(&right.tag));
    V::FontFeatures { settings }
}

fn number_or_calc(raw: &str) -> Option<f64> {
    if let Ok(value) = raw.trim().parse::<f64>()
        && value.is_finite()
    {
        return Some(value);
    }
    match crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new()) {
        Some(crate::evaluation::CalcValue::Number(value)) if value.is_finite() => Some(value),
        _ => None,
    }
}

fn font_variation_settings_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    if raw.trim().eq_ignore_ascii_case("normal") {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let Some(items) = split_top_level_commas(raw) else {
        return unsupported_font_value(raw, "font-variation-settings");
    };
    let mut axes: Vec<m::FontVariationAxis> = Vec::new();
    let mut valid = !items.is_empty();
    for item in items {
        let Some(parts) = split_whitespace_respecting_functions_and_strings(item) else {
            valid = false;
            break;
        };
        let [tag, value] = parts.as_slice() else {
            valid = false;
            break;
        };
        let (Some(tag), Some(value)) = (opentype_tag(tag), number_or_calc(value)) else {
            valid = false;
            break;
        };
        if let Some(index) = axes.iter().position(|axis| axis.tag == tag) {
            axes[index].value = value;
        } else {
            axes.push(m::FontVariationAxis {
                tag,
                value,
                origin: m::FontVariationAxisOrigin::Explicit,
            });
        }
    }
    if !valid || axes.is_empty() {
        return unsupported_font_value(raw, "font-variation-settings");
    }
    axes.sort_by(|left, right| left.tag.cmp(&right.tag));
    V::FontVariationAxes { axes }
}

fn font_variant_ligatures_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let Some(tokens) = split_whitespace_respecting_functions_and_strings(raw) else {
        return unsupported_font_value(raw, "font-variant-ligatures");
    };
    let lower: Vec<String> = tokens
        .iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if lower == ["normal"] {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    if lower == ["none"] {
        return feature_map(&[
            ("calt", 0),
            ("clig", 0),
            ("dlig", 0),
            ("hlig", 0),
            ("liga", 0),
        ]);
    }
    let mut entries = Vec::new();
    let mut groups = 0u8;
    let mut valid = !lower.is_empty();
    for token in lower {
        let (group, tags, value): (u8, &[&str], u32) = match token.as_str() {
            "common-ligatures" => (1, &["liga", "clig"], 1),
            "no-common-ligatures" => (1, &["liga", "clig"], 0),
            "discretionary-ligatures" => (2, &["dlig"], 1),
            "no-discretionary-ligatures" => (2, &["dlig"], 0),
            "historical-ligatures" => (4, &["hlig"], 1),
            "no-historical-ligatures" => (4, &["hlig"], 0),
            "contextual" => (8, &["calt"], 1),
            "no-contextual" => (8, &["calt"], 0),
            _ => {
                valid = false;
                break;
            }
        };
        if groups & group != 0 {
            valid = false;
            break;
        }
        groups |= group;
        for tag in tags {
            entries.push((*tag, value));
        }
    }
    if !valid {
        unsupported_font_value(raw, "font-variant-ligatures")
    } else {
        feature_map(&entries)
    }
}

fn font_variant_numeric_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let Some(tokens) = split_whitespace_respecting_functions_and_strings(raw) else {
        return unsupported_font_value(raw, "font-variant-numeric");
    };
    let lower: Vec<String> = tokens
        .iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if lower == ["normal"] {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let mut entries = Vec::new();
    let mut groups = 0u8;
    let mut valid = !lower.is_empty();
    for token in lower {
        let (group, tag): (u8, &str) = match token.as_str() {
            "lining-nums" => (1, "lnum"),
            "oldstyle-nums" => (1, "onum"),
            "proportional-nums" => (2, "pnum"),
            "tabular-nums" => (2, "tnum"),
            "diagonal-fractions" => (4, "frac"),
            "stacked-fractions" => (4, "afrc"),
            "ordinal" => (8, "ordn"),
            "slashed-zero" => (16, "zero"),
            _ => {
                valid = false;
                break;
            }
        };
        if groups & group != 0 {
            valid = false;
            break;
        }
        groups |= group;
        entries.push((tag, 1));
    }
    if !valid {
        unsupported_font_value(raw, "font-variant-numeric")
    } else {
        feature_map(&entries)
    }
}

fn font_variant_east_asian_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let Some(tokens) = split_whitespace_respecting_functions_and_strings(raw) else {
        return unsupported_font_value(raw, "font-variant-east-asian");
    };
    let lower: Vec<String> = tokens
        .iter()
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if lower == ["normal"] {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    let mut entries = Vec::new();
    let mut groups = 0u8;
    let mut valid = !lower.is_empty();
    for token in lower {
        let (group, tag): (u8, &str) = match token.as_str() {
            "jis78" => (1, "jp78"),
            "jis83" => (1, "jp83"),
            "jis90" => (1, "jp90"),
            "jis04" => (1, "jp04"),
            "simplified" => (1, "smpl"),
            "traditional" => (1, "trad"),
            "full-width" => (2, "fwid"),
            "proportional-width" => (2, "pwid"),
            "ruby" => (4, "ruby"),
            _ => {
                valid = false;
                break;
            }
        };
        if groups & group != 0 {
            valid = false;
            break;
        }
        groups |= group;
        entries.push((tag, 1));
    }
    if !valid {
        unsupported_font_value(raw, "font-variant-east-asian")
    } else {
        feature_map(&entries)
    }
}

fn font_variant_alternates_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("normal") {
        return V::Keyword {
            value: "normal".into(),
        };
    }
    if trimmed.eq_ignore_ascii_case("historical-forms") {
        return feature_map(&[("hist", 1)]);
    }
    let valid_function_list = split_whitespace_respecting_functions_and_strings(trimmed)
        .is_some_and(|tokens| {
            !tokens.is_empty()
                && tokens.iter().all(|token| {
                    let lower = token.to_ascii_lowercase();
                    lower == "historical-forms"
                        || [
                            "stylistic(",
                            "styleset(",
                            "character-variant(",
                            "swash(",
                            "ornaments(",
                            "annotation(",
                        ]
                        .iter()
                        .any(|prefix| lower.starts_with(prefix) && lower.ends_with(')'))
                })
        });
    if valid_function_list {
        return V::Unresolved {
            text: raw.into(),
            reason: "font-variant-alternates font-specific feature-value names require @font-feature-values resolution".into(),
            refinement: None,
        };
    }
    unsupported_font_value(raw, "font-variant-alternates")
}

fn font_width_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let percent = match lower.as_str() {
        "ultra-condensed" => Some(50.0),
        "extra-condensed" => Some(62.5),
        "condensed" => Some(75.0),
        "semi-condensed" => Some(87.5),
        "normal" => Some(100.0),
        "semi-expanded" => Some(112.5),
        "expanded" => Some(125.0),
        "extra-expanded" => Some(150.0),
        "ultra-expanded" => Some(200.0),
        _ => lower
            .strip_suffix('%')
            .and_then(|number| number.parse::<f64>().ok())
            .filter(|value| value.is_finite() && *value >= 0.0),
    };
    let Some(value) = percent else {
        return unsupported_font_value(raw, "font-width");
    };
    V::FontVariationAxes {
        axes: vec![m::FontVariationAxis {
            tag: "wdth".into(),
            value,
            origin: m::FontVariationAxisOrigin::FontMatching,
        }],
    }
}

fn simple_font_keyword_value(raw: &str, property: &str, values: &[&str]) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if values.iter().any(|value| *value == lower) {
        V::Keyword { value: lower }
    } else {
        unsupported_font_value(raw, property)
    }
}

fn decoration_unresolved(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

fn font_metric_decoration_unresolved(raw: &str, keyword: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: Some(Box::new(V::Keyword {
            value: keyword.into(),
        })),
    }
}

fn text_decoration_line_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let Some(parts) = crate::value::css_components(raw.trim()) else {
        return decoration_unresolved(raw, "Unsupported text-decoration-line value");
    };
    if parts.len() == 1 {
        let lower = parts[0].to_ascii_lowercase();
        if lower == "none" {
            return V::Keyword { value: lower };
        }
        if matches!(lower.as_str(), "spelling-error" | "grammar-error") {
            return decoration_unresolved(
                raw,
                "text-decoration-line spelling-error and grammar-error have user-agent-defined appearance and are not representable",
            );
        }
    }
    const ORDER: [&str; 3] = ["underline", "overline", "line-through"];
    let mut seen = [false; 3];
    let mut blink = false;
    let mut invalid = parts.is_empty();
    for part in parts {
        let lower = part.to_ascii_lowercase();
        if lower == "blink" {
            if blink {
                invalid = true;
            }
            blink = true;
        } else if let Some(index) = ORDER.iter().position(|keyword| *keyword == lower) {
            if seen[index] {
                invalid = true;
            }
            seen[index] = true;
        } else {
            invalid = true;
        }
    }
    if invalid {
        return decoration_unresolved(raw, "Unsupported text-decoration-line value");
    }
    if blink {
        return decoration_unresolved(
            raw,
            "text-decoration-line blink is deprecated and has no representable decoration semantic",
        );
    }
    if !seen.iter().any(|seen| *seen) {
        return decoration_unresolved(raw, "Unsupported text-decoration-line value");
    }
    V::Keyword {
        value: ORDER
            .iter()
            .zip(seen)
            .filter(|(_, seen)| *seen)
            .map(|(keyword, _)| *keyword)
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn text_decoration_color_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    if raw.trim().eq_ignore_ascii_case("currentcolor") {
        return V::Keyword {
            value: "currentcolor".into(),
        };
    }
    if let Some(keyword) = crate::value::system_color_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    color(raw)
        .unwrap_or_else(|| decoration_unresolved(raw, "Unsupported text-decoration-color value"))
}

fn text_decoration_thickness_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if lower == "auto" {
        return font_metric_decoration_unresolved(
            raw,
            "auto",
            "text-decoration-thickness auto requires user-agent or font metrics to choose a thickness",
        );
    }
    if lower == "from-font" {
        return font_metric_decoration_unresolved(
            raw,
            "from-font",
            "text-decoration-thickness from-font requires first-available-font underline metrics",
        );
    }
    if lower == "hairline" {
        return decoration_unresolved(
            raw,
            "text-decoration-thickness hairline requires the user-agent device-pixel line width",
        );
    }
    if let Some(px) = crate::value::border_width_keyword_px(&lower) {
        return V::Length {
            value: px,
            unit: m::LengthUnit::Px,
        };
    }
    length_or_calc(raw).unwrap_or_else(|| {
        decoration_unresolved(raw, "Unsupported text-decoration-thickness value")
    })
}

fn text_underline_offset_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    if raw.trim().eq_ignore_ascii_case("auto") {
        return V::Keyword {
            value: "auto".into(),
        };
    }
    length_or_calc(raw)
        .unwrap_or_else(|| decoration_unresolved(raw, "Unsupported text-underline-offset value"))
}

fn text_underline_position_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    let Some(parts) = crate::value::css_components(raw.trim()) else {
        return decoration_unresolved(raw, "Unsupported text-underline-position value");
    };
    let mut base: Option<&str> = None;
    let mut side: Option<&str> = None;
    let mut invalid = parts.is_empty() || parts.len() > 2;
    for part in &parts {
        let lower = part.to_ascii_lowercase();
        if lower == "auto" {
            invalid = true;
        } else if matches!(lower.as_str(), "from-font" | "under") {
            if base
                .replace(if lower == "from-font" {
                    "from-font"
                } else {
                    "under"
                })
                .is_some()
            {
                invalid = true;
            }
        } else if matches!(lower.as_str(), "left" | "right") {
            if side
                .replace(if lower == "left" { "left" } else { "right" })
                .is_some()
            {
                invalid = true;
            }
        } else {
            invalid = true;
        }
    }
    if parts.len() == 1 && parts[0].eq_ignore_ascii_case("auto") {
        return V::Keyword {
            value: "auto".into(),
        };
    }
    if invalid || (base.is_none() && side.is_none()) {
        return decoration_unresolved(raw, "Unsupported text-underline-position value");
    }
    V::Keyword {
        value: [base, side]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn object_position_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    crate::fill::parse_position(raw).map_or_else(
        || V::Unresolved {
            text: raw.into(),
            reason: "Unsupported object-position value".into(),
            refinement: None,
        },
        |position| V::Position {
            x: position.x,
            y: position.y,
        },
    )
}

pub fn declaration(name: &str, raw: &str) -> Option<(Vec<P>, V)> {
    if let Some((property, value)) = crate::simple::declaration(name, raw) {
        return Some((vec![property], value));
    }
    if let Some(mapped) = crate::value::flex_keyword(name, Some(raw), raw) {
        return Some(mapped);
    }
    let (props, value) = if let Some(prop) = crate::value::size_property(name) {
        (vec![prop], crate::value::size_value(prop, raw))
    } else if let Some(props) = spacing(name) {
        (props.to_vec(), spacing_value(name, raw))
    } else {
        match name {
            "grid-auto-flow" => {
                let value = raw.trim().to_ascii_lowercase();
                (
                    vec![P::GridAutoFlow],
                    matches!(value.as_str(), "row" | "column").then_some(V::Keyword { value }),
                )
            }
            "grid-auto-columns" | "grid-auto-rows" => {
                // Implicit tracks cycle as written. They do not accept repeat() or line names.
                let axis = if name == "grid-auto-columns" {
                    P::GridAutoColumns
                } else {
                    P::GridAutoRows
                };
                (
                    vec![axis],
                    crate::value::grid_tracks(&raw.to_ascii_lowercase()),
                )
            }
            "grid-template-columns" => return grid_template_value(raw),
            "grid-template-rows" => {
                return grid_tracks(raw).map(|value| (vec![P::GridTemplateRows], value));
            }
            "grid-template-areas" => {
                return Some((
                    vec![P::GridTemplateAreas],
                    crate::value::grid_template_areas(raw),
                ));
            }
            "font-feature-settings" => {
                return Some((vec![P::FontFeatures], font_feature_settings_value(raw)));
            }
            "font-variation-settings" => {
                return Some((
                    vec![P::FontVariationAxes],
                    font_variation_settings_value(raw),
                ));
            }
            "font-variant-ligatures" => {
                return Some((vec![P::FontFeatures], font_variant_ligatures_value(raw)));
            }
            "font-variant-numeric" => {
                return Some((vec![P::FontFeatures], font_variant_numeric_value(raw)));
            }
            "font-variant-east-asian" => {
                return Some((vec![P::FontFeatures], font_variant_east_asian_value(raw)));
            }
            "font-variant-alternates" => {
                return Some((vec![P::FontFeatures], font_variant_alternates_value(raw)));
            }
            "font-width" | "font-stretch" => {
                return Some((vec![P::FontVariationAxes], font_width_value(raw)));
            }
            "font-variant-caps" => {
                return Some((
                    vec![P::FontFeatures],
                    match simple_font_keyword_value(
                        raw,
                        "font-variant-caps",
                        &[
                            "normal",
                            "small-caps",
                            "all-small-caps",
                            "petite-caps",
                            "all-petite-caps",
                            "unicase",
                            "titling-caps",
                        ],
                    ) {
                        V::Keyword { ref value } => match value.as_str() {
                            "small-caps" => feature_map(&[("smcp", 1)]),
                            "all-small-caps" => feature_map(&[("c2sc", 1), ("smcp", 1)]),
                            "petite-caps" => feature_map(&[("pcap", 1)]),
                            "all-petite-caps" => feature_map(&[("c2pc", 1), ("pcap", 1)]),
                            "unicase" => feature_map(&[("unic", 1)]),
                            "titling-caps" => feature_map(&[("titl", 1)]),
                            value => V::Keyword {
                                value: value.into(),
                            },
                        },
                        value => value,
                    },
                ));
            }
            "font-variant-position" => {
                return Some((
                    vec![P::FontFeatures],
                    match simple_font_keyword_value(
                        raw,
                        "font-variant-position",
                        &["normal", "sub", "super"],
                    ) {
                        V::Keyword { ref value } => match value.as_str() {
                            "sub" => feature_map(&[("subs", 1)]),
                            "super" => feature_map(&[("sups", 1)]),
                            value => V::Keyword {
                                value: value.into(),
                            },
                        },
                        value => value,
                    },
                ));
            }
            "font-variant-emoji" => {
                return Some((
                    vec![P::FontFeatures],
                    simple_font_keyword_value(
                        raw,
                        "font-variant-emoji",
                        &["normal", "text", "emoji", "unicode"],
                    ),
                ));
            }
            "font-kerning" => {
                return Some((
                    vec![P::FontFeatures],
                    simple_font_keyword_value(raw, "font-kerning", &["auto", "normal", "none"]),
                ));
            }
            "font-optical-sizing" => {
                return Some((
                    vec![P::FontVariationAxes],
                    simple_font_keyword_value(raw, "font-optical-sizing", &["auto", "none"]),
                ));
            }
            "font-weight" => (
                vec![P::FontWeight],
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| (1.0..=1000.0).contains(v))
                    .map(|value| V::Number { value }),
            ),
            "order" => (
                vec![P::Order],
                raw.trim().parse::<i32>().ok().map(|n| V::Number {
                    value: f64::from(n),
                }),
            ),
            // A plain `0` is an integer here, not a length.
            "z-index" if raw.trim().parse::<i32>().is_ok() => (
                vec![P::ZIndex],
                raw.trim().parse::<i32>().ok().map(|n| V::Number {
                    value: f64::from(n),
                }),
            ),
            "isolation" => (
                vec![P::Isolation],
                keyword_value(raw, &[("auto", "auto"), ("isolate", "isolate")]),
            ),
            "clip-path" => (vec![P::ClipShape], crate::clip::clip_path_value(raw)),
            "clip" => (vec![P::ClipShape], crate::clip::legacy_clip_value(raw)),
            "shape-outside" => (vec![P::WrapShape], crate::wrap_shape::value(raw)),
            "object-view-box" => (vec![P::ImageCrop], crate::image_crop::value(raw)),
            "border-shape" => (vec![P::BoxShape], crate::box_shape::value(raw)),
            "fill" => (vec![P::FillPaint], Some(crate::paint::paint_value(raw))),
            "stroke" => (vec![P::StrokePaint], Some(crate::paint::paint_value(raw))),
            "fill-opacity" => (
                vec![P::FillOpacity],
                Some(crate::paint::paint_opacity_value(raw)),
            ),
            "stroke-opacity" => (
                vec![P::StrokeOpacity],
                Some(crate::paint::paint_opacity_value(raw)),
            ),
            "stroke-width" => (
                vec![P::StrokeWidth],
                Some(crate::paint::stroke_width_or_offset_value(raw, true)),
            ),
            "stroke-dashoffset" => (
                vec![P::StrokeDashOffset],
                Some(crate::paint::stroke_width_or_offset_value(raw, false)),
            ),
            "stroke-linecap" => (
                vec![P::StrokeLineCap],
                Some(crate::paint::stroke_linecap_value(raw)),
            ),
            "stroke-linejoin" => (
                vec![P::StrokeLineJoin],
                Some(crate::paint::stroke_linejoin_value(raw)),
            ),
            "stroke-miterlimit" => (
                vec![P::StrokeMiterlimit],
                Some(crate::paint::stroke_miterlimit_value(raw)),
            ),
            "stroke-dasharray" => (
                vec![P::StrokeDashArray],
                Some(crate::paint::stroke_dasharray_value(raw)),
            ),
            "text-shadow" => (
                vec![P::TextShadow],
                css_wide_keyword(raw)
                    .map(|value| V::Keyword { value })
                    .or_else(|| crate::evaluation::text_shadow(raw)),
            ),
            "word-spacing" => (vec![P::WordSpacing], crate::value::word_spacing(raw)),
            "letter-spacing" => (vec![P::LetterSpacing], crate::value::letter_spacing(raw)),
            "line-height" => (vec![P::LineHeight], crate::value::line_height(raw)),
            "gap" => (vec![P::Gap], crate::value::uniform_gap(raw)),
            "column-count" => (
                vec![P::ColumnCount],
                if raw.trim().eq_ignore_ascii_case("auto") {
                    Some(V::Keyword {
                        value: "auto".into(),
                    })
                } else {
                    raw.trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|value| value.is_finite() && *value >= 1.0 && value.fract() == 0.0)
                        .map(|value| V::Number { value })
                },
            ),
            "column-width" => (
                vec![P::ColumnWidth],
                if raw.trim().eq_ignore_ascii_case("auto") {
                    Some(V::Keyword {
                        value: "auto".into(),
                    })
                } else {
                    length(raw).filter(|value| {
                    crate::value::nonnegative_length(value)
                        && !matches!(value, V::Length { unit, .. } if *unit == m::LengthUnit::Percent)
                })
                },
            ),
            "column-fill" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::ColumnFill],
                    matches!(lower.as_str(), "auto" | "balance" | "balance-all")
                        .then(|| V::Keyword { value: lower }),
                )
            }
            "column-span" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::ColumnSpan],
                    matches!(lower.as_str(), "none" | "all").then(|| V::Keyword { value: lower }),
                )
            }
            "break-inside" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::BreakInside],
                    matches!(
                        lower.as_str(),
                        "auto" | "avoid" | "avoid-page" | "avoid-column" | "avoid-region"
                    )
                    .then(|| V::Keyword { value: lower }),
                )
            }
            // CSS Fragmentation 3 §3.4: the legacy shorthands accept only `auto | avoid`.
            "page-break-inside" | "-webkit-column-break-inside" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::BreakInside],
                    matches!(lower.as_str(), "auto" | "avoid").then(|| V::Keyword { value: lower }),
                )
            }
            "grid-column-start" => (
                vec![P::GridColumnStart],
                crate::value::grid_line_value(raw, false),
            ),
            "grid-column-end" => (
                vec![P::GridColumnEnd],
                crate::value::grid_line_value(raw, true),
            ),
            "grid-row-start" => (
                vec![P::GridRowStart],
                crate::value::grid_line_value(raw, false),
            ),
            "grid-row-end" => (
                vec![P::GridRowEnd],
                crate::value::grid_line_value(raw, true),
            ),
            "text-decoration-line" => (
                vec![P::TextDecorationLine],
                Some(text_decoration_line_value(raw)),
            ),
            "text-decoration-color" => (
                vec![P::TextDecorationColor],
                Some(text_decoration_color_value(raw)),
            ),
            "text-decoration-style" => (
                vec![P::TextDecorationStyle],
                Some(
                    keyword_value(
                        raw,
                        &[
                            ("solid", "solid"),
                            ("double", "double"),
                            ("dotted", "dotted"),
                            ("dashed", "dashed"),
                            ("wavy", "wavy"),
                        ],
                    )
                    .unwrap_or_else(|| {
                        decoration_unresolved(raw, "Unsupported text-decoration-style value")
                    }),
                ),
            ),
            "text-decoration-thickness" => (
                vec![P::TextDecorationThickness],
                Some(text_decoration_thickness_value(raw)),
            ),
            "text-underline-offset" => (
                vec![P::TextUnderlineOffset],
                Some(text_underline_offset_value(raw)),
            ),
            "text-underline-position" => (
                vec![P::TextUnderlinePosition],
                Some(text_underline_position_value(raw)),
            ),
            "text-decoration-skip-ink" => (
                vec![P::TextDecorationSkipInk],
                Some(
                    keyword_value(raw, &[("auto", "auto"), ("none", "none"), ("all", "all")])
                        .unwrap_or_else(|| {
                            decoration_unresolved(raw, "Unsupported text-decoration-skip-ink value")
                        }),
                ),
            ),
            "color" => (vec![P::Color], color(raw)),
            "background-image" => (
                vec![P::FillLayers],
                crate::fill::parse_layers(raw).map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "background" => (
                vec![P::FillLayers],
                crate::fill::parse_shorthand(raw)
                    .map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "mask-image" => (
                vec![P::MaskLayers],
                crate::mask::parse_images(raw).map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "mask" => (
                vec![P::MaskLayers],
                crate::mask::parse_shorthand(raw)
                    .map(|layers| m::StyleValue::FillLayers { layers }),
            ),
            "filter" => (
                vec![P::Filter],
                crate::filter::parse(raw).map(|operations| m::StyleValue::Filters { operations }),
            ),
            "background-color" => (vec![P::Background], color(raw)),
            "border-image" => (
                vec![P::BorderImage],
                crate::border_image::shorthand_value(raw),
            ),
            "border-image-source" => (vec![P::BorderImage], {
                let [_, slice, width, outset, repeat] =
                    crate::border_image::LONGHANDS.map(|(_, initial)| initial);
                crate::border_image::compose([raw, slice, width, outset, repeat])
            }),
            // The other parts take effect only together with the winning source, which the
            // cascade decides separately.
            "border-image-slice"
            | "border-image-width"
            | "border-image-outset"
            | "border-image-repeat" => {
                return Some((
                    vec![P::BorderImage],
                    V::Unresolved {
                        text: raw.into(),
                        reason: "a border-image part applies only to the cascade's winning source"
                            .into(),
                        refinement: None,
                    },
                ));
            }
            "-webkit-mask-box-image" => (
                vec![P::MaskBorder],
                crate::mask_border::shorthand_value(raw),
            ),
            "-webkit-mask-box-image-source" => (vec![P::MaskBorder], {
                let [_, slice, width, outset, repeat] =
                    crate::mask_border::LONGHANDS.map(|(_, initial)| initial);
                crate::mask_border::compose([raw, slice, width, outset, repeat])
            }),
            // As for border images, the other parts apply to the cascade's winning source.
            "-webkit-mask-box-image-slice"
            | "-webkit-mask-box-image-width"
            | "-webkit-mask-box-image-outset"
            | "-webkit-mask-box-image-repeat" => {
                return Some((
                    vec![P::MaskBorder],
                    V::Unresolved {
                        text: raw.into(),
                        reason:
                            "a mask-box-image part applies only to the cascade's winning source"
                                .into(),
                        refinement: None,
                    },
                ));
            }
            "-webkit-box-reflect" => (vec![P::Reflection], crate::reflection::parse(raw)),
            "border-color" => (vec![P::BorderColor], color(raw)),
            "outline-width" => (vec![P::OutlineWidth], Some(outline_width_value(raw))),
            "outline-style" => (vec![P::OutlineStyle], Some(outline_style_value(raw))),
            "outline-color" => (vec![P::OutlineColor], Some(outline_color_value(raw))),
            "outline-offset" => (vec![P::OutlineOffset], Some(outline_offset_value(raw))),
            "flex-grow" => (vec![P::Grow], crate::value::grow_factor(raw)),
            "flex-shrink" => (vec![P::Shrink], crate::value::grow_factor(raw)),
            "translate" => (
                vec![P::Transform],
                crate::value::translate_value(raw, numeric_or_calc_length),
            ),
            "rotate" => (vec![P::Transform], crate::value::rotate_value(raw)),
            "scale" => (vec![P::Transform], crate::value::scale_value(raw)),
            "transform" => (
                vec![P::Transform],
                crate::value::transform_value(raw, numeric_or_calc_length),
            ),
            "aspect-ratio" => (vec![P::AspectRatio], crate::value::aspect_ratio(raw)),
            "text-indent" => (vec![P::TextIndent], Some(text_indent_value(raw))),
            "text-wrap-style" => (
                vec![P::LineBreakStrategy],
                keyword_value(
                    raw,
                    &[
                        ("auto", "greedy"),
                        // CSS Text 4 §6.2: `stable` differs from `auto` only while text is
                        // edited, so a static line layout is the greedy one.
                        ("stable", "greedy"),
                        ("balance", "balance"),
                        ("pretty", "pretty"),
                    ],
                ),
            ),
            "field-sizing" => (
                vec![P::FieldSizing],
                keyword_value(raw, &[("fixed", "fixed"), ("content", "content")]),
            ),
            "scrollbar-width" => (
                vec![P::ScrollbarWidth],
                keyword_value(raw, &[("auto", "auto"), ("thin", "thin"), ("none", "none")]),
            ),
            "scrollbar-color" => (vec![P::ScrollbarColor], scrollbar_color_value(raw)),
            "scrollbar-gutter" => (vec![P::ScrollbarGutter], scrollbar_gutter_value(raw)),
            "zoom" => (vec![P::Zoom], Some(zoom_value(raw))),
            "object-fit" => (
                vec![P::ReplacedContentFit],
                keyword_value(
                    raw,
                    &[
                        ("fill", "fill"),
                        ("contain", "contain"),
                        ("cover", "cover"),
                        ("none", "none"),
                        ("scale-down", "scale-down"),
                    ],
                ),
            ),
            "object-position" => (
                vec![P::ReplacedContentPosition],
                Some(object_position_value(raw)),
            ),
            "appearance" | "-webkit-appearance" => (
                vec![P::Appearance],
                matches!(raw, "none" | "auto" | "textfield" | "menulist" | "button")
                    .then(|| V::Keyword { value: raw.into() }),
            ),
            "display" => (vec![P::Display], Some(display_value(raw))),
            "list-style-image" => (vec![P::ListStyleImage], Some(list_style_image_value(raw))),
            "list-style-position" => (
                vec![P::ListStylePosition],
                keyword_value(raw, &[("inside", "inside"), ("outside", "outside")]),
            ),
            "visibility" => {
                let lower = raw.trim().to_ascii_lowercase();
                (
                    vec![P::Visibility],
                    matches!(lower.as_str(), "visible" | "hidden" | "collapse")
                        .then(|| V::Keyword { value: lower }),
                )
            }
            "tab-size" => {
                let trimmed = raw.trim();
                let parsed = if let Ok(value) = trimmed.parse::<f64>()
                    && value.is_finite()
                    && value >= 0.0
                {
                    Some(V::Number { value })
                } else {
                    length(trimmed).filter(|v| match v {
                        V::Length { value, unit } => {
                            value.is_finite() && *value >= 0.0 && *unit != m::LengthUnit::Percent
                        }
                        V::Clamp {
                            min,
                            preferred,
                            max,
                        } => {
                            min.value >= 0.0
                                && preferred.value >= 0.0
                                && max.value >= 0.0
                                && min.unit != m::LengthUnit::Percent
                                && preferred.unit != m::LengthUnit::Percent
                                && max.unit != m::LengthUnit::Percent
                        }
                        _ => false,
                    })
                };
                (vec![P::TabSize], parsed)
            }
            "table-layout" => (
                vec![P::TableLayout],
                keyword_value(raw, &[("auto", "auto"), ("fixed", "fixed")]),
            ),
            "border-spacing" => (vec![P::BorderSpacing], crate::value::border_spacing(raw)),
            "opacity" => (
                vec![P::Opacity],
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(|value| V::Number { value }),
            ),
            _ => {
                let props = match name {
                    "font-size" => vec![P::FontSize],
                    "border-radius" => vec![P::BorderRadius],
                    _ => return None,
                };
                let value = if raw == "0" {
                    Some(V::Length {
                        value: 0.,
                        unit: m::LengthUnit::Px,
                    })
                } else {
                    length(raw)
                };
                (props, value)
            }
        }
    };
    Some((
        props,
        value.unwrap_or_else(|| V::Unresolved {
            text: raw.into(),
            reason: "Unsupported CSS value".into(),
            refinement: None,
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_functions_reach_insets_and_sizes_as_expressions() {
        for (property, raw) in [
            ("top", "anchor(--a bottom, 7px)"),
            ("left", "calc(anchor(--a right) + 4px)"),
            ("width", "anchor-size(--a width)"),
            ("margin-left", "anchor-size(width)"),
        ] {
            let value = crate::cascade::typed_value(property, raw);
            let V::LengthExpression { expression } = &value else {
                panic!("{property}: {raw} must be an expression, got {value:?}")
            };
            assert!(expression.contains_anchor(), "{property}: {raw}");
        }
    }

    #[test]
    fn scrollbar_width_parses_only_its_keywords() {
        for raw in ["auto", "thin", "NONE"] {
            let Some((props, V::Keyword { value })) = declaration("scrollbar-width", raw) else {
                panic!("scrollbar-width must parse: {raw}")
            };
            assert_eq!(props, vec![P::ScrollbarWidth]);
            assert_eq!(value, raw.to_ascii_lowercase());
        }
        let Some((_, V::Keyword { value })) = declaration("scrollbar-width", "inherit") else {
            panic!("scrollbar-width CSS-wide keyword must parse")
        };
        assert_eq!(value, "inherit");
        for invalid in ["thick", "10px", "auto thin", ""] {
            let Some((props, value)) = declaration("scrollbar-width", invalid) else {
                panic!("invalid scrollbar-width must keep a declaration: {invalid}")
            };
            assert_eq!(props, vec![P::ScrollbarWidth]);
            assert!(
                matches!(value, V::Unresolved { .. }),
                "{invalid}: {value:?}"
            );
        }
    }

    #[test]
    fn scrollbar_color_parses_auto_and_exactly_two_colors() {
        let Some((props, V::Keyword { value })) = declaration("scrollbar-color", "AUTO") else {
            panic!("scrollbar-color auto must parse")
        };
        assert_eq!(props, vec![P::ScrollbarColor]);
        assert_eq!(value, "auto");

        let Some((props, value)) = declaration("scrollbar-color", "rgb(10 20 30 / 50%) #456")
        else {
            panic!("scrollbar-color pair must keep a declaration")
        };
        assert_eq!(props, vec![P::ScrollbarColor]);
        let V::ScrollbarColor {
            thumb,
            thumb_css,
            track,
            track_css,
        } = value
        else {
            panic!("expected a scrollbar color pair: {value:?}")
        };
        assert_eq!(thumb, "#0a141e80");
        assert_eq!(thumb_css, None);
        assert_eq!(track, "#445566");
        assert_eq!(track_css, None);

        for invalid in [
            "#112233",
            "#112233 #445566 #778899",
            "auto #112233",
            "transparent",
            "",
        ] {
            let Some((props, value)) = declaration("scrollbar-color", invalid) else {
                panic!("invalid scrollbar-color must keep a declaration: {invalid}")
            };
            assert_eq!(props, vec![P::ScrollbarColor]);
            assert!(
                matches!(value, V::Unresolved { .. }),
                "{invalid}: {value:?}"
            );
        }
    }

    #[test]
    fn text_decoration_longhands_parse_spec_values() {
        for keyword in ["solid", "double", "dotted", "dashed", "wavy"] {
            let Some((props, V::Keyword { value })) = declaration("text-decoration-style", keyword)
            else {
                panic!("style must parse: {keyword}")
            };
            assert_eq!(props, vec![P::TextDecorationStyle]);
            assert_eq!(value, keyword);
        }
        let Some((props, V::Color { value, .. })) = declaration("text-decoration-color", "#0080ff")
        else {
            panic!("decoration color must parse")
        };
        assert_eq!(props, vec![P::TextDecorationColor]);
        assert_eq!(value, "#0080ff");
        let Some((_, V::Keyword { value })) = declaration("text-decoration-color", "currentcolor")
        else {
            panic!("currentcolor must stay a keyword before cascade resolution")
        };
        assert_eq!(value, "currentcolor");
        let Some((_, V::Keyword { value })) = declaration("text-decoration-color", "CanvasText")
        else {
            panic!("a system color must stay a keyword before scheme resolution")
        };
        assert_eq!(value, "canvastext");

        for (raw, expected, unit) in [
            ("2px", 2.0, m::LengthUnit::Px),
            ("-10px", -10.0, m::LengthUnit::Px),
            ("0.125em", 0.125, m::LengthUnit::Em),
            ("12.5%", 12.5, m::LengthUnit::Percent),
            ("-27%", -27.0, m::LengthUnit::Percent),
            ("thin", 1.0, m::LengthUnit::Px),
            ("medium", 3.0, m::LengthUnit::Px),
            ("thick", 5.0, m::LengthUnit::Px),
        ] {
            let Some((
                props,
                V::Length {
                    value,
                    unit: actual,
                },
            )) = declaration("text-decoration-thickness", raw)
            else {
                panic!("thickness must parse: {raw}")
            };
            assert_eq!(props, vec![P::TextDecorationThickness]);
            assert_eq!((value, actual), (expected, unit), "{raw}");
        }
        let Some((_, V::Length { value, unit })) =
            declaration("text-decoration-thickness", "calc(-2px)")
        else {
            panic!("negative calculated thickness must parse")
        };
        assert_eq!((value, unit), (-2.0, m::LengthUnit::Px));
        for (raw, keyword, reason_part) in [
            ("auto", "auto", "user-agent or font metrics"),
            (
                "from-font",
                "from-font",
                "first-available-font underline metrics",
            ),
        ] {
            let Some((
                _,
                V::Unresolved {
                    reason, refinement, ..
                },
            )) = declaration("text-decoration-thickness", raw)
            else {
                panic!("font-dependent thickness must stay unresolved: {raw}")
            };
            assert!(reason.contains(reason_part), "{reason}");
            assert!(
                matches!(refinement.as_deref(), Some(V::Keyword { value }) if value == keyword),
                "{refinement:?}"
            );
        }

        let Some((_, V::Unresolved { reason, .. })) =
            declaration("text-decoration-thickness", "hairline")
        else {
            panic!("hairline thickness must stay unresolved")
        };
        assert!(
            reason.contains("device-pixel"),
            "hairline must name its device-pixel dependency: {reason}"
        );

        let Some((props, V::Length { value, unit })) = declaration("text-underline-offset", "-2px")
        else {
            panic!("underline offset must parse")
        };
        assert_eq!(props, vec![P::TextUnderlineOffset]);
        assert_eq!((value, unit), (-2.0, m::LengthUnit::Px));
        for (raw, expected) in [
            ("auto", "auto"),
            ("under", "under"),
            ("from-font", "from-font"),
            ("left", "left"),
            ("right under", "under right"),
            ("from-font left", "from-font left"),
        ] {
            let Some((props, V::Keyword { value })) = declaration("text-underline-position", raw)
            else {
                panic!("underline position must parse: {raw}")
            };
            assert_eq!(props, vec![P::TextUnderlinePosition]);
            assert_eq!(value, expected, "{raw}");
        }
        for keyword in ["auto", "none", "all"] {
            let Some((props, V::Keyword { value })) =
                declaration("text-decoration-skip-ink", keyword)
            else {
                panic!("skip ink must parse: {keyword}")
            };
            assert_eq!(props, vec![P::TextDecorationSkipInk]);
            assert_eq!(value, keyword);
        }
    }

    #[test]
    fn scrollbar_gutter_parses_keyword_sets_in_canonical_order() {
        for (raw, expected) in [
            ("auto", "auto"),
            ("stable", "stable"),
            ("stable both-edges", "stable both-edges"),
            ("BOTH-EDGES STABLE", "stable both-edges"),
        ] {
            let Some((props, V::Keyword { value })) = declaration("scrollbar-gutter", raw) else {
                panic!("scrollbar-gutter must parse: {raw}")
            };
            assert_eq!(props, vec![P::ScrollbarGutter]);
            assert_eq!(value, expected, "{raw}");
        }
        for invalid in [
            "both-edges",
            "stable stable",
            "auto stable",
            "stable both-edges both-edges",
            "",
        ] {
            let Some((props, value)) = declaration("scrollbar-gutter", invalid) else {
                panic!("invalid scrollbar-gutter must keep a declaration: {invalid}")
            };
            assert_eq!(props, vec![P::ScrollbarGutter]);
            assert!(
                matches!(value, V::Unresolved { .. }),
                "{invalid}: {value:?}"
            );
        }
    }

    #[test]
    fn text_decoration_line_combinations_canonicalize_and_ua_lines_stay_unresolved() {
        for (raw, expected) in [
            ("underline", "underline"),
            ("overline underline", "underline overline"),
            (
                "line-through overline underline",
                "underline overline line-through",
            ),
        ] {
            let Some((props, V::Keyword { value })) = declaration("text-decoration-line", raw)
            else {
                panic!("line must parse: {raw}")
            };
            assert_eq!(props, vec![P::TextDecorationLine]);
            assert_eq!(value, expected, "{raw}");
        }
        for (raw, reason_part) in [
            ("blink", "blink is deprecated"),
            ("underline blink", "blink is deprecated"),
            ("spelling-error", "user-agent-defined appearance"),
            ("grammar-error", "user-agent-defined appearance"),
        ] {
            let Some((_, V::Unresolved { reason, .. })) = declaration("text-decoration-line", raw)
            else {
                panic!("line must stay unresolved: {raw}")
            };
            assert!(reason.contains(reason_part), "{raw}: {reason}");
        }
        for raw in [
            "underline underline",
            "none underline",
            "spelling-error underline",
            "center",
        ] {
            let Some((_, value)) = declaration("text-decoration-line", raw) else {
                panic!("invalid line must keep a declaration: {raw}")
            };
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
    }

    #[test]
    fn explicit_grid_tracks_add_up_lengths() {
        for axis in ["grid-template-columns", "grid-template-rows"] {
            let actual = declaration(axis, "calc(1rem + .5rem) 1fr 3rem");
            assert!(actual.is_some());
            assert_eq!(actual, declaration(axis, "1.5rem 1fr 3rem"));
            assert_eq!(
                declaration(axis, "repeat(2, minmax(calc(24px - 2px), 1fr))"),
                declaration(axis, "minmax(22px, 1fr) minmax(22px, 1fr)")
            );
            for raw in [
                "calc(0 + 4px)",
                "calc(1rem+.5rem)",
                "calc(1rem + NaNpx)",
                "calc(var(--width) + .5rem)",
                "calc(3rem + )",
            ] {
                assert!(declaration(axis, raw).is_none(), "{raw}");
            }
            let length = |value, unit| m::Length { value, unit };
            let Some((_, V::Tracks { tracks })) =
                declaration(axis, "calc(50% - 1px) calc(1rem + 4px)")
            else {
                panic!("tracks of two units: {axis}")
            };
            assert_eq!(
                tracks,
                [
                    [
                        length(50.0, m::LengthUnit::Percent),
                        length(-1.0, m::LengthUnit::Px),
                    ],
                    [
                        length(1.0, m::LengthUnit::Rem),
                        length(4.0, m::LengthUnit::Px),
                    ],
                ]
                .map(|terms| m::GridTrack::Length(m::LengthSum::of(terms)))
            );
        }
    }

    #[test]
    fn preview_preserves_known_tracks_without_guessing_variable_arity() {
        let css = "grid-template-columns:1fr var(--size, auto) 1fr;";
        let expected = grid_tracks("1fr auto 1fr");
        assert_eq!(grid_preview(css, "1fr minmax(NaNpx, NaNpx) 1fr"), expected);
        assert_eq!(grid_preview(css, "1fr 50px 1fr"), None);
        assert_eq!(grid_preview(css, "1fr NaNpx 2fr 1fr"), None);
        assert_eq!(grid_preview(css, "1fr var(--NaNpx) 1fr"), None);
        assert_eq!(
            grid_preview("grid-template-columns:1fr var(--x)", "1fr NaNpx"),
            None
        );
        let raw = "calc(var(--icon) + .5rem) 1fr 2rem";
        assert_eq!(
            grid_preview(&format!("grid-template-columns:{raw}"), raw),
            grid_tracks("auto 1fr 2rem")
        );
    }

    #[test]
    fn aspect_ratio_parses_positive_ratio_forms() {
        for raw in ["1280 / 800", "1.6", "auto 1280/800"] {
            let Some((props, V::Number { value })) = declaration("aspect-ratio", raw) else {
                panic!("aspect ratio must parse: {raw}")
            };
            assert_eq!(props, vec![P::AspectRatio]);
            assert!((value - 1.6).abs() < 0.000001);
        }
        let Some((_, V::Keyword { value })) = declaration("aspect-ratio", "auto") else {
            panic!("auto must remain the initial keyword")
        };
        assert_eq!(value, "auto");
        for invalid in ["0", "1 / 0", "auto auto", "1 /"] {
            let Some((_, value)) = declaration("aspect-ratio", invalid) else {
                panic!("invalid aspect ratio must keep a declaration: {invalid}")
            };
            assert!(
                matches!(value, V::Unresolved { .. }),
                "{invalid}: {value:?}"
            );
        }
    }

    #[test]
    fn object_fit_parses_its_closed_keyword_set() {
        for raw in ["fill", "contain", "cover", "none", "SCALE-DOWN"] {
            let Some((props, V::Keyword { value })) = declaration("object-fit", raw) else {
                panic!("object-fit must parse: {raw}")
            };
            assert_eq!(props, vec![P::ReplacedContentFit]);
            assert_eq!(value, raw.to_ascii_lowercase());
        }
        let Some((_, V::Keyword { value })) = declaration("object-fit", "inherit") else {
            panic!("CSS-wide keyword must stay generic")
        };
        assert_eq!(value, "inherit");
        for raw in ["scaleDown", "auto", "fill fill", "var(--fit)", ""] {
            let Some((props, value)) = declaration("object-fit", raw) else {
                panic!("object-fit must keep a declaration: {raw}")
            };
            assert_eq!(props, vec![P::ReplacedContentFit]);
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
    }

    #[test]
    fn object_position_parses_spec_position_forms() {
        let cases = [
            ("center", (0.5, None, 0.5, None)),
            ("top", (0.5, None, 0.0, None)),
            ("25% 75%", (0.25, None, 0.75, None)),
            ("bottom right", (1.0, None, 1.0, None)),
            ("10px 20px", (0.0, Some(10.0), 0.0, Some(20.0))),
            (
                "right 10px bottom 20px",
                (1.0, Some(-10.0), 1.0, Some(-20.0)),
            ),
            (
                "bottom 20px right 10px",
                (1.0, Some(-10.0), 1.0, Some(-20.0)),
            ),
        ];
        for (raw, (x_alignment, x_offset, y_alignment, y_offset)) in cases {
            let Some((props, V::Position { x, y })) = declaration("object-position", raw) else {
                panic!("object-position must parse: {raw}")
            };
            assert_eq!(props, vec![P::ReplacedContentPosition]);
            assert_eq!(x.alignment, x_alignment, "{raw}");
            assert_eq!(x.offset, x_offset.map(m::LengthSum::px), "{raw}");
            assert_eq!(y.alignment, y_alignment, "{raw}");
            assert_eq!(y.offset, y_offset.map(m::LengthSum::px), "{raw}");
        }
        for raw in [
            "top 20px",
            "left 10px top",
            "left 10px top 20px bottom",
            "left 10px bottom 20px right",
            "var(--position)",
            "",
        ] {
            let Some((props, value)) = declaration("object-position", raw) else {
                panic!("object-position must keep a declaration: {raw}")
            };
            assert_eq!(props, vec![P::ReplacedContentPosition]);
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
    }

    #[test]
    fn display_parses_and_canonicalizes_css_display_3_keywords() {
        for (raw, expected) in [
            ("block", "block"),
            ("block flow", "block"),
            ("flow", "block"),
            ("flow-root", "flow-root"),
            ("block flow-root", "flow-root"),
            ("inline", "inline"),
            ("inline flow", "inline"),
            ("inline-block", "inline-block"),
            ("inline flow-root", "inline-block"),
            ("run-in flow", "run-in"),
            ("flex", "flex"),
            ("block flex", "flex"),
            ("inline flex", "inline-flex"),
            ("grid", "grid"),
            ("block grid", "grid"),
            ("INLINE GRID", "inline-grid"),
            ("inline/**/flex", "inline-flex"),
            ("-webkit-flex", "flex"),
            ("-webkit-inline-flex", "inline-flex"),
            ("table", "table"),
            ("inline table", "inline-table"),
            ("ruby", "ruby"),
            ("inline ruby", "ruby"),
            ("run-in flex", "run-in flex"),
            ("table-row", "table-row"),
            ("contents", "contents"),
            ("none", "none"),
            ("list-item", "list-item"),
            ("block flow list-item", "list-item"),
            ("inline list-item", "inline list-item"),
            ("flow-root list-item", "flow-root list-item"),
            ("run-in flow-root list-item", "run-in flow-root list-item"),
        ] {
            let Some((props, V::Keyword { value })) = declaration("display", raw) else {
                panic!("display must parse: {raw}")
            };
            assert_eq!(props, vec![P::Display], "{raw}");
            assert_eq!(value, expected, "{raw}");
        }
        let Some((_, V::Keyword { value })) = declaration("display", "inherit") else {
            panic!("display CSS-wide keyword must stay generic")
        };
        assert_eq!(value, "inherit");
    }

    #[test]
    fn display_leaves_non_grammar_values_unresolved() {
        for raw in [
            "block inline",
            "bl/**/ock",
            "flex grid",
            "block flex grid",
            "list-item flex",
            "list-item list-item",
            "inline-block flex",
            "-webkit-box",
            "var(--display)",
            "",
        ] {
            let Some((props, value)) = declaration("display", raw) else {
                panic!("display must keep a declaration: {raw}")
            };
            assert_eq!(props, vec![P::Display], "{raw}");
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
    }

    #[test]
    fn list_style_image_parses_none_urls_and_gradients() {
        let Some((props, V::Keyword { value })) = declaration("list-style-image", "none") else {
            panic!("none must parse")
        };
        assert_eq!(props, vec![P::ListStyleImage]);
        assert_eq!(value, "none");
        for raw in [
            "url(marker.png)",
            "url('markers/dot.svg')",
            "linear-gradient(#ff0000, #0000ff)",
        ] {
            let Some((props, V::Image { paint, .. })) = declaration("list-style-image", raw) else {
                panic!("image must parse: {raw}")
            };
            assert_eq!(props, vec![P::ListStyleImage]);
            assert!(!matches!(paint, m::FillPaint::Solid { .. }), "{raw}");
        }
        for raw in ["image-set(url(a.png) 1x)", "var(--marker)", ""] {
            let Some((_, value)) = declaration("list-style-image", raw) else {
                panic!("unsupported image must keep a declaration: {raw}")
            };
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
    }

    #[test]
    fn list_style_position_parses_only_its_keywords() {
        for raw in ["inside", "OUTSIDE"] {
            let Some((props, V::Keyword { value })) = declaration("list-style-position", raw)
            else {
                panic!("position must parse: {raw}")
            };
            assert_eq!(props, vec![P::ListStylePosition]);
            assert!(matches!(value.as_str(), "inside" | "outside"), "{raw}");
        }
        let Some((_, value)) = declaration("list-style-position", "center") else {
            panic!("invalid position must keep a declaration")
        };
        assert!(matches!(value, V::Unresolved { .. }));
    }

    #[test]
    fn stacking_values_are_typed() {
        for (raw, expected) in [("0", 0.0), ("-1", -1.0), (" 7 ", 7.0)] {
            assert_eq!(
                declaration("z-index", raw),
                Some((vec![P::ZIndex], V::Number { value: expected }))
            );
        }
        for raw in ["auto", "isolate"] {
            assert_eq!(
                declaration("isolation", raw),
                Some((vec![P::Isolation], V::Keyword { value: raw.into() }))
            );
        }
    }

    #[test]
    fn visibility_parses_css_keywords_and_leaves_invalid_values_unresolved() {
        for raw in ["visible", "hidden", "collapse", "HIDDEN"] {
            let Some((props, V::Keyword { value })) = declaration("visibility", raw) else {
                panic!("visibility must parse: {raw}");
            };
            assert_eq!(props, vec![P::Visibility]);
            assert_eq!(value, raw.to_ascii_lowercase());
        }
        for invalid in ["none", "0", "visible hidden"] {
            let Some((props, value)) = declaration("visibility", invalid) else {
                panic!("invalid visibility must keep a declaration: {invalid}");
            };
            assert_eq!(props, vec![P::Visibility]);
            assert!(
                matches!(value, V::Unresolved { .. }),
                "{invalid}: {value:?}"
            );
        }
    }

    #[test]
    fn scale_parses_numbers_percentages_and_calc() {
        let scale = |raw: &str| {
            let Some((props, V::Transforms { operations })) = declaration("scale", raw) else {
                panic!("scale must parse: {raw}")
            };
            assert_eq!(props, vec![P::Transform]);
            let [m::TransformOperation::Scale(operation)] = operations.as_slice() else {
                panic!("expected one scale operation for {raw}: {operations:?}")
            };
            (operation.scale.x, operation.scale.y)
        };
        assert_eq!(scale("2"), (2.0, 2.0));
        assert_eq!(scale("2 3"), (2.0, 3.0));
        assert_eq!(scale("50%"), (0.5, 0.5));
        assert_eq!(scale("100% 25%"), (1.0, 0.25));
        assert_eq!(
            scale("2 3 1"),
            (2.0, 3.0),
            "an exact z of 1 is two-dimensional"
        );
        assert_eq!(scale("2 3 100%"), (2.0, 3.0));
        assert_eq!(scale("calc(.25 * 4)"), (1.0, 1.0));
        assert_eq!(scale("calc(100% / 2)"), (0.5, 0.5));
        assert_eq!(scale("-1"), (-1.0, -1.0), "negative scale mirrors");
    }

    #[test]
    fn scale_leaves_invalid_values_unresolved() {
        for raw in ["none", "2 3 4 5", "abc", "2px", ""] {
            let Some((props, value)) = declaration("scale", raw) else {
                panic!("scale must keep a declaration: {raw}")
            };
            assert_eq!(props, vec![P::Transform]);
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
        let Some((_, V::Transforms { operations })) = declaration("scale", "2 3 0.5") else {
            panic!("a 3D scale parses")
        };
        let [m::TransformOperation::Scale(operation)] = operations.as_slice() else {
            panic!("expected one scale operation: {operations:?}")
        };
        assert_eq!(operation.scale.z, Some(0.5));
    }

    #[test]
    fn rotate_parses_2d_angles_z_axis_and_calc() {
        let rotate = |raw: &str| {
            let Some((props, V::Transforms { operations })) = declaration("rotate", raw) else {
                panic!("rotate must parse: {raw}")
            };
            assert_eq!(props, vec![P::Transform]);
            let [m::TransformOperation::Rotate(operation)] = operations.as_slice() else {
                panic!("expected one rotate operation for {raw}: {operations:?}")
            };
            operation.rotate.degrees
        };
        assert_eq!(rotate("0deg"), 0.0);
        assert_eq!(rotate("-90deg"), -90.0);
        assert_eq!(rotate("0.25turn"), 90.0);
        assert_eq!(rotate("100grad"), 90.0);
        assert!((rotate("3.141592653589793rad") - 180.0).abs() < 1e-9);
        assert_eq!(rotate("z 45deg"), 45.0);
        assert_eq!(rotate("45deg z"), 45.0);
        assert_eq!(rotate("0 0 1 30deg"), 30.0);
        assert_eq!(rotate("0 0 -2 30deg"), -30.0);
        assert_eq!(rotate("calc(90deg * -1)"), -90.0);
        assert_eq!(rotate("calc(0.25turn + 45deg)"), 135.0);
    }

    #[test]
    fn rotate_leaves_none_and_invalid_values_unresolved() {
        for raw in ["none", "0", "45px", "abc", ""] {
            let Some((props, value)) = declaration("rotate", raw) else {
                panic!("rotate must keep a declaration: {raw}")
            };
            assert_eq!(props, vec![P::Transform]);
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
        for raw in ["x 45deg", "y 45deg", "1 0 0 45deg"] {
            let Some((_, V::Transforms { operations })) = declaration("rotate", raw) else {
                panic!("a 3D rotation parses: {raw}")
            };
            assert!(
                matches!(operations.as_slice(), [m::TransformOperation::Rotate3d(_)]),
                "{raw}: {operations:?}"
            );
        }
    }

    #[test]
    fn translate_and_transform_evaluate_length_math_functions() {
        let calc = "calc(calc(1 / 2 * 100%) * -1)";
        for property in ["translate", "transform"] {
            let raw = if property == "translate" {
                format!("{calc} {calc}")
            } else {
                format!("translate({calc}, {calc})")
            };
            let Some((_, V::Transforms { operations })) = declaration(property, &raw) else {
                panic!("{property} must evaluate calc lengths: {raw}")
            };
            let [m::TransformOperation::Translate(translate)] = operations.as_slice() else {
                panic!("expected one translate operation for {property}: {operations:?}")
            };
            assert_eq!(translate.translate.x.value, -50.0);
            assert_eq!(translate.translate.x.unit, m::LengthUnit::Percent);
            assert_eq!(translate.translate.y.value, -50.0);
            assert_eq!(translate.translate.y.unit, m::LengthUnit::Percent);
        }

        let Some((_, V::Transforms { operations })) =
            declaration("translate", "0 calc(.25rem * -52)")
        else {
            panic!("translate must evaluate number and length products")
        };
        let [m::TransformOperation::Translate(translate)] = operations.as_slice() else {
            panic!("expected one translate operation: {operations:?}")
        };
        assert_eq!(translate.translate.y.value, -13.0);
        assert_eq!(translate.translate.y.unit, m::LengthUnit::Rem);
    }

    #[test]
    fn word_spacing_keeps_normal_signed_lengths_and_percentages() {
        for raw in ["normal", "NORMAL"] {
            assert!(
                matches!(declaration("word-spacing",raw), Some((props,V::Keyword {value})) if props == [P::WordSpacing] && value == "normal")
            );
        }
        for (raw, expected) in [("0", 0.), ("-3px", -3.), ("calc(2px + 1px)", 3.)] {
            assert!(
                matches!(declaration("word-spacing",raw), Some((props,V::Length {value,unit:m::LengthUnit::Px})) if props == [P::WordSpacing] && value == expected)
            );
        }
        // CSS Text 4 §7.2: percentages are of the font size.
        assert!(
            matches!(declaration("word-spacing","30%"), Some((props,V::Length {value,unit:m::LengthUnit::Percent})) if props == [P::WordSpacing] && value == 30.)
        );
        assert!(
            matches!(declaration("word-spacing","calc(1px + 5%)"), Some((props,V::LengthExpression {..})) if props == [P::WordSpacing])
        );
        assert!(
            matches!(declaration("word-spacing","invalid"), Some((props,V::Unresolved {..})) if props == [P::WordSpacing])
        );
    }

    #[test]
    fn text_indent_parses_lengths_percentages_and_calc() {
        let Some((props, V::Length { value, unit })) = declaration("text-indent", "2.5em") else {
            panic!("text-indent length must parse");
        };
        assert_eq!(props, vec![P::TextIndent]);
        assert!((value - 2.5).abs() < 0.000001);
        assert_eq!(unit, m::LengthUnit::Em);

        let Some((_, V::Length { value, unit })) = declaration("text-indent", "-20%") else {
            panic!("text-indent percentage must parse");
        };
        assert!((value + 20.0).abs() < 0.000001);
        assert_eq!(unit, m::LengthUnit::Percent);

        let Some((_, V::Length { value, unit })) = declaration("text-indent", "calc(2ch + 1ch)")
        else {
            panic!("text-indent commensurate calc must parse");
        };
        assert!((value - 3.0).abs() < 0.000001);
        assert_eq!(unit, m::LengthUnit::Ch);

        let Some((_, V::Keyword { value })) = declaration("text-indent", "inherit") else {
            panic!("text-indent CSS-wide keyword must parse");
        };
        assert_eq!(value, "inherit");
    }

    #[test]
    fn text_indent_leaves_line_selection_modifiers_and_invalid_values_unresolved() {
        for raw in [
            "2em hanging",
            "each-line 10px",
            "hanging each-line 0",
            "2em 3em",
            "hanging",
            "",
        ] {
            let Some((props, value)) = declaration("text-indent", raw) else {
                panic!("text-indent must keep a declaration: {raw}");
            };
            assert_eq!(props, vec![P::TextIndent]);
            assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
        }
        let Some((props, value)) = declaration("text-indent", "calc(1px + 1%)") else {
            panic!("text-indent must keep a percentage calculation");
        };
        assert_eq!(props, vec![P::TextIndent]);
        assert!(
            matches!(value, V::LengthExpression { .. }),
            "calc(1px + 1%): {value:?}"
        );
    }

    #[test]
    fn tab_size_parses_non_negative_numbers_and_lengths() {
        let Some((props, V::Number { value })) = declaration("tab-size", "4") else {
            panic!("tab-size number must parse");
        };
        assert_eq!(props, vec![P::TabSize]);
        assert!((value - 4.0).abs() < 0.000001);

        let Some((props, V::Length { value, unit })) = declaration("tab-size", "16px") else {
            panic!("tab-size length must parse");
        };
        assert_eq!(props, vec![P::TabSize]);
        assert!((value - 16.0).abs() < 0.000001);
        assert_eq!(unit, m::LengthUnit::Px);

        for invalid in ["-2", "50%", "auto"] {
            let Some((props, value)) = declaration("tab-size", invalid) else {
                panic!("invalid tab-size must keep a declaration: {invalid}");
            };
            assert_eq!(props, vec![P::TabSize]);
            assert!(
                matches!(value, V::Unresolved { .. }),
                "{invalid}: {value:?}"
            );
        }
    }

    #[test]
    fn zoom_parses_numbers_percentages_calc_and_legacy_normal() {
        for (raw, expected) in [
            ("2", 2.0),
            ("50%", 0.5),
            ("150%", 1.5),
            ("calc(1 - 0.5)", 0.5),
            ("CALC(1 - 0.5)", 0.5),
            ("Min(200%, 150%)", 1.5),
            ("MAX(1, 1.5)", 1.5),
            ("Clamp(0.5, 1.25, 2)", 1.25),
            ("calc(100% - 50%)", 0.5),
            ("calc(50% * 2)", 1.0),
            ("normal", 1.0),
            ("0", 1.0),
            ("0%", 1.0),
            ("-0", 1.0),
            ("-0%", 1.0),
        ] {
            let Some((props, V::Number { value })) = declaration("zoom", raw) else {
                panic!("zoom must parse as a number: {raw}");
            };
            assert_eq!(props, vec![P::Zoom]);
            assert!((value - expected).abs() < 0.000001, "{raw}: {value}");
        }
        let Some((_, V::Keyword { value })) = declaration("zoom", "inherit") else {
            panic!("zoom CSS-wide keyword must parse");
        };
        assert_eq!(value, "inherit");
    }

    #[test]
    fn zoom_leaves_reset_negative_and_non_numeric_values_unresolved() {
        for (raw, reason) in [
            ("reset", "standardized"),
            ("RESET", "standardized"),
            ("-1", "Negative"),
            ("CALC(-1)", "Negative"),
            ("calc(1px)", "Unsupported"),
            ("CALC(1px)", "Unsupported"),
            ("auto", "Unsupported"),
            ("", "Unsupported"),
        ] {
            let Some((props, value)) = declaration("zoom", raw) else {
                panic!("zoom must keep a declaration: {raw}");
            };
            assert_eq!(props, vec![P::Zoom]);
            let V::Unresolved { reason: actual, .. } = value else {
                panic!("{raw}: expected unresolved, got {value:?}");
            };
            assert!(actual.contains(reason), "{raw}: {actual}");
        }
    }

    #[test]
    fn auto_fit_minimum_preserves_token_boundaries_and_nonnegative_breadths() {
        let name = "grid-template-columns";
        let (_, value) =
            declaration(name, "repeat( auto-fit , minmax( 10% , 1fr ) )").expect("auto-fit");
        assert_eq!(
            crate::properties::projected(name, &value),
            vec![P::GridColumnMinimum]
        );
        for bad in [
            "repeat(auto- fit,minmax(24px,1fr))",
            "repeat(auto-fit,minmax(2 4px,1fr))",
            "repeat(auto-fit,minmax(-24px,1fr))",
            "repeat(auto-fit,minmax(24px,1 fr))",
            "repeat(auto-fit,minmax(24px,1fr), 1fr)",
        ] {
            assert!(declaration(name, bad).is_none(), "{bad}");
        }
        let unknown = V::Unresolved {
            text: "var(--cols)".into(),
            reason: "unknown tracks".into(),
            refinement: None,
        };
        assert_eq!(
            crate::properties::projected(name, &unknown),
            vec![P::GridTemplateColumns, P::GridColumnMinimum]
        );
    }

    #[test]
    fn bare_minmax_grid_columns_are_public_tracks_before_auto_fit_projection() {
        let Some((props, V::Tracks { tracks })) =
            declaration("grid-template-columns", "minmax(0,1fr)")
        else {
            panic!("bare minmax column list must parse as public tracks");
        };
        assert_eq!(props, vec![P::GridTemplateColumns]);
        assert_eq!(tracks.len(), 1);

        let Some((props, value)) =
            declaration("grid-template-columns", "repeat(auto-fit,minmax(92px,1fr))")
        else {
            panic!("auto-fit minimum projection must keep a declaration");
        };
        assert_eq!(props, vec![P::GridColumnMinimum]);
        assert!(!matches!(value, V::Tracks { .. }));
    }
    #[test]
    fn font_feature_settings_parse_tags_values_and_duplicate_precedence() {
        let Some((props, V::FontFeatures { settings })) = declaration(
            "font-feature-settings",
            "\"tnum\" 1, 'liga' off, \"tnum\" 0",
        ) else {
            panic!("font-feature-settings must parse");
        };
        assert_eq!(props, vec![P::FontFeatures]);
        assert_eq!(settings.len(), 2);
        assert_eq!(settings[0].tag, "liga");
        assert_eq!(settings[0].value, 0);
        assert_eq!(settings[1].tag, "tnum");
        assert_eq!(settings[1].value, 0);
        assert!(matches!(
            declaration("font-feature-settings", "normal").expect("normal").1,
            V::Keyword { ref value } if value == "normal"
        ));
        for invalid in ["tnum", "\"tnum\" -1", "\"tnum\" 1 2", "\"toolong\""] {
            assert!(
                matches!(
                    declaration("font-feature-settings", invalid)
                        .expect("kept")
                        .1,
                    V::Unresolved { .. }
                ),
                "{invalid}"
            );
        }
    }

    #[test]
    fn font_variation_settings_parse_finite_axis_values() {
        let Some((props, V::FontVariationAxes { axes })) = declaration(
            "font-variation-settings",
            "\"wght\" 700, \"slnt\" calc(1 - 13)",
        ) else {
            panic!("font-variation-settings must parse");
        };
        assert_eq!(props, vec![P::FontVariationAxes]);
        assert_eq!(axes.len(), 2);
        assert_eq!(axes[0].tag, "slnt");
        assert!((axes[0].value + 12.0).abs() < 0.000001);
        assert_eq!(axes[1].tag, "wght");
        assert!((axes[1].value - 700.0).abs() < 0.000001);
        assert!(
            axes.iter()
                .all(|axis| axis.origin == m::FontVariationAxisOrigin::Explicit)
        );
    }

    #[test]
    fn font_variant_numeric_and_ligatures_map_spec_feature_tags() {
        let Some((_, V::FontFeatures { settings })) =
            declaration("font-variant-numeric", "tabular-nums slashed-zero")
        else {
            panic!("font-variant-numeric must parse");
        };
        assert_eq!(
            settings
                .iter()
                .map(|setting| (setting.tag.as_str(), setting.value))
                .collect::<Vec<_>>(),
            vec![("tnum", 1), ("zero", 1)]
        );
        assert!(matches!(
            declaration("font-variant-numeric", "tabular-nums proportional-nums")
                .expect("kept")
                .1,
            V::Unresolved { .. }
        ));

        let Some((_, V::FontFeatures { settings })) =
            declaration("font-variant-ligatures", "no-common-ligatures contextual")
        else {
            panic!("font-variant-ligatures must parse");
        };
        assert_eq!(
            settings
                .iter()
                .map(|setting| (setting.tag.as_str(), setting.value))
                .collect::<Vec<_>>(),
            vec![("calt", 1), ("clig", 0), ("liga", 0)]
        );
        let Some((_, V::FontFeatures { settings })) = declaration("font-variant-ligatures", "none")
        else {
            panic!("none must parse");
        };
        assert!(
            settings
                .iter()
                .any(|setting| setting.tag == "liga" && setting.value == 0)
        );
    }

    #[test]
    fn font_variant_caps_position_east_asian_and_width_map_feature_inputs() {
        for (property, raw, expected) in [
            (
                "font-variant-caps",
                "all-small-caps",
                vec![("c2sc", 1), ("smcp", 1)],
            ),
            ("font-variant-position", "super", vec![("sups", 1)]),
            (
                "font-variant-east-asian",
                "ruby full-width",
                vec![("fwid", 1), ("ruby", 1)],
            ),
        ] {
            let Some((_, V::FontFeatures { settings })) = declaration(property, raw) else {
                panic!("{property} must parse");
            };
            assert_eq!(
                settings
                    .iter()
                    .map(|setting| (setting.tag.as_str(), setting.value))
                    .collect::<Vec<_>>(),
                expected,
                "{property}: {raw}"
            );
        }
        let Some((_, V::FontVariationAxes { axes })) = declaration("font-stretch", "condensed")
        else {
            panic!("font-stretch alias must parse");
        };
        assert_eq!(axes.len(), 1);
        assert_eq!(axes[0].tag, "wdth");
        assert!((axes[0].value - 75.0).abs() < 0.000001);
    }
}
