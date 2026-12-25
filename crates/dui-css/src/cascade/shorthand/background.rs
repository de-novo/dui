//! The layers of `background`, and layers composed from separate longhands.

use super::expansion::Expansion;
use crate::legacy::LegacyValue;
use crate::value::color_like;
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
    let words = crate::css_text::components(raw);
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

/// The value of each layer longhand after the declared longhands overrode the shorthand.
#[derive(Default)]
struct LayerText<'a> {
    image: Option<Cow<'a, str>>,
    size: Option<Cow<'a, str>>,
    position: Option<Cow<'a, str>>,
    repeat: Option<Cow<'a, str>>,
    origin: Option<Cow<'a, str>>,
    clip: Option<Cow<'a, str>>,
}

impl<'a> LayerText<'a> {
    fn from_shorthand(raw: &str) -> Option<Self> {
        let mut out = Self {
            image: Some("none".into()),
            size: Some("auto".into()),
            position: Some("0% 0%".into()),
            repeat: Some("repeat".into()),
            origin: Some("padding-box".into()),
            clip: Some("border-box".into()),
        };
        for (property, value) in parse_background(raw)? {
            let value = Some(value.into());
            match property {
                "background-image" => out.image = value,
                "background-size" => out.size = value,
                "background-position" => out.position = value,
                "background-repeat" => out.repeat = value,
                "background-origin" => out.origin = value,
                "background-clip" => out.clip = value,
                _ => {}
            }
        }
        Some(out)
    }

    fn overridden_by(self, input: &'a BackgroundInput<'_>) -> Self {
        let longhand = |declared: &'a Option<Cow<'_, str>>, shorthand: Option<Cow<'a, str>>| {
            declared.as_deref().map(Cow::Borrowed).or(shorthand)
        };
        Self {
            image: longhand(&input.image, self.image),
            size: longhand(&input.size, self.size),
            position: longhand(&input.position, self.position),
            repeat: longhand(&input.repeat, self.repeat),
            origin: longhand(&input.origin, self.origin),
            clip: longhand(&input.clip, self.clip),
        }
    }
}

/// The fill layers and scalars of one inline declaration block. Geometry that the block does
/// not write stays absent in the layers: the stylesheet may still supply it.
pub fn compose_background(input: &BackgroundInput<'_>) -> Vec<(m::StyleProperty, m::StyleValue)> {
    use m::StyleProperty as P;
    let shorthand = match input.shorthand.as_deref() {
        Some(raw) => match LayerText::from_shorthand(raw) {
            Some(layers) => layers,
            None => {
                let error = unresolved_background(raw, "Cannot decompose CSS shorthand locally");
                return [
                    P::FillLayers,
                    P::DotRadius,
                    P::DotColor,
                    P::TileWidth,
                    P::TileHeight,
                ]
                .map(|property| (property, error.clone()))
                .into();
            }
        },
        None => LayerText::default(),
    };
    let layers = shorthand.overridden_by(input);
    let mut out = match layers.image.as_deref() {
        Some(image) => image_values(image, &layers, input),
        None => {
            let text = input.geometry_text();
            if text.is_empty() {
                Vec::new()
            } else {
                vec![(
                    P::FillLayers,
                    unresolved_background(&text, BACKGROUND_INLINE_PENDING),
                )]
            }
        }
    };
    if let Some(size) = layers.size.as_deref() {
        out.extend(tile_values(size));
    }
    out
}

fn image_values(
    image: &str,
    layers: &LayerText<'_>,
    input: &BackgroundInput<'_>,
) -> Vec<(m::StyleProperty, m::StyleValue)> {
    use m::StyleProperty as P;
    let unsupported = || {
        unresolved_background(
            image,
            "background-image requires unsupported layered-fill evaluation",
        )
    };
    let Some(parsed) = crate::fill::parse_layers(image) else {
        return [P::FillLayers, P::DotRadius, P::DotColor]
            .map(|property| (property, unsupported()))
            .into();
    };
    let mut out = vec![(P::FillLayers, fill_layers(image, layers, input))];
    for property in [P::DotRadius, P::DotColor] {
        match crate::fill::scalar_from_layers(property, &parsed) {
            Some(Some(value)) => out.push((property, value)),
            Some(None) => {}
            None => out.push((property, unsupported())),
        }
    }
    out
}

fn fill_layers(image: &str, layers: &LayerText<'_>, input: &BackgroundInput<'_>) -> m::StyleValue {
    use crate::fill::FillCompositionError as E;
    let geometry = crate::fill::LayerGeometry {
        size: layers.size.as_deref(),
        position: layers.position.as_deref(),
        position_x: input.position_x.as_deref(),
        position_y: input.position_y.as_deref(),
        repeat: layers.repeat.as_deref(),
        origin: layers.origin.as_deref(),
        clip: layers.clip.as_deref(),
        blend_mode: input.blend_mode.as_deref(),
    };
    match crate::fill::compose_layers(image, geometry) {
        Ok(mut layers) => {
            for layer in &mut layers {
                leave_undeclared(layer, &geometry);
            }
            m::StyleValue::FillLayers { layers }
        }
        Err(error) => {
            let css_property = error.css_property();
            let raw = match error {
                E::Image => Some(image),
                E::Size => layers.size.as_deref(),
                E::Position => layers.position.as_deref(),
                E::Repeat => layers.repeat.as_deref(),
                E::Origin => layers.origin.as_deref(),
                E::Clip => layers.clip.as_deref(),
                E::BlendMode => input.blend_mode.as_deref(),
            }
            .unwrap_or_default();
            unresolved_background(
                &format!("{css_property}: {raw}"),
                format!("{css_property} requires unsupported layered-fill evaluation"),
            )
        }
    }
}

/// Takes out the initial values of the longhands that the block does not write.
fn leave_undeclared(layer: &mut m::FillLayer, geometry: &crate::fill::LayerGeometry<'_>) {
    let axis = geometry.position_x.or(geometry.position_y);
    if geometry.size.is_none() {
        layer.size = None;
    }
    if geometry.position.or(axis).is_none() {
        layer.position = None;
    }
    if geometry.repeat.is_none() {
        layer.repeat = None;
    }
    if geometry.origin.is_none() {
        layer.origin = None;
    }
    if geometry.clip.is_none() {
        layer.clip = None;
    }
}

fn tile_values(size: &str) -> Vec<(m::StyleProperty, m::StyleValue)> {
    if matches!(
        size.trim().to_ascii_lowercase().as_str(),
        "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for property in [m::StyleProperty::TileWidth, m::StyleProperty::TileHeight] {
        match crate::fill::size_scalar_text(property, size) {
            Some(Some(value)) => out.push((property, value)),
            Some(None) => {}
            None => out.push((
                property,
                unresolved_background(
                    &format!("background-size: {size}"),
                    "background-size requires unsupported layered-fill evaluation",
                ),
            )),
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
