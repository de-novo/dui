//! The layers of `background`, and layers composed from separate longhands.

use super::border::color_like;
use super::expansion::Expansion;
use crate::legacy::LegacyValue;
use dui_core::source_model as m;
use std::borrow::Cow;

#[derive(Default)]
struct BackgroundLayer {
    pub(in crate::cascade) color: Option<String>,
    pub(in crate::cascade) image: Option<String>,
    pub(in crate::cascade) position: Vec<String>,
    pub(in crate::cascade) size: Vec<String>,
    pub(in crate::cascade) repeat: Vec<String>,
    pub(in crate::cascade) boxes: Vec<String>,
    attachment: Option<String>,
}

fn parse_background_layer(raw: &str) -> Option<BackgroundLayer> {
    let mut layer = BackgroundLayer::default();
    let mut in_size = false;
    let words = crate::fill::components(raw);
    if words.is_empty() {
        return None;
    }
    for word in words {
        let lower = word.to_ascii_lowercase();
        let length = || crate::value::length(word).is_some();
        if word == "/" {
            // A size only follows a position.
            if in_size || layer.position.is_empty() {
                return None;
            }
            in_size = true;
        } else if in_size
            && layer.size.len() < 2
            && (length() || matches!(lower.as_str(), "auto" | "cover" | "contain"))
        {
            layer.size.push(word.to_owned());
        } else if color_like(word) {
            if layer.color.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if lower == "none" || lower.starts_with("url(") || lower.contains("gradient(") {
            if layer.image.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if matches!(
            lower.as_str(),
            "repeat" | "no-repeat" | "repeat-x" | "repeat-y" | "space" | "round"
        ) {
            layer.repeat.push(word.to_owned());
        } else if matches!(
            lower.as_str(),
            "border-box" | "padding-box" | "content-box" | "text"
        ) {
            layer.boxes.push(word.to_owned());
        } else if matches!(lower.as_str(), "scroll" | "fixed" | "local") {
            if layer.attachment.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if !in_size
            && (length()
                || matches!(
                    lower.as_str(),
                    "left" | "right" | "top" | "bottom" | "center"
                ))
        {
            layer.position.push(word.to_owned());
        } else {
            return None;
        }
    }
    let complete = !(in_size && layer.size.is_empty())
        && layer.position.len() <= 4
        && layer.repeat.len() <= 2
        && layer.boxes.len() <= 2;
    complete.then_some(layer)
}

/// The longhands of `background`, one comma-separated entry per layer. A longhand no layer
/// writes is left out, so the caller can reset it.
pub(super) fn parse_background(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let parts = crate::evaluation::split_top_level(raw.trim(), ',')?;
    let mut layers = parts
        .into_iter()
        .map(parse_background_layer)
        .collect::<Option<Vec<_>>>()?;
    // Only the bottom layer takes a colour.
    let color = layers.last_mut()?.color.take();
    if layers.iter().any(|layer| layer.color.is_some()) {
        return None;
    }
    let mut out = Vec::new();
    if let Some(color) = color {
        out.push(("background-color", color));
    }
    let mut push = |property: &'static str,
                    initial: &str,
                    read: &dyn Fn(&BackgroundLayer) -> Option<String>| {
        let values = layers.iter().map(read).collect::<Vec<_>>();
        if values.iter().any(Option::is_some) {
            let values = values
                .into_iter()
                .map(|value| value.unwrap_or_else(|| initial.to_owned()))
                .collect::<Vec<_>>();
            out.push((property, values.join(", ")));
        }
    };
    let joined = |words: &[String]| (!words.is_empty()).then(|| words.join(" "));
    push("background-image", "none", &|layer| layer.image.clone());
    push("background-position", "0% 0%", &|layer| {
        joined(&layer.position)
    });
    push("background-size", "auto", &|layer| joined(&layer.size));
    push("background-repeat", "repeat", &|layer| {
        joined(&layer.repeat)
    });
    // One box sets both areas; two are the origin and then the clip.
    push("background-origin", "padding-box", &|layer| {
        layer.boxes.first().cloned()
    });
    push("background-clip", "border-box", &|layer| {
        layer.boxes.last().cloned()
    });
    push("background-attachment", "scroll", &|layer| {
        layer.attachment.clone()
    });
    Some(out)
}

#[derive(Default)]
pub struct BackgroundInput<'a> {
    shorthand: Option<Cow<'a, str>>,
    pub(in crate::cascade) image: Option<Cow<'a, str>>,
    pub(in crate::cascade) size: Option<Cow<'a, str>>,
    pub(in crate::cascade) position: Option<Cow<'a, str>>,
    pub(in crate::cascade) position_x: Option<Cow<'a, str>>,
    pub(in crate::cascade) position_y: Option<Cow<'a, str>>,
    pub(in crate::cascade) repeat: Option<Cow<'a, str>>,
    pub(in crate::cascade) origin: Option<Cow<'a, str>>,
    pub(in crate::cascade) clip: Option<Cow<'a, str>>,
    // Not part of the `background` shorthand (Compositing and Blending 1 §3.2).
    pub(in crate::cascade) blend_mode: Option<Cow<'a, str>>,
}

impl<'a> BackgroundInput<'a> {
    pub fn push(&mut self, css_property: &str, raw: &'a str) -> bool {
        let (name, legacy) = crate::legacy::standard_declaration(css_property, raw);
        let raw = match legacy {
            LegacyValue::Standard(value) => value,
            // Neither text is a value of the standard grammar, so the layers stay unresolved.
            LegacyValue::Unsupported(_) | LegacyValue::Invalid => Cow::Borrowed(raw),
        };
        match name {
            "background" => {
                self.shorthand = Some(raw);
                self.image = None;
                self.size = None;
                self.position = None;
                self.position_x = None;
                self.position_y = None;
                self.repeat = None;
                self.origin = None;
                self.clip = None;
            }
            "background-image" => self.image = Some(raw),
            "background-size" => self.size = Some(raw),
            "background-position" => {
                self.position = Some(raw);
                self.position_x = None;
                self.position_y = None;
            }
            "background-position-x" => self.position_x = Some(raw),
            "background-position-y" => self.position_y = Some(raw),
            "background-repeat" => self.repeat = Some(raw),
            "background-origin" => self.origin = Some(raw),
            "background-clip" => self.clip = Some(raw),
            "background-blend-mode" => self.blend_mode = Some(raw),
            _ => return false,
        }
        true
    }

    pub fn present(&self) -> bool {
        self.shorthand.is_some()
            || self.image.is_some()
            || self.size.is_some()
            || self.position.is_some()
            || self.position_x.is_some()
            || self.position_y.is_some()
            || self.repeat.is_some()
            || self.origin.is_some()
            || self.clip.is_some()
            || self.blend_mode.is_some()
    }
}

/// The reason of an inline background value whose block declares layer longhands but no
/// image: the stylesheet still supplies the image layers and the undeclared longhands.
pub const BACKGROUND_INLINE_PENDING: &str =
    "inline background longhands compose with the stylesheet background layers";

impl BackgroundInput<'_> {
    /// The declared layer longhands as `name: value` text, in a fixed order.
    fn geometry_text(&self) -> String {
        [
            ("background-size", &self.size),
            ("background-position", &self.position),
            ("background-position-x", &self.position_x),
            ("background-position-y", &self.position_y),
            ("background-repeat", &self.repeat),
            ("background-origin", &self.origin),
            ("background-clip", &self.clip),
            ("background-blend-mode", &self.blend_mode),
        ]
        .iter()
        .filter_map(|(name, value)| value.as_deref().map(|value| format!("{name}: {value}")))
        .collect::<Vec<_>>()
        .join("; ")
    }
}

pub fn background_input_property(css_property: &str) -> bool {
    matches!(
        crate::properties::canonical_property_name(css_property),
        "background"
            | "background-image"
            | "background-size"
            | "background-position"
            | "background-position-x"
            | "background-position-y"
            | "background-repeat"
            | "background-origin"
            | "background-clip"
            | "background-blend-mode"
    )
}

pub fn background_composed_model_property(property: m::StyleProperty) -> bool {
    matches!(
        property,
        m::StyleProperty::FillLayers
            | m::StyleProperty::DotRadius
            | m::StyleProperty::DotColor
            | m::StyleProperty::TileWidth
            | m::StyleProperty::TileHeight
    )
}

fn unresolved_background(text: &str, reason: impl Into<String>) -> m::StyleValue {
    m::StyleValue::Unresolved {
        text: text.into(),
        reason: reason.into(),
        refinement: None,
    }
}

pub fn compose_background(input: &BackgroundInput<'_>) -> Vec<(m::StyleProperty, m::StyleValue)> {
    use m::StyleProperty as P;
    let mut image = None;
    let mut size = None;
    let mut position = None;
    let mut repeat = None;
    let mut origin = None;
    let mut clip = None;
    let mut shorthand_error = None;
    if let Some(raw) = input.shorthand.as_deref() {
        if let Some(parts) = parse_background(raw) {
            image = Some("none".to_owned());
            size = Some("auto".to_owned());
            position = Some("0% 0%".to_owned());
            repeat = Some("repeat".to_owned());
            origin = Some("padding-box".to_owned());
            clip = Some("border-box".to_owned());
            for (property, value) in parts {
                match property {
                    "background-image" => image = Some(value),
                    "background-size" => size = Some(value),
                    "background-position" => position = Some(value),
                    "background-repeat" => repeat = Some(value),
                    "background-origin" => origin = Some(value),
                    "background-clip" => clip = Some(value),
                    _ => {}
                }
            }
        } else {
            shorthand_error = Some(unresolved_background(
                raw,
                "Cannot decompose CSS shorthand locally",
            ));
        }
    }
    if let Some(raw) = input.image.as_deref() {
        image = Some(raw.to_owned());
    }
    if let Some(raw) = input.size.as_deref() {
        size = Some(raw.to_owned());
    }
    if let Some(raw) = input.position.as_deref() {
        position = Some(raw.to_owned());
    }
    if let Some(raw) = input.repeat.as_deref() {
        repeat = Some(raw.to_owned());
    }
    if let Some(raw) = input.origin.as_deref() {
        origin = Some(raw.to_owned());
    }
    if let Some(raw) = input.clip.as_deref() {
        clip = Some(raw.to_owned());
    }

    let mut out = Vec::new();
    if let Some(error) = shorthand_error {
        out.push((P::FillLayers, error.clone()));
        out.push((P::DotRadius, error.clone()));
        out.push((P::DotColor, error.clone()));
        out.push((P::TileWidth, error.clone()));
        out.push((P::TileHeight, error));
        return out;
    }

    let mut dot_layers = None;
    if let Some(raw) = image.as_deref() {
        match crate::fill::parse_layers(raw) {
            Some(layers) => {
                dot_layers = Some(layers);
                let geometry = crate::fill::LayerGeometry {
                    size: size.as_deref(),
                    position: position.as_deref(),
                    position_x: input.position_x.as_deref(),
                    position_y: input.position_y.as_deref(),
                    repeat: repeat.as_deref(),
                    origin: origin.as_deref(),
                    clip: clip.as_deref(),
                    blend_mode: input.blend_mode.as_deref(),
                };
                match crate::fill::compose_layers(raw, geometry) {
                    Ok(layers) => out.push((P::FillLayers, m::StyleValue::FillLayers { layers })),
                    Err(error) => {
                        let css_property = error.css_property();
                        let raw_value = match error {
                            crate::fill::FillCompositionError::Image => raw,
                            crate::fill::FillCompositionError::Size => {
                                size.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Position => {
                                position.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Repeat => {
                                repeat.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Origin => {
                                origin.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::Clip => {
                                clip.as_deref().unwrap_or_default()
                            }
                            crate::fill::FillCompositionError::BlendMode => {
                                input.blend_mode.as_deref().unwrap_or_default()
                            }
                        };
                        let reason =
                            format!("{css_property} requires unsupported layered-fill evaluation");
                        out.push((
                            P::FillLayers,
                            unresolved_background(&format!("{css_property}: {raw_value}"), reason),
                        ));
                    }
                }
            }
            None => {
                let reason = "background-image requires unsupported layered-fill evaluation";
                let error = unresolved_background(raw, reason);
                out.push((P::FillLayers, error.clone()));
                out.push((P::DotRadius, error.clone()));
                out.push((P::DotColor, error));
            }
        }
    }
    if image.is_none() {
        let text = input.geometry_text();
        if !text.is_empty() {
            out.push((
                P::FillLayers,
                unresolved_background(&text, BACKGROUND_INLINE_PENDING),
            ));
        }
    }
    if let Some(layers) = dot_layers.as_deref() {
        for property in [P::DotRadius, P::DotColor] {
            match crate::fill::scalar_from_layers(property, layers) {
                Some(Some(value)) => out.push((property, value)),
                Some(None) => {}
                None => out.push((
                    property,
                    unresolved_background(
                        image.as_deref().unwrap_or_default(),
                        "background-image requires unsupported layered-fill evaluation",
                    ),
                )),
            }
        }
    }
    if let Some(raw) = size.as_deref() {
        for property in [P::TileWidth, P::TileHeight] {
            let scalar = if matches!(
                raw.trim().to_ascii_lowercase().as_str(),
                "initial" | "unset" | "revert" | "revert-layer"
            ) {
                Some(None)
            } else {
                crate::fill::size_scalar_text(property, raw)
            };
            match scalar {
                Some(Some(value)) => out.push((property, value)),
                Some(None) => {}
                None => out.push((
                    property,
                    unresolved_background(
                        &format!("background-size: {raw}"),
                        "background-size requires unsupported layered-fill evaluation",
                    ),
                )),
            }
        }
    }
    out
}

pub(super) fn expand_background(name: &str, expansion: &mut Expansion<'_>) {
    let Some(parts) = parse_background(expansion.value) else {
        return expansion.fail_shorthand(name);
    };
    let explicit: Vec<&str> = parts.iter().map(|(property, _)| *property).collect();
    expansion.set_all(parts);
    for (property, initial) in [
        ("background-color", "transparent"),
        ("background-image", "none"),
        ("background-size", "auto"),
        ("background-position", "0% 0%"),
        ("background-repeat", "repeat"),
        ("background-origin", "padding-box"),
        ("background-clip", "border-box"),
    ] {
        if !explicit.contains(&property) {
            expansion.reset(property, initial);
        }
    }
}
