//! CSS mask layers into the platform-neutral `maskLayers` value (CSS Masking 1 §7,
//! <https://drafts.fxtf.org/css-masking-1/#masking>).
//!
//! A mask layer uses the same tile geometry as a background layer, so the value reuses the
//! fill layer shape with mask initial values: the origin and clip are the border box, the
//! mode follows the image and every layer adds to the layers below it. Mask layers are in
//! painter order, like fill layers: the first layer is the bottom one.
use crate::css_text;
use crate::fill;
use dui_core::source_model::{self as m, StyleValue as V};
use std::borrow::Cow;

/// The longhands of the `mask` shorthand, in the order the shorthand resets them.
pub const LONGHANDS: [&str; 8] = [
    "mask-image",
    "mask-mode",
    "mask-position",
    "mask-size",
    "mask-repeat",
    "mask-origin",
    "mask-clip",
    "mask-composite",
];

/// Blink exposes both axes of mask-position. These are alternate inputs, not
/// additional resets when expanding the eight standard longhands.
pub const POSITION_AXES: [&str; 2] = ["-webkit-mask-position-x", "-webkit-mask-position-y"];

pub fn inputs() -> impl Iterator<Item = &'static str> {
    LONGHANDS.into_iter().chain(POSITION_AXES)
}

/// A `none` layer among real images counts as a transparent black image (CSS Masking 1
/// §7.1). It still takes part in compositing, so it is kept as a fully transparent tile.
const TRANSPARENT: &str = "#00000000";

fn layer(paint: m::FillPaint) -> m::FillLayer {
    m::FillLayer {
        paint,
        size: Some(m::FillSize::Auto),
        position: Some(fill::default_position()),
        repeat: Some(fill::default_repeat()),
        clip: Some(m::FillBox::BorderBox),
        origin: Some(m::FillBox::BorderBox),
        mode: Some(m::MaskMode::MatchSource),
        composite: Some(m::MaskComposite::Add),
        blend_mode: None,
        resolution: None,
        filter: Vec::new(),
    }
}

/// `mask-image`: one layer per reference, in painter order. A list of only `none` is no
/// mask at all. A reference to an SVG `<mask>` element is outside this grammar.
pub fn parse_images(raw: &str) -> Option<Vec<m::FillLayer>> {
    let parts = css_text::split_top(raw.trim(), ',')?;
    let mut layers = Vec::new();
    let mut any_image = false;
    for part in parts {
        let part = part.trim();
        if part.eq_ignore_ascii_case("none") {
            layers.push(layer(m::FillPaint::Solid {
                color: TRANSPARENT.into(),
            }));
        } else {
            // A fragment may name an SVG `<mask>` element (a `<mask-source>`), which is not
            // an image layer.
            if url_target(part).is_some_and(|target| target.contains('#')) {
                return None;
            }
            layers.push(layer(fill::parse_paint(part)?));
            any_image = true;
        }
    }
    if !any_image {
        return Some(Vec::new());
    }
    layers.reverse();
    Some(layers)
}

/// The target of a `url()` image, without quotes.
fn url_target(part: &str) -> Option<&str> {
    let lower = part.get(..4)?;
    if !lower.eq_ignore_ascii_case("url(") || !part.ends_with(')') {
        return None;
    }
    Some(
        part[4..part.len() - 1]
            .trim()
            .trim_matches(|c| c == '"' || c == '\''),
    )
}

/// `<coord-box>`. An element with a CSS layout box uses its content box for `fill-box`
/// and its border box for `stroke-box` and `view-box` (CSS Masking 1 §7.6).
fn coord_box(raw: &str) -> Option<m::FillBox> {
    Some(match raw.to_ascii_lowercase().as_str() {
        "border-box" | "stroke-box" | "view-box" => m::FillBox::BorderBox,
        "padding-box" => m::FillBox::PaddingBox,
        "content-box" | "fill-box" => m::FillBox::ContentBox,
        _ => return None,
    })
}

fn clip_box(raw: &str) -> Option<m::FillBox> {
    if raw.eq_ignore_ascii_case("no-clip") {
        return Some(m::FillBox::NoClip);
    }
    coord_box(raw)
}

fn mode(raw: &str) -> Option<m::MaskMode> {
    Some(match raw.to_ascii_lowercase().as_str() {
        "alpha" => m::MaskMode::Alpha,
        "luminance" => m::MaskMode::Luminance,
        "match-source" => m::MaskMode::MatchSource,
        _ => return None,
    })
}

fn composite(raw: &str) -> Option<m::MaskComposite> {
    Some(match raw.to_ascii_lowercase().as_str() {
        "add" => m::MaskComposite::Add,
        "subtract" => m::MaskComposite::Subtract,
        "intersect" => m::MaskComposite::Intersect,
        "exclude" => m::MaskComposite::Exclude,
        _ => return None,
    })
}

/// One mask longhand other than the image, applied across the image layers. CSS repeats a
/// shorter list across the image list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Geometry {
    Mode,
    Position,
    Size,
    Repeat,
    Origin,
    Clip,
    Composite,
    PositionX,
    PositionY,
}

impl Geometry {
    pub const ALL: [Self; 9] = [
        Self::Mode,
        Self::Position,
        Self::Size,
        Self::Repeat,
        Self::Origin,
        Self::Clip,
        Self::Composite,
        Self::PositionX,
        Self::PositionY,
    ];

    pub fn css_property(self) -> &'static str {
        match self {
            Self::Mode => "mask-mode",
            Self::Position => "mask-position",
            Self::PositionX => POSITION_AXES[0],
            Self::PositionY => POSITION_AXES[1],
            Self::Size => "mask-size",
            Self::Repeat => "mask-repeat",
            Self::Origin => "mask-origin",
            Self::Clip => "mask-clip",
            Self::Composite => "mask-composite",
        }
    }

    pub fn initial(self) -> &'static str {
        match self {
            Self::Mode => "match-source",
            Self::Position => "0% 0%",
            Self::PositionX | Self::PositionY => "0%",
            Self::Size => "auto",
            Self::Repeat => "repeat",
            Self::Origin | Self::Clip => "border-box",
            Self::Composite => "add",
        }
    }

    pub fn apply(self, layers: &mut [m::FillLayer], raw: &str) -> Option<()> {
        match self {
            Self::Position => fill::apply_position(layers, raw),
            Self::PositionX | Self::PositionY => {
                let raw = if matches!(css_text::css_wide_keyword(raw), Some("initial" | "unset")) {
                    self.initial()
                } else {
                    raw
                };
                fill::apply_position_axis(layers, raw, self == Self::PositionX)
            }
            Self::Size => fill::apply_size(layers, raw),
            Self::Repeat => fill::apply_repeat(layers, raw),
            Self::Mode => fill::apply_layer_list(layers, raw, mode, |layer, value| {
                layer.mode = Some(value);
            }),
            Self::Origin => fill::apply_layer_list(layers, raw, coord_box, |layer, value| {
                layer.origin = Some(value);
            }),
            Self::Clip => fill::apply_layer_list(layers, raw, clip_box, |layer, value| {
                layer.clip = Some(value);
            }),
            Self::Composite => fill::apply_layer_list(layers, raw, composite, |layer, value| {
                layer.composite = Some(value);
            }),
        }
    }

    /// The same longhand out of an already composed list, bottom layer first.
    pub fn copy(self, layers: &mut [m::FillLayer], from: &[m::FillLayer]) {
        if from.is_empty() {
            return;
        }
        let count = layers.len();
        for (index, layer) in layers.iter_mut().enumerate() {
            // Both lists count from the top layer, and the shorter one repeats.
            let source = &from[from.len() - 1 - (count - 1 - index) % from.len()];
            match self {
                Self::Mode => layer.mode = source.mode,
                Self::Position => layer.position = source.position.clone(),
                Self::PositionX | Self::PositionY => {
                    let position = layer.position.get_or_insert_with(fill::default_position);
                    let original = source
                        .position
                        .clone()
                        .unwrap_or_else(fill::default_position);
                    if self == Self::PositionX {
                        position.x = original.x;
                    } else {
                        position.y = original.y;
                    }
                }
                Self::Size => layer.size = source.size.clone(),
                Self::Repeat => layer.repeat = source.repeat.clone(),
                Self::Origin => layer.origin = source.origin,
                Self::Clip => layer.clip = source.clip,
                Self::Composite => layer.composite = source.composite,
            }
        }
    }
}

#[derive(Default)]
struct ShorthandLayer {
    image: Option<String>,
    position: Vec<String>,
    size: Vec<String>,
    repeat: Vec<String>,
    boxes: Vec<String>,
    composite: Option<String>,
    mode: Option<String>,
}

fn shorthand_layer(raw: &str) -> Option<ShorthandLayer> {
    let mut layer = ShorthandLayer::default();
    let mut in_size = false;
    let words = css_text::components(raw);
    if words.is_empty() {
        return None;
    }
    for word in words {
        let lower = word.to_ascii_lowercase();
        let length = || crate::value::length(word).is_some();
        if word == "/" {
            if in_size || layer.position.is_empty() {
                return None;
            }
            in_size = true;
        } else if in_size
            && layer.size.len() < 2
            && (length() || matches!(lower.as_str(), "auto" | "cover" | "contain"))
        {
            layer.size.push(word.to_owned());
        } else if lower == "none" || lower.starts_with("url(") || lower.contains("gradient(") {
            if layer.image.replace(word.to_owned()).is_some() {
                return None;
            }
        } else if matches!(
            lower.as_str(),
            "repeat" | "no-repeat" | "repeat-x" | "repeat-y" | "space" | "round"
        ) {
            layer.repeat.push(word.to_owned());
        } else if coord_box(&lower).is_some() || lower == "no-clip" {
            layer.boxes.push(lower);
        } else if composite(&lower).is_some() {
            if layer.composite.replace(lower).is_some() {
                return None;
            }
        } else if mode(&lower).is_some() {
            if layer.mode.replace(lower).is_some() {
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
    let boxes_valid = match layer.boxes.as_slice() {
        [] => true,
        // One box sets both areas; `no-clip` alone sets only the clip.
        [_] => true,
        [origin, _] => origin != "no-clip",
        _ => false,
    };
    let complete = !(in_size && layer.size.is_empty())
        && layer.position.len() <= 4
        && layer.repeat.len() <= 2
        && boxes_valid;
    complete.then_some(layer)
}

/// The eight longhands of `mask`, one comma-separated entry per layer. Every longhand is
/// written, because the shorthand resets the ones a layer leaves out.
pub fn shorthand_longhands(raw: &str) -> Option<Vec<(&'static str, String)>> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let layers = css_text::split_top(raw, ',')?
        .into_iter()
        .map(shorthand_layer)
        .collect::<Option<Vec<_>>>()?;
    let joined = |words: &[String]| (!words.is_empty()).then(|| words.join(" "));
    let column = |initial: &str, read: &dyn Fn(&ShorthandLayer) -> Option<String>| {
        layers
            .iter()
            .map(|layer| read(layer).unwrap_or_else(|| initial.to_owned()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    Some(vec![
        ("mask-image", column("none", &|layer| layer.image.clone())),
        (
            "mask-mode",
            column("match-source", &|layer| layer.mode.clone()),
        ),
        (
            "mask-position",
            column("0% 0%", &|layer| joined(&layer.position)),
        ),
        ("mask-size", column("auto", &|layer| joined(&layer.size))),
        (
            "mask-repeat",
            column("repeat", &|layer| joined(&layer.repeat)),
        ),
        (
            "mask-origin",
            column("border-box", &|layer| {
                layer
                    .boxes
                    .first()
                    .filter(|value| *value != "no-clip")
                    .cloned()
            }),
        ),
        (
            "mask-clip",
            column("border-box", &|layer| layer.boxes.last().cloned()),
        ),
        (
            "mask-composite",
            column("add", &|layer| layer.composite.clone()),
        ),
    ])
}

/// The mask layers one shorthand declares on its own.
pub fn parse_shorthand(raw: &str) -> Option<Vec<m::FillLayer>> {
    let longhands = shorthand_longhands(raw)?;
    let mut input = MaskInput::default();
    for (property, value) in &longhands {
        input.push(property, value);
    }
    match compose(&input) {
        V::FillLayers { layers } => Some(layers),
        V::Clamp { .. }
        | V::Length { .. }
        | V::LengthExpression { .. }
        | V::Color { .. }
        | V::Number { .. }
        | V::Keyword { .. }
        | V::Tracks { .. }
        | V::GridAreas { .. }
        | V::GridLine { .. }
        | V::NineSlice { .. }
        | V::ImageSlice { .. }
        | V::Reflection { .. }
        | V::Transforms { .. }
        | V::Filters { .. }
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

/// Whether a declaration feeds the composed `maskLayers` value. Legacy prefixed names count.
pub fn input_property(css_property: &str) -> bool {
    let name = crate::legacy::canonical_property_name(css_property);
    name == "mask" || inputs().any(|input| input == name)
}

/// The mask declarations of one declaration block, in source order. Slot 0 is the image
/// list; the others follow [`Geometry::ALL`]. Each slot keeps whether it was `!important`.
#[derive(Default)]
pub struct MaskInput<'a> {
    slots: [Option<(Cow<'a, str>, bool)>; LONGHANDS.len() + POSITION_AXES.len()],
    failure: Option<String>,
}

/// Why an inline mask that does not declare every longhand waits for the cascade: each
/// undeclared longhand still comes from the stylesheet.
pub const INLINE_PENDING: &str = "inline mask longhands compose with the stylesheet mask longhands";

impl<'a> MaskInput<'a> {
    pub fn push(&mut self, css_property: &str, raw: &'a str) -> bool {
        self.push_with_importance(css_property, raw, false)
    }

    /// Within one block an `!important` declaration wins over any normal one; among equal
    /// importance the later declaration wins.
    pub fn push_with_importance(
        &mut self,
        css_property: &str,
        raw: &'a str,
        important: bool,
    ) -> bool {
        let (name, legacy) = crate::legacy::standard_declaration(css_property, raw);
        let raw = match legacy {
            crate::legacy::LegacyValue::Standard(value) => value,
            crate::legacy::LegacyValue::Unsupported(reason) => {
                self.failure = Some(format!("{css_property}: {reason}"));
                Cow::Borrowed(raw)
            }
            crate::legacy::LegacyValue::Invalid => return input_property(css_property),
        };
        if name == "mask" {
            let Some(longhands) = shorthand_longhands(&raw) else {
                self.failure = Some(format!("{css_property}: {raw}"));
                return true;
            };
            for (property, value) in longhands {
                self.set(property, Cow::Owned(value), important);
            }
            return true;
        }
        if !inputs().any(|input| input == name) {
            return false;
        }
        self.set(name, raw, important);
        true
    }

    /// Marks the block as unreadable, for example when declaration order is unknown.
    pub fn fail(&mut self, text: String) {
        self.failure = Some(text);
    }

    fn set(&mut self, name: &str, raw: Cow<'a, str>, important: bool) {
        let Some(index) = inputs().position(|longhand| longhand == name) else {
            return;
        };
        if POSITION_AXES.contains(&name)
            && !important
            && self
                .slot("mask-position")
                .is_some_and(|(_, earlier)| *earlier)
        {
            return;
        }
        let slot = &mut self.slots[index];
        if slot
            .as_ref()
            .is_some_and(|(_, earlier)| *earlier && !important)
        {
            return;
        }
        *slot = Some((raw, important));
        // A later pair replaces any earlier component of no greater importance.
        // Keeping only surviving overrides makes css_text round-trip in slot order.
        if name == "mask-position" {
            for axis in &mut self.slots[LONGHANDS.len()..] {
                if axis
                    .as_ref()
                    .is_some_and(|(_, earlier)| important || !earlier)
                {
                    *axis = None;
                }
            }
        }
    }

    pub fn present(&self) -> bool {
        self.slots.iter().any(Option::is_some) || self.failure.is_some()
    }

    fn slot(&self, longhand: &str) -> Option<&(Cow<'a, str>, bool)> {
        let index = inputs().position(|name| name == longhand)?;
        self.slots[index].as_ref()
    }

    /// The declared value of one longhand or surviving axis override.
    pub fn declared(&self, longhand: &str) -> Option<&str> {
        self.slot(longhand).map(|(raw, _)| raw.as_ref())
    }

    /// The declared longhands as `name: value` declarations in standard spelling.
    pub fn css_text(&self) -> String {
        inputs()
            .zip(&self.slots)
            .filter_map(|(name, slot)| slot.as_ref().map(|(raw, _)| format!("{name}: {raw}")))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// Reads [`MaskInput::css_text`] back.
    pub fn parse(text: &str) -> MaskInput<'static> {
        let mut input = MaskInput::default();
        for piece in text.split("; ") {
            if let Some((name, value)) = piece.split_once(": ") {
                input.set(name, Cow::Owned(value.to_owned()), false);
            }
        }
        input
    }

    /// The value an inline block contributes and its importance. A block that declares
    /// every longhand composes on its own; any other block waits for the cascade with
    /// [`INLINE_PENDING`], because the stylesheet still supplies the undeclared longhands.
    pub fn inline_value(&self) -> (V, Option<bool>) {
        let mut flags = self.slots.iter().flatten().map(|(_, important)| *important);
        let first = flags.next();
        if flags.any(|important| Some(important) != first) {
            return (
                unresolved(
                    self.css_text(),
                    "inline mask longhands mix !important and normal declarations",
                ),
                None,
            );
        }
        let importance = first.filter(|important| *important);
        if self.failure.is_some() || self.slots[..LONGHANDS.len()].iter().all(Option::is_some) {
            return (compose(self), importance);
        }
        (unresolved(self.css_text(), INLINE_PENDING), importance)
    }
}

fn unresolved(text: String, reason: &str) -> V {
    V::Unresolved {
        text,
        reason: reason.into(),
        refinement: None,
    }
}

/// The composed `maskLayers` value. A longhand without an image list keeps the element
/// unmasked; any value outside the modeled grammar leaves the whole list unresolved.
pub fn compose(input: &MaskInput<'_>) -> V {
    if let Some(text) = &input.failure {
        return unresolved(
            text.clone(),
            "mask requires unsupported mask-layer evaluation",
        );
    }
    let image = input.declared("mask-image").unwrap_or("none");
    let Some(mut layers) = parse_images(image) else {
        return unresolved(
            format!("mask-image: {image}"),
            "mask-image requires unsupported mask-layer evaluation",
        );
    };
    if layers.is_empty() {
        return V::FillLayers { layers };
    }
    for geometry in Geometry::ALL {
        if geometry == Geometry::Position
            && POSITION_AXES
                .iter()
                .all(|name| input.declared(name).is_some())
        {
            continue;
        }
        if let Some(raw) = input.declared(geometry.css_property())
            && geometry.apply(&mut layers, raw).is_none()
        {
            let property = geometry.css_property();
            return unresolved(
                format!("{property}: {raw}"),
                "mask layer geometry requires unsupported mask-layer evaluation",
            );
        }
    }
    V::FillLayers { layers }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn composed(declarations: &[(&str, &str)]) -> V {
        let mut input = MaskInput::default();
        for (property, value) in declarations {
            assert!(input.push(property, value), "{property}");
        }
        compose(&input)
    }

    fn layers(value: V) -> Vec<m::FillLayer> {
        match value {
            V::FillLayers { layers } => layers,
            other => panic!("not mask layers: {other:?}"),
        }
    }

    #[test]
    fn mask_axes_survive_inline_serialization_only_when_they_win() {
        let mut input = MaskInput::default();
        input.push("mask-image", "url(a.svg)");
        input.push("-webkit-mask-position-x", "80%");
        input.push("mask-position", "10% 30%");
        assert_eq!(input.declared("-webkit-mask-position-x"), None);
        input.push_with_importance("-webkit-mask-position-y", "bottom", true);
        input.push("mask-position", "20% 60%");
        let round_trip = MaskInput::parse(&input.css_text());
        assert_eq!(
            layers(compose(&round_trip))[0].position,
            fill::parse_position("20% 100%")
        );
        input.push_with_importance("mask-position", "40% 70%", true);
        input.push("-webkit-mask-position-x", "0%");
        assert_eq!(
            layers(compose(&input))[0].position,
            fill::parse_position("40% 70%")
        );
    }

    #[test]
    fn inline_blocks_wait_for_the_stylesheet_unless_they_declare_every_longhand() {
        let inline = |declarations: &[(&str, &str, bool)]| {
            let mut input = MaskInput::default();
            for (property, value, important) in declarations {
                input.push_with_importance(property, value, *important);
            }
            input.inline_value()
        };
        // A lone longhand keeps the stylesheet image instead of removing the mask.
        let (value, _) = inline(&[("mask-size", "20px", false)]);
        assert!(
            matches!(&value, V::Unresolved { reason, text, .. } if reason == INLINE_PENDING && text == "mask-size: 20px"),
            "{value:?}"
        );
        // A lone image keeps the stylesheet geometry.
        let (value, _) = inline(&[("mask-image", "url(x.svg)", false)]);
        assert!(matches!(&value, V::Unresolved { reason, .. } if reason == INLINE_PENDING));
        assert_eq!(
            MaskInput::parse("mask-image: url(x.svg); mask-size: 20px").declared("mask-size"),
            Some("20px")
        );
        // The shorthand declares every longhand.
        let (value, importance) = inline(&[("mask", "url(a.svg) no-repeat", false)]);
        assert!(matches!(value, V::FillLayers { .. }) && importance.is_none());
        // An important declaration is not replaced by a later normal one.
        let (value, importance) =
            inline(&[("mask", "url(a.svg)", true), ("mask-image", "none", false)]);
        assert!(
            matches!(&value, V::FillLayers { layers } if layers.len() == 1),
            "{value:?}"
        );
        assert_eq!(importance, Some(true));
        let (value, _) = inline(&[
            ("mask-repeat", "no-repeat", false),
            ("mask-image", "url(a.svg)", true),
        ]);
        assert!(matches!(&value, V::Unresolved { reason, .. } if reason.contains("!important")));
    }

    #[test]
    fn the_shorthand_writes_every_longhand_with_mask_initials() {
        let longhands = shorthand_longhands(
            "url(a.svg) center / contain no-repeat luminance, linear-gradient(red, blue) content-box no-clip subtract",
        )
        .expect("shorthand");
        let get = |name: &str| {
            longhands
                .iter()
                .find(|(property, _)| *property == name)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(
            get("mask-image"),
            Some("url(a.svg), linear-gradient(red, blue)")
        );
        assert_eq!(get("mask-mode"), Some("luminance, match-source"));
        assert_eq!(get("mask-position"), Some("center, 0% 0%"));
        assert_eq!(get("mask-size"), Some("contain, auto"));
        assert_eq!(get("mask-repeat"), Some("no-repeat, repeat"));
        assert_eq!(get("mask-origin"), Some("border-box, content-box"));
        assert_eq!(get("mask-clip"), Some("border-box, no-clip"));
        assert_eq!(get("mask-composite"), Some("add, subtract"));
        // A lone `no-clip` sets only the clip.
        let lone = shorthand_longhands("url(a.svg) no-clip").expect("shorthand");
        assert!(lone.contains(&("mask-origin", "border-box".into())));
        assert!(lone.contains(&("mask-clip", "no-clip".into())));
        for invalid in [
            "url(a.svg) no-clip border-box",
            "url(a) url(b)",
            "url(a) / 10px",
            "",
        ] {
            assert_eq!(shorthand_longhands(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn longhands_apply_to_the_layers_from_the_top() {
        let layers = layers(composed(&[
            ("mask-image", "url(top.svg), url(bottom.svg)"),
            ("mask-size", "10px 20px, cover"),
            ("mask-repeat", "no-repeat"),
            ("mask-origin", "fill-box, view-box"),
            ("mask-clip", "padding-box, no-clip"),
            ("mask-mode", "alpha, luminance"),
            ("mask-composite", "intersect, exclude"),
        ]));
        assert_eq!(layers.len(), 2);
        let (bottom, top) = (&layers[0], &layers[1]);
        assert_eq!(bottom.size, Some(m::FillSize::Cover));
        assert_eq!(bottom.origin, Some(m::FillBox::BorderBox));
        assert_eq!(bottom.clip, Some(m::FillBox::NoClip));
        assert_eq!(bottom.mode, Some(m::MaskMode::Luminance));
        assert_eq!(bottom.composite, Some(m::MaskComposite::Exclude));
        assert_eq!(top.origin, Some(m::FillBox::ContentBox));
        assert_eq!(top.clip, Some(m::FillBox::PaddingBox));
        assert_eq!(top.mode, Some(m::MaskMode::Alpha));
        assert_eq!(top.composite, Some(m::MaskComposite::Intersect));
        for layer in &layers {
            assert_eq!(
                layer.repeat,
                Some(m::FillRepeat {
                    x: m::FillRepeatMode::NoRepeat,
                    y: m::FillRepeatMode::NoRepeat,
                })
            );
        }
    }

    #[test]
    fn prefixed_names_and_legacy_keywords_reach_the_same_layers() {
        let standard = composed(&[
            ("mask", "url(a.svg) no-repeat"),
            ("mask-size", "100% 100%"),
            ("mask-composite", "intersect"),
            ("mask-clip", "content-box"),
        ]);
        let prefixed = composed(&[
            ("-webkit-mask", "url(a.svg) no-repeat"),
            ("-webkit-mask-size", "100% 100%"),
            ("-webkit-mask-composite", "source-in"),
            ("-webkit-mask-clip", "content"),
        ]);
        assert_eq!(standard, prefixed);
        assert!(matches!(
            composed(&[
                ("-webkit-mask-image", "url(a.svg)"),
                ("-webkit-mask-composite", "copy")
            ]),
            V::Unresolved { .. }
        ));
    }

    #[test]
    fn none_layers_are_transparent_and_a_list_of_none_is_no_mask() {
        assert_eq!(layers(composed(&[("mask-image", "none, none")])), vec![]);
        assert_eq!(layers(composed(&[("mask-size", "10px")])), vec![]);
        let layers = layers(composed(&[("mask-image", "none, url(a.svg)")]));
        assert_eq!(
            layers[1].paint,
            m::FillPaint::Solid {
                color: TRANSPARENT.into()
            }
        );
        for invalid in [
            ("mask-image", "url(#mask)"),
            ("mask-image", "element(#a)"),
            ("mask-image", "url(masks.svg#star)"),
            ("mask", "url(\"https://x.test/m.svg#star\") no-repeat"),
        ] {
            assert!(
                matches!(composed(&[invalid]), V::Unresolved { .. }),
                "{invalid:?}"
            );
        }
        assert!(matches!(
            composed(&[("mask-image", "url(a.svg)"), ("mask-mode", "bright")]),
            V::Unresolved { .. }
        ));
    }
}
