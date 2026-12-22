//! CSS background-fill parsing into the platform-neutral layered-fill value.
//! This parser is deliberately bounded: unsupported grammar stays unresolved upstream
//! rather than dropping a layer or guessing interpolation behavior.
use crate::value::{color, length};
use dui_core::source_model::{self as m, StyleValue as V};

pub(crate) fn fill_length(raw: &str) -> Option<m::Length> {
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
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::ImageSlice { .. }
        | V::Reflection { .. }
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
pub(crate) fn center_position() -> m::FillPosition {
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
            mode: None,
            composite: None,
            blend_mode: None,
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

pub(crate) fn parse_paint(raw: &str) -> Option<m::FillPaint> {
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
    crate::gradient::parse(raw)
}

fn parse_color(raw: &str) -> Option<String> {
    match color(raw)? {
        V::Color { value, .. } => Some(value),
        V::Clamp { .. }
        | V::Length { .. }
        | V::LengthExpression { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::Transforms { .. }
        | V::FillLayers { .. }
        | V::Filters { .. }
        | V::Image { .. }
        | V::ClipShape { .. }
        | V::ScrollbarColor { .. }
        | V::FontFeatures { .. }
        | V::FontVariationAxes { .. }
        | V::DashPattern { .. }
        | V::NineSlice { .. }
        | V::ImageSlice { .. }
        | V::Reflection { .. }
        | V::TextShadows { .. }
        | V::BorderSpacing { .. }
        | V::Position { .. }
        | V::Token { .. }
        | V::Unresolved { .. } => None,
    }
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

// `calc()` mixing one percentage with lengths of one unit is an alignment plus an offset.
fn percentage_and_length(raw: &str) -> Option<m::FillAxisPosition> {
    fn add(
        node: &m::LengthExpressionNode,
        factor: f64,
        percent: &mut f64,
        length: &mut Option<m::Length>,
    ) -> Option<()> {
        use m::LengthExpressionNode as N;
        match node {
            N::Dimension { value, unit } if *unit == m::LengthUnit::Percent => {
                *percent += value * factor;
            }
            N::Dimension { value, unit } => match length {
                Some(length) if length.unit == *unit => length.value += value * factor,
                Some(_) => return None,
                None => {
                    *length = Some(m::Length {
                        value: value * factor,
                        unit: *unit,
                    });
                }
            },
            N::Sum { terms } => {
                for term in terms {
                    add(term, factor, percent, length)?;
                }
            }
            N::Negate { value } => add(value, -factor, percent, length)?,
            N::Product { factors } => {
                let mut factor = factor;
                let mut dimension = None;
                for node in factors {
                    match node {
                        N::Number { value } => factor *= value,
                        N::Dimension { .. }
                        | N::Sum { .. }
                        | N::Negate { .. }
                        | N::Product { .. }
                        | N::Invert { .. }
                        | N::Min { .. }
                        | N::Max { .. }
                        | N::Clamp { .. }
                        | N::Anchor { .. } => {
                            if dimension.replace(node).is_some() {
                                return None;
                            }
                        }
                    }
                }
                add(dimension?, factor, percent, length)?;
            }
            N::Number { .. }
            | N::Invert { .. }
            | N::Min { .. }
            | N::Max { .. }
            | N::Clamp { .. }
            | N::Anchor { .. } => return None,
        }
        Some(())
    }
    let V::LengthExpression { expression } = length(raw)? else {
        return None;
    };
    let (mut percent, mut offset) = (0.0, None);
    add(&expression, 1.0, &mut percent, &mut offset)?;
    Some(m::FillAxisPosition {
        alignment: percent / 100.0,
        offset,
    })
}

/// `background-position` also takes three values: one edge without an offset
/// (<https://www.w3.org/TR/css-backgrounds-3/#typedef-bg-position>).
pub(crate) fn parse_background_position(raw: &str) -> Option<m::FillPosition> {
    let parts = words(raw);
    let [first, second, third] = parts.as_slice() else {
        return parse_position(raw);
    };
    let keyword = |word: &str| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "left" | "right" | "top" | "bottom" | "center"
        )
    };
    let (pair, single) = match (keyword(first), keyword(second), keyword(third)) {
        (true, false, true) => ([first, second], third),
        (true, true, false) => ([second, third], first),
        _ => return None,
    };
    let edge = pair[0].to_ascii_lowercase();
    let horizontal = matches!(edge.as_str(), "left" | "right");
    let single = single.to_ascii_lowercase();
    // The lone keyword names the other axis; `center` fits either.
    let single_position = parse_position(&single)?;
    let other_edge = if horizontal { "top 0px" } else { "left 0px" };
    let paired = parse_position(&format!("{} {} {other_edge}", pair[0], pair[1]))?;
    match (horizontal, single.as_str()) {
        (true, "top" | "bottom" | "center") => Some(m::FillPosition {
            x: paired.x,
            y: single_position.y,
        }),
        (false, "left" | "right" | "center") => Some(m::FillPosition {
            x: single_position.x,
            y: paired.y,
        }),
        _ => None,
    }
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
        if let Some(offset) = fill_length(word) {
            return Some(m::FillAxisPosition {
                alignment: 0.0,
                offset: Some(offset),
            });
        }
        percentage_and_length(word)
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
                let mut axis = length_percentage_axis(offset)?;
                if positive {
                    // Measured from the far edge: the complement of the same position.
                    axis.alignment = 1.0 - axis.alignment;
                    if let Some(offset) = &mut axis.offset {
                        offset.value = -offset.value;
                    }
                }
                Some(axis)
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
            position = parse_background_position(&position_words.join(" "))?;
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
            mode: None,
            composite: None,
            blend_mode: None,
        });
    }
    layers.reverse();
    Some(layers)
}

/// The components of one value: `/` stands alone, and a closing parenthesis ends its
/// component whether or not a space follows, as minified CSS relies on.
pub(crate) fn components(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if let Some(mark) = quote {
            if ch == mark {
                quote = None;
            }
        } else if depth == 0 && (ch.is_whitespace() || ch == '/') {
            if let Some(from) = start.take() {
                out.push(&raw[from..index]);
            }
            if ch == '/' {
                out.push(&raw[index..index + 1]);
            }
            continue;
        } else {
            match ch {
                '"' | '\'' => quote = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        out.push(&raw[start.take().unwrap_or(index)..=index]);
                        continue;
                    }
                }
                _ => {}
            }
        }
        start.get_or_insert(index);
    }
    if let Some(from) = start {
        out.push(&raw[from..]);
    }
    out
}

pub(crate) fn words(raw: &str) -> Vec<String> {
    components(raw).into_iter().map(str::to_owned).collect()
}

pub(crate) fn split_top(raw: &str, delimiter: char) -> Option<Vec<&str>> {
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

pub(crate) fn apply_layer_list<T: Clone>(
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
    apply_layer_list(layers, raw, parse_background_position, |layer, value| {
        layer.position = Some(value);
    })
}

/// `background-position-x` and `background-position-y` replace one axis.
pub fn apply_position_axis(layers: &mut [m::FillLayer], raw: &str, horizontal: bool) -> Option<()> {
    let parse = |raw: &str| {
        let parts = components(raw);
        // The logical edges need a writing mode; they stay unresolved here.
        let text = match (parts.as_slice(), horizontal) {
            ([one], true) => format!("{one} 0px"),
            ([one], false) => format!("0px {one}"),
            ([edge, offset], true) => format!("{edge} {offset} top 0px"),
            ([edge, offset], false) => format!("left 0px {edge} {offset}"),
            _ => return None,
        };
        let position = parse_position(&text)?;
        Some(if horizontal { position.x } else { position.y })
    };
    apply_layer_list(layers, raw, parse, |layer, value| {
        let position = layer.position.get_or_insert_with(default_position);
        if horizontal {
            position.x = value;
        } else {
            position.y = value;
        }
    })
}

pub fn apply_repeat(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, parse_repeat, |layer, value| {
        layer.repeat = Some(value);
    })
}

/// `background-blend-mode` (Compositing and Blending 1 §3.2): one `<blend-mode>` per
/// layer, repeated from the top layer like the other layer-aligned longhands.
pub fn apply_blend_mode(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, blend_mode, |layer, value| {
        layer.blend_mode = Some(value);
    })
}

fn blend_mode(raw: &str) -> Option<m::FillBlendMode> {
    use m::FillBlendMode as B;
    Some(match raw.to_ascii_lowercase().as_str() {
        "normal" => B::Normal,
        "multiply" => B::Multiply,
        "screen" => B::Screen,
        "overlay" => B::Overlay,
        "darken" => B::Darken,
        "lighten" => B::Lighten,
        "color-dodge" => B::ColorDodge,
        "color-burn" => B::ColorBurn,
        "hard-light" => B::HardLight,
        "soft-light" => B::SoftLight,
        "difference" => B::Difference,
        "exclusion" => B::Exclusion,
        "hue" => B::Hue,
        "saturation" => B::Saturation,
        "color" => B::Color,
        "luminosity" => B::Luminosity,
        _ => return None,
    })
}

pub fn apply_origin(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    apply_layer_list(layers, raw, parse_box, |layer, value| {
        layer.origin = Some(value);
    })
}

pub fn apply_clip(layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
    // Clipping to the glyphs is its own property, `backgroundClip`; the layer keeps the
    // widest box around them.
    let parse = |raw: &str| {
        if raw.eq_ignore_ascii_case("text") {
            Some(m::FillBox::BorderBox)
        } else {
            parse_box(raw)
        }
    };
    apply_layer_list(layers, raw, parse, |layer, value| {
        layer.clip = Some(value);
    })
}

#[derive(Clone, Copy, Default)]
pub struct LayerGeometry<'a> {
    pub size: Option<&'a str>,
    pub position: Option<&'a str>,
    pub position_x: Option<&'a str>,
    pub position_y: Option<&'a str>,
    pub repeat: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub clip: Option<&'a str>,
    pub blend_mode: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FillCompositionError {
    Image,
    Size,
    Position,
    Repeat,
    Origin,
    Clip,
    BlendMode,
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
            Self::BlendMode => "background-blend-mode",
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
    for (value, horizontal) in [(geometry.position_x, true), (geometry.position_y, false)] {
        if let Some(value) = value {
            apply_position_axis(&mut layers, value, horizontal)
                .ok_or(FillCompositionError::Position)?;
        }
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
    if let Some(value) = geometry.blend_mode {
        apply_blend_mode(&mut layers, value).ok_or(FillCompositionError::BlendMode)?;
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
            position_x: None,
            position_y: None,
            repeat: fields.get("repeat").copied(),
            origin: fields.get("origin").copied(),
            clip: fields.get("clip").copied(),
            blend_mode: None,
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
    fn blend_modes_repeat_from_the_top_layer_and_reject_unknown_names() {
        let mut layers = parse_layers("url(a.png), url(b.png), url(c.png)").expect("layers");
        apply_blend_mode(&mut layers, "multiply, color-dodge").expect("modes");
        // Painter order: index 2 is the top (first listed) layer.
        let modes: Vec<_> = layers.iter().map(|layer| layer.blend_mode).collect();
        assert_eq!(
            modes,
            [
                Some(m::FillBlendMode::Multiply),
                Some(m::FillBlendMode::ColorDodge),
                Some(m::FillBlendMode::Multiply)
            ]
        );
        assert_eq!(apply_blend_mode(&mut layers, "plus-lighter"), None);
    }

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
    fn edge_offsets_percentages_and_calc_positions() {
        let read = |raw: &str| {
            let position = parse_background_position(raw).unwrap_or_else(|| panic!("{raw}"));
            [position.x, position.y].map(|axis| {
                (
                    axis.alignment,
                    axis.offset.map(|offset| (offset.value, offset.unit)),
                )
            })
        };
        let px = |value| Some((value, m::LengthUnit::Px));
        for (raw, expected) in [
            ("right 10px bottom 20%", [(1.0, px(-10.0)), (0.8, None)]),
            ("right 10px center", [(1.0, px(-10.0)), (0.5, None)]),
            ("center bottom 4px", [(0.5, None), (1.0, px(-4.0))]),
            ("top 4px left", [(0.0, None), (0.0, px(4.0))]),
            (
                "calc(100% - 12px) calc(50% + 2 * 3px)",
                [(1.0, px(-12.0)), (0.5, px(6.0))],
            ),
        ] {
            assert_eq!(read(raw), expected, "{raw}");
        }
        for raw in ["left 10px right", "center 10px top", "10px left top"] {
            assert_eq!(parse_background_position(raw), None, "{raw}");
        }
        // The generic `<position>` grammar has no three-value form.
        assert_eq!(parse_position("right 10px center"), None);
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
    fn corner_and_side_directed_linear_gradients() {
        assert!(matches!(
            parse_layers("linear-gradient(to right bottom, #000, #fff)").expect("corner")[0].paint,
            m::FillPaint::LinearGradient {
                angle: 135.0,
                corner: Some(m::FillCorner::BottomRight),
                ..
            }
        ));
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
        assert_eq!(
            parse_shorthand("linear-gradient(#fff,#000)0 0/10px 20px"),
            parse_shorthand("linear-gradient(#fff, #000) 0 0 / 10px 20px")
        );
        assert!(parse_shorthand("#fff").expect("shorthand").is_empty());
        assert_eq!(
            parse_shorthand("linear-gradient(#fff, #000) 0% 0% / 10px 10px no-repeat")
                .expect("gradient shorthand")
                .len(),
            1
        );
    }
}
