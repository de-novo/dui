//! CSS background-fill parsing into the platform-neutral layered-fill value.
//! This parser is deliberately bounded: unsupported grammar stays unresolved upstream
//! rather than dropping a layer or guessing interpolation behavior.
use crate::value::{color, length};
use dui_core::source_model::{self as m, StyleValue as V};

fn fill_length(raw: &str) -> Option<m::Length> {
    match length(raw)? {
        V::Length { value, unit } => Some(m::Length { value, unit }),
        V::Clamp { .. }
        | V::LengthExpression { .. }
        | V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => None,
    }
}

const NONE: m::FillPosition = m::FillPosition {
    x: m::FillAxisPosition {
        alignment: 0.0,
        offset: None,
    },
    y: m::FillAxisPosition {
        alignment: 0.0,
        offset: None,
    },
};

pub(super) fn default_position() -> m::FillPosition {
    NONE.clone()
}
fn center_position() -> m::FillPosition {
    m::FillPosition {
        x: m::FillAxisPosition {
            alignment: 0.5,
            offset: None,
        },
        y: m::FillAxisPosition {
            alignment: 0.5,
            offset: None,
        },
    }
}
pub(super) fn default_repeat() -> m::FillRepeat {
    m::FillRepeat {
        x: m::FillRepeatMode::Repeat,
        y: m::FillRepeatMode::Repeat,
    }
}

pub fn parse_layers(raw: &str) -> Option<Vec<m::FillLayer>> {
    let mut layers = Vec::new();
    for part in split_top(raw, ',')? {
        let part = part.trim();
        if part.eq_ignore_ascii_case("none") {
            continue;
        }
        let paint = parse_paint(part)?;
        layers.push(m::FillLayer {
            paint,
            size: Some(m::FillSize::Auto),
            position: Some(default_position()),
            repeat: Some(default_repeat()),
            clip: Some(m::FillBox::BorderBox),
            origin: Some(m::FillBox::PaddingBox),
        });
    }
    // CSS writes the front-most layer first. The neutral value uses painter order.
    layers.reverse();
    Some(layers)
}

// The CSS function and URL scheme are case insensitive. Paths, queries and
// fragments can be case sensitive. Unsupported tokens stay unresolved.
fn image_reference(argument: &str) -> Option<m::FillImageReference> {
    let token = argument.trim();
    let url = match token.chars().next()? {
        quote @ ('\'' | '"') => {
            let quoted = token.strip_prefix(quote)?.strip_suffix(quote)?;
            if quoted.contains(quote) {
                return None;
            }
            quoted
        }
        _ if token.contains(['\'', '"', '(', ')']) || token.chars().any(char::is_whitespace) => {
            return None;
        }
        _ => token,
    };
    if url.is_empty() || url.contains('\\') || url.chars().any(char::is_control) {
        return None;
    }
    if let Some((scheme, rest)) = url.split_once("://")
        && (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
    {
        let authority = rest.split(['/', '?', '#']).next()?;
        if authority.is_empty()
            || authority.contains('@')
            || authority.chars().any(char::is_whitespace)
        {
            return None;
        }
        return Some(m::FillImageReference::External {
            url: format!("{}://{rest}", scheme.to_ascii_lowercase()),
        });
    }
    let path = url.split(['?', '#']).next()?.trim_start_matches("./");
    if path.contains(':') || path.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return None;
    }
    Some(m::FillImageReference::Project { path: path.into() })
}

/// Parse the bounded `<image>` subset shared by image-content properties.
/// Unsupported image functions stay unparseable here rather than being coerced.
pub fn parse_image_paint(raw: &str) -> Option<m::FillPaint> {
    parse_paint(raw)
}

fn parse_paint(raw: &str) -> Option<m::FillPaint> {
    let lower = raw.to_ascii_lowercase();
    if lower == "none" {
        return None;
    }
    if lower.starts_with("url(") {
        let argument = raw.get(4..)?.strip_suffix(')')?;
        return Some(m::FillPaint::Image {
            reference: image_reference(argument)?,
        });
    }
    for (prefix, repeating) in [
        ("repeating-linear-gradient(", true),
        ("linear-gradient(", false),
        ("repeating-radial-gradient(", true),
        ("radial-gradient(", false),
        ("repeating-conic-gradient(", true),
        ("conic-gradient(", false),
    ] {
        if let Some(inner) = lower
            .strip_prefix(prefix)
            .and_then(|_| raw.strip_suffix(')'))
        {
            let inner = &inner[prefix.len()..];
            return parse_gradient(prefix, inner, repeating);
        }
    }
    None
}

fn parse_gradient(prefix: &str, inner: &str, repeating: bool) -> Option<m::FillPaint> {
    let parts = split_top(inner, ',')?;
    if parts.len() < 2 {
        return None;
    }
    if prefix.contains("linear") {
        let mut first = parts[0].trim();
        let mut angle = 180.0; // CSS initial: to bottom.
        let stops_start = if parse_stop(first).is_some() {
            0
        } else if let Some(a) = first
            .strip_suffix("deg")
            .and_then(|v| v.trim().parse::<f64>().ok())
        {
            angle = a;
            1
        } else if first.starts_with("to ") {
            first = &first[3..];
            let mut x: f64 = 0.0;
            let mut y: f64 = 0.0;
            for word in first.split_ascii_whitespace() {
                match word {
                    "top" => y -= 1.0,
                    "bottom" => y += 1.0,
                    "left" => x -= 1.0,
                    "right" => x += 1.0,
                    _ => return None,
                }
            }
            angle = if x == 0.0 && y == 0.0 {
                return None;
            } else if x != 0.0 && y != 0.0 {
                // A corner-directed gradient angle depends on the box aspect ratio.
                // The neutral value is a single fixed angle, so it cannot represent
                // this grammar without guessing.
                return None;
            } else {
                y.atan2(x).to_degrees() + 90.0
            };
            1
        } else {
            0
        };
        if stops_start == 1 && parts.len() < 3 {
            return None;
        }
        let stops = parse_stops(&parts[stops_start..])?;
        return Some(m::FillPaint::LinearGradient {
            angle,
            stops,
            repeating,
        });
    }
    if prefix.contains("radial") {
        let mut shape = m::FillRadialShape::Ellipse;
        let mut extent = m::FillRadialExtent::FarthestCorner;
        let mut center = center_position();
        let mut stop_index = 0;
        let first = parts[0].trim();
        if parse_stop(first).is_none() {
            let words = words(first);
            let mut at = None;
            let mut i = 0;
            let mut consumed = false;
            while i < words.len() {
                match words[i].as_str() {
                    "circle" => {
                        shape = m::FillRadialShape::Circle;
                        consumed = true;
                    }
                    "ellipse" => {
                        shape = m::FillRadialShape::Ellipse;
                        consumed = true;
                    }
                    "closest-side" => {
                        extent = m::FillRadialExtent::ClosestSide;
                        consumed = true;
                    }
                    "farthest-side" => {
                        extent = m::FillRadialExtent::FarthestSide;
                        consumed = true;
                    }
                    "closest-corner" => {
                        extent = m::FillRadialExtent::ClosestCorner;
                        consumed = true;
                    }
                    "farthest-corner" => {
                        extent = m::FillRadialExtent::FarthestCorner;
                        consumed = true;
                    }
                    "at" => {
                        at = Some(i + 1);
                        consumed = true;
                        break;
                    }
                    _ => break,
                }
                i += 1;
            }
            if let Some(start) = at {
                center = parse_position(&words[start..].join(" "))?;
                consumed = true;
            }
            if !consumed {
                return None;
            }
            stop_index = 1;
        }
        if parts.len() < stop_index + 2 {
            return None;
        }
        let stops = parse_stops(&parts[stop_index..])?;
        return Some(m::FillPaint::RadialGradient {
            shape,
            extent,
            center,
            stops,
            repeating,
        });
    }
    if prefix.contains("conic") {
        let mut from_angle = 0.0;
        let mut center = center_position();
        let mut stop_index = 0;
        let first = parts[0].trim();
        if parse_stop(first).is_none() {
            let words = words(first);
            let mut i = 0;
            if words.first().is_some_and(|w| w == "from") {
                from_angle = words.get(1)?.strip_suffix("deg")?.parse().ok()?;
                i = 2;
            }
            if words.get(i).is_some_and(|w| w == "at") {
                center = parse_position(&words[i + 1..].join(" "))?;
            } else if i == 0 {
                return None;
            }
            stop_index = 1;
        }
        if parts.len() < stop_index + 2 {
            return None;
        }
        let stops = parse_stops(&parts[stop_index..])?;
        return Some(m::FillPaint::ConicGradient {
            from_angle,
            center,
            stops,
            repeating,
        });
    }
    None
}

fn parse_stops(parts: &[&str]) -> Option<Vec<m::FillColorStop>> {
    let mut stops = Vec::new();
    for part in parts {
        stops.push(parse_stop(part.trim())?);
    }
    (stops.len() >= 2).then_some(stops)
}

// Parse `<color> [position] [position]`. Double positions become a start/end range.
fn parse_stop(raw: &str) -> Option<m::FillColorStop> {
    let ws = words(raw);
    if ws.is_empty() {
        return None;
    }
    let color_end = color_token_len(raw)?;
    let color = parse_color(&raw[..color_end])?;
    let rest = raw[color_end..].trim();
    let positions = if rest.is_empty() {
        vec![]
    } else {
        rest.split_ascii_whitespace()
            .map(fill_length)
            .collect::<Option<Vec<_>>>()?
    };
    if positions.len() > 2 {
        return None;
    }
    Some(m::FillColorStop {
        color,
        start: positions.first().cloned(),
        end: positions.get(1).cloned(),
    })
}

fn color_token_len(raw: &str) -> Option<usize> {
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("transparent") {
        return Some("transparent".len());
    }
    if lower.starts_with('#') {
        return Some(raw.find(char::is_whitespace).unwrap_or(raw.len()));
    }
    for prefix in ["rgb(", "rgba(", "oklch(", "color-mix("] {
        if lower.starts_with(prefix) {
            let mut depth = 0;
            for (i, ch) in raw.char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i + 1);
                        }
                    }
                    _ => {}
                }
            }
            return None;
        }
    }
    None
}

fn parse_color(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("transparent") {
        return Some("#00000000".into());
    }
    if let V::Color { value, .. } = color(raw)? {
        return Some(value);
    }
    let lower = raw.to_ascii_lowercase();
    let inner = lower
        .strip_prefix("rgb(")
        .or_else(|| lower.strip_prefix("rgba("))?
        .strip_suffix(')')?;
    parse_rgb(inner)
}

fn parse_rgb(inner: &str) -> Option<String> {
    let (parts, alpha) = if inner.contains('/') {
        let (color, alpha) = inner.split_once('/')?;
        (
            words(color),
            alpha.trim().parse::<f64>().ok().or_else(|| {
                alpha
                    .strip_suffix('%')?
                    .parse::<f64>()
                    .ok()
                    .map(|v| v / 100.0)
            })?,
        )
    } else if inner.contains(',') {
        let p: Vec<_> = inner.split(',').map(str::trim).collect();
        if p.len() == 3 {
            (p.iter().map(|s| s.to_string()).collect(), 1.0)
        } else if p.len() == 4 {
            (
                p[..3].iter().map(|s| s.to_string()).collect(),
                p[3].parse().ok()?,
            )
        } else {
            return None;
        }
    } else {
        (words(inner), 1.0)
    };
    if parts.len() != 3 || !(0.0..=1.0).contains(&alpha) {
        return None;
    }
    let mut hex = String::from('#');
    for part in parts {
        let n = if let Some(percent) = part.strip_suffix('%') {
            percent.parse::<f64>().ok()? * 255.0 / 100.0
        } else {
            part.parse::<f64>().ok()?
        };
        if !(0.0..=255.0).contains(&n) {
            return None;
        }
        hex.push_str(&format!("{:02x}", n.round() as u8));
    }
    if alpha < 1.0 {
        hex.push_str(&format!("{:02x}", (alpha * 255.0).round() as u8));
    }
    Some(hex)
}

pub fn parse_size(raw: &str) -> Option<m::FillSize> {
    let ws = words(raw);
    match ws.as_slice() {
        [one] if one == "auto" => Some(m::FillSize::Auto),
        [one] if one == "cover" => Some(m::FillSize::Cover),
        [one] if one == "contain" => Some(m::FillSize::Contain),
        [w] => Some(m::FillSize::Explicit {
            width: if w == "auto" {
                None
            } else {
                Some(fill_length(w)?)
            },
            height: None,
        }),
        [w, h] => Some(m::FillSize::Explicit {
            width: if w == "auto" {
                None
            } else {
                Some(fill_length(w)?)
            },
            height: if h == "auto" {
                None
            } else {
                Some(fill_length(h)?)
            },
        }),
        _ => None,
    }
}

pub fn parse_repeat(raw: &str) -> Option<m::FillRepeat> {
    fn mode(raw: &str) -> Option<m::FillRepeatMode> {
        Some(match raw {
            "repeat" => m::FillRepeatMode::Repeat,
            "no-repeat" => m::FillRepeatMode::NoRepeat,
            "space" => m::FillRepeatMode::Space,
            "round" => m::FillRepeatMode::Round,
            _ => return None,
        })
    }
    let ws = words(raw);
    match ws.as_slice() {
        [one] if one == "repeat-x" => Some(m::FillRepeat {
            x: m::FillRepeatMode::Repeat,
            y: m::FillRepeatMode::NoRepeat,
        }),
        [one] if one == "repeat-y" => Some(m::FillRepeat {
            x: m::FillRepeatMode::NoRepeat,
            y: m::FillRepeatMode::Repeat,
        }),
        [one] => {
            let v = mode(one)?;
            Some(m::FillRepeat { x: v, y: v })
        }
        [x, y] => Some(m::FillRepeat {
            x: mode(x)?,
            y: mode(y)?,
        }),
        _ => None,
    }
}

pub fn parse_box(raw: &str) -> Option<m::FillBox> {
    Some(match raw {
        "border-box" => m::FillBox::BorderBox,
        "padding-box" => m::FillBox::PaddingBox,
        "content-box" => m::FillBox::ContentBox,
        _ => return None,
    })
}

pub fn parse_position(raw: &str) -> Option<m::FillPosition> {
    // CSS keywords and units are ASCII case-insensitive. Position components contain no
    // case-sensitive identifiers or strings, so normalize each component once.
    let ws = words(raw)
        .into_iter()
        .map(|word| word.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let length_percentage_axis = |word: &str| -> Option<m::FillAxisPosition> {
        if let Some(percent) = word.strip_suffix('%') {
            return Some(m::FillAxisPosition {
                alignment: percent.parse::<f64>().ok()? / 100.0,
                offset: None,
            });
        }
        let offset = fill_length(word)?;
        Some(m::FillAxisPosition {
            alignment: 0.0,
            offset: Some(offset),
        })
    };
    let keyword_axis = |word: &str, horizontal: bool| -> Option<m::FillAxisPosition> {
        let alignment = match (word, horizontal) {
            ("left", true) | ("top", false) => 0.0,
            ("right", true) | ("bottom", false) => 1.0,
            ("center", _) => 0.5,
            _ => return None,
        };
        Some(m::FillAxisPosition {
            alignment,
            offset: None,
        })
    };
    let axis = |word: &str, horizontal: bool| -> Option<m::FillAxisPosition> {
        keyword_axis(word, horizontal).or_else(|| length_percentage_axis(word))
    };
    let center = || m::FillAxisPosition {
        alignment: 0.5,
        offset: None,
    };
    let horizontal_keyword = |word: &str| matches!(word, "left" | "right" | "center");
    let vertical_keyword = |word: &str| matches!(word, "top" | "bottom" | "center");
    match ws.as_slice() {
        [one] => {
            let one = one.as_str();
            // CSS Backgrounds 3 §2.6 keeps the historical one-keyword form: a vertical
            // keyword supplies the vertical axis and the omitted horizontal axis is center.
            if matches!(one, "top" | "bottom") {
                Some(m::FillPosition {
                    x: center(),
                    y: keyword_axis(one, false)?,
                })
            } else {
                Some(m::FillPosition {
                    x: axis(one, true)?,
                    y: center(),
                })
            }
        }
        [first, second] => {
            let first = first.as_str();
            let second = second.as_str();
            // The keyword-only production is unordered (`&&` in the CSS Values
            // `<position>` grammar), so `bottom right` and `right bottom` are the
            // same position. Ambiguous centers backtrack onto the opposite axes.
            let first_is_keyword = horizontal_keyword(first) || vertical_keyword(first);
            let second_is_keyword = horizontal_keyword(second) || vertical_keyword(second);
            if first_is_keyword && second_is_keyword {
                if horizontal_keyword(first) && vertical_keyword(second) {
                    return Some(m::FillPosition {
                        x: keyword_axis(first, true)?,
                        y: keyword_axis(second, false)?,
                    });
                }
                if vertical_keyword(first) && horizontal_keyword(second) {
                    return Some(m::FillPosition {
                        x: keyword_axis(second, true)?,
                        y: keyword_axis(first, false)?,
                    });
                }
                return None;
            }
            Some(m::FillPosition {
                x: axis(first, true)?,
                y: axis(second, false)?,
            })
        }
        // Edge-offset forms such as `right 10px bottom 20px` are normalized into
        // alignment+offset. Generic `<position>` accepts the two axis pairs in either order
        // and explicitly rejects the three-value background-position legacy form.
        [a, b, c, d] => {
            let edge_axis = |edge: &str, offset: &str, horizontal: bool| {
                let positive = if horizontal {
                    edge == "right"
                } else {
                    edge == "bottom"
                };
                if horizontal {
                    if !matches!(edge, "left" | "right") {
                        return None;
                    }
                } else if !matches!(edge, "top" | "bottom") {
                    return None;
                }
                let mut v = fill_length(offset)?;
                if positive {
                    v.value = -v.value;
                }
                Some(m::FillAxisPosition {
                    alignment: if positive { 1.0 } else { 0.0 },
                    offset: Some(v),
                })
            };
            let pair = |edge: &str, offset: &str| {
                edge_axis(edge, offset, true)
                    .map(|axis| (true, axis))
                    .or_else(|| edge_axis(edge, offset, false).map(|axis| (false, axis)))
            };
            let (first_horizontal, first) = pair(a, b)?;
            let (second_horizontal, second) = pair(c, d)?;
            if first_horizontal == second_horizontal {
                return None;
            }
            let (x, y) = if first_horizontal {
                (first, second)
            } else {
                (second, first)
            };
            Some(m::FillPosition { x, y })
        }
        _ => None,
    }
}

// Parse the bounded `background` shorthand subset. Geometry fields not written in the
// shorthand are CSS initial values. `none` layers are omitted because they paint nothing.
pub fn parse_shorthand(raw: &str) -> Option<Vec<m::FillLayer>> {
    let mut layers = Vec::new();
    for layer in split_top(raw, ',')? {
        let tokens = words(layer);
        let mut paint = None;
        let mut color_seen = None;
        let mut repeat = default_repeat();
        let mut origin = m::FillBox::PaddingBox;
        let mut clip = m::FillBox::BorderBox;
        let mut position = default_position();
        let mut size = m::FillSize::Auto;
        let mut position_words = Vec::new();
        let mut after_slash = false;
        let mut size_words = Vec::new();
        let mut boxes = Vec::new();
        for token in &tokens {
            if token == "/" {
                after_slash = true;
                continue;
            }
            if paint.is_none() && token != "none" && parse_paint(token).is_some() {
                paint = Some(parse_paint(token)?);
                continue;
            }
            if color_seen.is_none() && parse_color(token).is_some() {
                color_seen = parse_color(token);
                continue;
            }
            if let Some(value) = parse_repeat(token) {
                repeat = value;
                continue;
            }
            if let Some(value) = parse_box(token) {
                boxes.push(value);
                continue;
            }
            if after_slash {
                size_words.push(token.clone())
            } else {
                position_words.push(token.clone())
            }
        }
        if !size_words.is_empty() {
            size = parse_size(&size_words.join(" "))?;
        }
        if !position_words.is_empty() {
            position = parse_position(&position_words.join(" "))?;
        }
        match boxes.as_slice() {
            [one] => {
                origin = *one;
                clip = *one;
            }
            [o, c] => {
                origin = *o;
                clip = *c;
            }
            [] => {}
            _ => return None,
        }
        let paint = match paint {
            Some(paint) => paint,
            None if tokens.iter().any(|token| token == "none") => continue,
            None => continue,
        };
        layers.push(m::FillLayer {
            paint,
            size: Some(size),
            position: Some(position),
            repeat: Some(repeat),
            clip: Some(clip),
            origin: Some(origin),
        });
    }
    layers.reverse();
    Some(layers)
}

pub(super) fn words(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch)
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(ch)
            }
            '/' if depth == 0 && raw.contains(" / ") => {
                if !current.trim().is_empty() {
                    out.push(current.trim().into());
                    current.clear();
                }
                out.push("/".into());
            }
            c if c.is_whitespace() && depth == 0 => {
                if !current.trim().is_empty() {
                    out.push(current.trim().into());
                    current.clear();
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().into());
    }
    out
}

pub(super) fn split_top(raw: &str, delimiter: char) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in raw.char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1)?,
            c if c == delimiter && depth == 0 => {
                parts.push(&raw[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    (depth == 0).then(|| {
        parts.push(&raw[start..]);
        parts
    })
}

fn apply_layer_list<T: Clone>(
    layers: &mut [m::FillLayer],
    raw: &str,
    parse: impl Fn(&str) -> Option<T>,
    assign: impl Fn(&mut m::FillLayer, T),
) -> Option<()> {
    let values = split_top(raw, ',')?
        .iter()
        .map(|part| parse(part.trim()))
        .collect::<Option<Vec<_>>>()?;
    if values.is_empty() {
        return None;
    }
    let layer_count = layers.len();
    for (i, layer) in layers.iter_mut().enumerate() {
        let css_index = layer_count - 1 - i;
        assign(layer, values[css_index % values.len()].clone());
    }
    Some(())
}

pub fn apply_size(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, parse_size, |layer, value| {
        layer.size = Some(value);
    })
}

pub fn apply_position(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, parse_position, |layer, value| {
        layer.position = Some(value);
    })
}

pub fn apply_repeat(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, parse_repeat, |layer, value| {
        layer.repeat = Some(value);
    })
}

pub fn apply_origin(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, parse_box, |layer, value| {
        layer.origin = Some(value);
    })
}

pub fn apply_clip(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, parse_box, |layer, value| {
        layer.clip = Some(value);
    })
}

#[derive(Clone, Copy, Default)]
pub struct LayerGeometry<'a> {
    pub size: Option<&'a str>,
    pub position: Option<&'a str>,
    pub repeat: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub clip: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FillCompositionError {
    Image,
    Size,
    Position,
    Repeat,
    Origin,
    Clip,
}

impl FillCompositionError {
    pub fn css_property(self) -> &'static str {
        match self {
            Self::Image => "background-image",
            Self::Size => "background-size",
            Self::Position => "background-position",
            Self::Repeat => "background-repeat",
            Self::Origin => "background-origin",
            Self::Clip => "background-clip",
        }
    }
}

pub fn compose_layers(
    image: &str,
    geometry: LayerGeometry<'_>,
) -> Result<Vec<m::FillLayer>, FillCompositionError> {
    let mut layers = parse_layers(image).ok_or(FillCompositionError::Image)?;
    if layers.is_empty() {
        return Ok(layers);
    }
    if let Some(value) = geometry.size {
        apply_size(&mut layers, value).ok_or(FillCompositionError::Size)?;
    }
    if let Some(value) = geometry.position {
        apply_position(&mut layers, value).ok_or(FillCompositionError::Position)?;
    }
    if let Some(value) = geometry.repeat {
        apply_repeat(&mut layers, value).ok_or(FillCompositionError::Repeat)?;
    }
    if let Some(value) = geometry.origin {
        apply_origin(&mut layers, value).ok_or(FillCompositionError::Origin)?;
    }
    if let Some(value) = geometry.clip {
        apply_clip(&mut layers, value).ok_or(FillCompositionError::Clip)?;
    }
    Ok(layers)
}

// Combine the layer-aligned longhands found in one declaration block. CSS repeats a
// shorter geometry list across the image list. The input uses unit separators because
// it is an internal extraction representation, not source syntax.
pub fn parse_context(raw: &str) -> Option<Vec<m::FillLayer>> {
    let mut fields = std::collections::BTreeMap::new();
    for field in raw.split('\x1e') {
        let (name, value) = field.split_once('\x1f')?;
        fields.insert(name, value);
    }
    compose_layers(
        fields.get("image")?,
        LayerGeometry {
            size: fields.get("size").copied(),
            position: fields.get("position").copied(),
            repeat: fields.get("repeat").copied(),
            origin: fields.get("origin").copied(),
            clip: fields.get("clip").copied(),
        },
    )
    .ok()
}

pub fn size_scalar_text(property: m::StyleProperty, text: &str) -> Option<Option<m::StyleValue>> {
    use m::StyleProperty as P;
    if !matches!(property, P::TileWidth | P::TileHeight) {
        return None;
    }
    let parts = split_top(text.trim(), ',')?;
    if parts.len() != 1 {
        return Some(None);
    }
    let size = parse_size(parts[0].trim())?;
    let length = match (property, size) {
        (
            P::TileWidth,
            m::FillSize::Explicit {
                width: Some(length),
                ..
            },
        ) => Some(length),
        (
            P::TileHeight,
            m::FillSize::Explicit {
                height: Some(length),
                ..
            },
        ) => Some(length),
        _ => None,
    };
    Some(length.map(|length| m::StyleValue::Length {
        value: length.value,
        unit: length.unit,
    }))
}

pub fn scalar_from_layers(
    property: m::StyleProperty,
    layers: &[m::FillLayer],
) -> Option<Option<m::StyleValue>> {
    use m::StyleProperty as P;
    if !matches!(
        property,
        P::DotRadius | P::DotColor | P::TileWidth | P::TileHeight
    ) {
        return None;
    }
    if layers.is_empty() {
        return Some(None);
    }
    let [layer] = layers else {
        return Some(None);
    };
    let scalar = match property {
        P::TileWidth => match &layer.size {
            Some(m::FillSize::Explicit {
                width: Some(length),
                ..
            }) => Some(m::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            }),
            _ => None,
        },
        P::TileHeight => match &layer.size {
            Some(m::FillSize::Explicit {
                height: Some(length),
                ..
            }) => Some(m::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            }),
            _ => None,
        },
        P::DotRadius | P::DotColor => {
            let m::FillPaint::RadialGradient { stops, .. } = &layer.paint else {
                return Some(None);
            };
            let [ink, clear] = stops.as_slice() else {
                return Some(None);
            };
            if clear.color != "#00000000" || ink.start != clear.start {
                return Some(None);
            }
            if property == P::DotColor {
                Some(m::StyleValue::Color {
                    value: ink.color.clone(),
                    css: None,
                })
            } else {
                ink.start.as_ref().map(|length| m::StyleValue::Length {
                    value: length.value,
                    unit: length.unit,
                })
            }
        }
        _ => None,
    }?;
    Some(Some(scalar))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_urls_preserve_case_and_supported_layer_order() {
        let actual = parse_layers(r#"URL("./Media/Brand Logo.SVG?v=A#B"), url(HTTPS://cdn.example/Path/Logo.png?Sig=X#Y)"#).expect("layers");
        assert_eq!(actual.len(), 2);
        assert_eq!(
            actual[0].paint,
            m::FillPaint::Image {
                reference: m::FillImageReference::External {
                    url: "https://cdn.example/Path/Logo.png?Sig=X#Y".into()
                }
            }
        );
        assert_eq!(
            actual[1].paint,
            m::FillPaint::Image {
                reference: m::FillImageReference::Project {
                    path: "Media/Brand Logo.SVG".into()
                }
            }
        );
        let shorthand = parse_shorthand("UrL('Icons/Light.SVG') no-repeat").expect("background");
        assert_eq!(
            shorthand[0].paint,
            m::FillPaint::Image {
                reference: m::FillImageReference::Project {
                    path: "Icons/Light.SVG".into()
                }
            }
        );
    }

    #[test]
    fn unsupported_image_tokens_cannot_create_invalid_project_paths() {
        for arg in [
            "",
            "''",
            "images//logo.png",
            "images/./a.svg",
            "images/../a.svg",
            "images/",
            "/images/a",
            "//remote.example/img",
            ".",
            "..",
            "./",
            "foo\\bar",
            "a b",
            "var(--image)",
            "'unterminated",
            "http://",
            "http:///no-host",
            "blob:opaque",
            "data:image/png;base64,AAAA",
            "file:///tmp/asset",
            "#anchor",
            "?v=1",
        ] {
            let url = format!("url({arg})");
            assert!(parse_layers(&url).is_none(), "{arg}");
            assert!(parse_shorthand(&url).is_none(), "{arg}");
            assert!(
                parse_layers(&format!("url(valid.png), {url}")).is_none(),
                "{arg}"
            );
            assert!(
                matches!(
                    crate::declaration::declaration("background-image", &url),
                    Some((_, V::Unresolved { .. }))
                ),
                "{arg}"
            );
        }
    }

    #[test]
    fn parses_dotted_radial_tile() {
        let layers = parse_context(
            "image\x1fradial-gradient(#cecece 0.8px, transparent 0.8px)\x1esize\x1f20px 20px",
        )
        .expect("fill layers");
        assert_eq!(layers.len(), 1);
        let m::FillPaint::RadialGradient { stops, .. } = &layers[0].paint else {
            panic!("expected radial gradient: {:?}", layers[0].paint);
        };
        assert_eq!(stops[0].color, "#cecece");
        assert_eq!(stops[1].color, "#00000000");
        assert_eq!(stops[0].start.as_ref().map(|l| l.value), Some(0.8));
        assert!(matches!(
            layers[0].size,
            Some(m::FillSize::Explicit {
                width: Some(_),
                height: Some(_)
            })
        ));
    }

    #[test]
    fn corner_directed_linear_gradients_stay_unresolved() {
        assert_eq!(
            parse_layers("linear-gradient(to right bottom, #000, #fff)"),
            None
        );
        assert!(matches!(
            parse_layers("linear-gradient(to right, #000, #fff)").expect("side gradient")[0].paint,
            m::FillPaint::LinearGradient { angle: 90.0, .. }
        ));
    }

    #[test]
    fn parses_multiple_layers_and_shorthand_reset() {
        let layers = parse_layers(
            "linear-gradient(to bottom, #000, transparent), radial-gradient(#fff, #000)",
        )
        .expect("multiple layers");
        assert_eq!(layers.len(), 2);
        assert!(matches!(
            layers[1].paint,
            m::FillPaint::LinearGradient { .. }
        ));
        assert!(parse_shorthand("#fff").expect("shorthand").is_empty());
        assert_eq!(
            parse_shorthand("linear-gradient(#fff, #000) 0% 0% / 10px 10px no-repeat")
                .expect("gradient shorthand")
                .len(),
            1
        );
    }
}
