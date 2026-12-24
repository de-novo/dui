//! The ranges the values of a drawing lie in.

use super::{
    DrawCommand, DrawFilter, DrawImagePaint, DrawImageSource, DrawPaint, DrawPaintSource,
    DrawStroke, Drawing,
};

impl DrawFilter {
    fn first_invalid(&self) -> Option<&'static str> {
        match self {
            Self::Blur {
                std_deviation_x,
                std_deviation_y,
                ..
            } => (*std_deviation_x < 0.0 || *std_deviation_y < 0.0)
                .then_some("a blur's standard deviation cannot be negative"),
            Self::Offset { .. } => None,
            Self::ColorMatrix { values } => {
                (values.len() != 20).then_some("a color matrix has 20 values")
            }
            Self::Shadow {
                color,
                std_deviation,
                ..
            } => rgba(color).or_else(|| {
                (*std_deviation < 0.0).then_some("a shadow's standard deviation cannot be negative")
            }),
            Self::AlphaThreshold { min, max, color } => fraction(*min)
                .or_else(|| fraction(*max))
                .or_else(|| rgba(color)),
        }
    }
}

impl Drawing {
    /// The first number of the drawing that is not finite, as a JSON pointer below the
    /// drawing, or `None` when all are.
    pub fn first_non_finite(&self) -> Option<String> {
        let value = serde_json::to_value(self).ok()?;
        non_finite(&value, String::new())
    }
}

impl Drawing {
    /// The first value of the drawing outside its range, as a JSON pointer below the
    /// drawing and a message, or `None` when all are in range.
    pub fn first_invalid(&self) -> Option<(String, &'static str)> {
        if self.width <= 0.0 || self.height <= 0.0 {
            return Some((String::new(), "a drawing needs a positive width and height"));
        }
        if let Some(message) = self.invalid_replacement() {
            return Some(("/replacesElement".to_owned(), message));
        }
        let mut layers = 0usize;
        for (index, command) in self.commands.iter().enumerate() {
            let unbalanced = match command {
                DrawCommand::BeginLayer { .. } => {
                    layers += 1;
                    None
                }
                DrawCommand::EndLayer if layers == 0 => {
                    Some("an endLayer needs an open beginLayer")
                }
                DrawCommand::EndLayer => {
                    layers -= 1;
                    None
                }
                DrawCommand::Save
                | DrawCommand::Restore
                | DrawCommand::Transform { .. }
                | DrawCommand::SetTransform { .. }
                | DrawCommand::Clip { .. }
                | DrawCommand::Fill { .. }
                | DrawCommand::Stroke { .. }
                | DrawCommand::Clear { .. }
                | DrawCommand::Text { .. }
                | DrawCommand::TextBox { .. }
                | DrawCommand::Image { .. }
                | DrawCommand::Content
                | DrawCommand::Unsupported { .. } => None,
            };
            if let Some(message) = unbalanced.or_else(|| command.first_invalid()) {
                return Some((format!("/commands/{index}"), message));
            }
        }
        (layers > 0).then(|| {
            (
                "/commands".to_owned(),
                "every beginLayer needs its endLayer",
            )
        })
    }
}

impl Drawing {
    fn invalid_replacement(&self) -> Option<&'static str> {
        let place = self.replaces_element?;
        if place.width <= 0.0 || place.height <= 0.0 {
            return Some("a drawing replaces an element with a positive width and height");
        }
        self.paints_content()
            .then_some("a drawing that replaces its element does not paint its content")
    }
}

impl DrawCommand {
    fn first_invalid(&self) -> Option<&'static str> {
        match self {
            Self::BeginLayer {
                opacity,
                filters,
                projection,
                ..
            } => fraction(*opacity)
                .or_else(|| filters.iter().find_map(DrawFilter::first_invalid))
                .or_else(|| projection.as_ref().and_then(invertible)),
            Self::Fill { paint, .. } => paint.first_invalid(),
            Self::Stroke { paint, stroke, .. } => {
                paint.first_invalid().or_else(|| stroke.first_invalid())
            }
            Self::Text {
                paint,
                stroke,
                font,
                ..
            } => paint
                .first_invalid()
                .or_else(|| stroke.as_ref().and_then(DrawStroke::first_invalid))
                .or_else(|| (font.size < 0.0).then_some("a font size cannot be negative")),
            Self::TextBox { .. } => self.invalid_text_box(),
            Self::Image {
                image,
                width,
                height,
                anchor,
                pixels_per_unit,
                source_rect,
                opacity,
                ..
            } => fraction(*opacity)
                .or_else(|| units(anchor))
                .or_else(|| picture(image, [*width, *height], *pixels_per_unit, *source_rect)),
            Self::EndLayer
            | Self::Save
            | Self::Restore
            | Self::Transform { .. }
            | Self::SetTransform { .. }
            | Self::Clip { .. }
            | Self::Clear { .. }
            | Self::Content
            | Self::Unsupported { .. } => None,
        }
    }

    fn invalid_text_box(&self) -> Option<&'static str> {
        let Self::TextBox {
            paint,
            font,
            width,
            height,
            line_height,
            anchor,
            range,
            stroke,
            ..
        } = self
        else {
            return None;
        };
        paint
            .first_invalid()
            .or_else(|| (font.size < 0.0).then_some("a font size cannot be negative"))
            .or_else(|| {
                [*width, *height, *line_height]
                    .iter()
                    .flatten()
                    .any(|length| *length < 0.0)
                    .then_some("a text box's sizes cannot be negative")
            })
            .or_else(|| units(anchor))
            .or_else(|| {
                range
                    .is_some_and(|[start, end]| start > end)
                    .then_some("a text range ends at or after its start")
            })
            .or_else(|| stroke.as_ref().and_then(DrawStroke::first_invalid))
    }
}

/// The checks an image command and an image paint share.
fn picture(
    image: &DrawImageSource,
    sides: [Option<f64>; 2],
    pixels_per_unit: f64,
    source_rect: Option<[f64; 4]>,
) -> Option<&'static str> {
    if sides.iter().flatten().any(|side| *side < 0.0) {
        return Some("a picture's sides cannot be negative");
    }
    if pixels_per_unit <= 0.0 {
        return Some("a picture has a positive number of pixels per unit");
    }
    if source_rect.is_some_and(|[_, _, width, height]| width <= 0.0 || height <= 0.0) {
        return Some("the part of a picture has a positive width and height");
    }
    match image {
        DrawImageSource::Drawing {
            pixels_per_unit: Some(pixels),
            ..
        } if *pixels <= 0.0 => Some("a picture has a positive number of pixels per unit"),
        DrawImageSource::Drawing { drawing, .. } => {
            drawing.first_invalid().map(|(_, message)| message)
        }
        DrawImageSource::Asset { asset, execution } => execution
            .as_ref()
            .and_then(|execution| execution.first_invalid(asset)),
        DrawImageSource::Element { .. } => None,
    }
}

impl DrawImagePaint {
    fn first_invalid(&self) -> Option<&'static str> {
        picture(
            &self.image,
            [self.width, self.height],
            self.pixels_per_unit,
            self.source_rect,
        )
        .or_else(|| {
            let [a, b, c, d, _, _] = self.matrix?;
            (a * d - b * c == 0.0).then_some("an image paint's matrix has an inverse")
        })
    }
}

impl DrawPaintSource {
    fn first_invalid(&self) -> Option<&'static str> {
        match self {
            Self::Color { color } => rgba(color),
            Self::LinearGradient { stops, .. }
            | Self::RadialGradient { stops, .. }
            | Self::ConicGradient { stops, .. } => stops
                .iter()
                .find_map(|stop| fraction(stop.offset).or(rgba(&stop.color))),
            Self::Mesh(mesh) => mesh.first_invalid(),
            Self::MeshGradient(mesh) => mesh.first_invalid(),
            Self::Image(paint) => paint.first_invalid(),
            Self::Composite {
                destination,
                source,
                ..
            } => destination
                .first_invalid()
                .or_else(|| source.first_invalid()),
            Self::Backdrop => None,
        }
    }
}

impl DrawPaint {
    fn first_invalid(&self) -> Option<&'static str> {
        fraction(self.opacity)
            .or_else(|| self.source.first_invalid())
            .or_else(|| self.shadow.as_ref().and_then(|shadow| rgba(&shadow.color)))
    }
}

/// A unit point such as an anchor.
fn units(point: &[f64; 2]) -> Option<&'static str> {
    point
        .iter()
        .any(|unit| !(0.0..=1.0).contains(unit))
        .then_some("an anchor lies in 0..=1")
}

fn invertible(m: &[f64; 9]) -> Option<&'static str> {
    let determinant = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
        + m[2] * (m[3] * m[7] - m[4] * m[6]);
    (determinant == 0.0).then_some("a layer's projection has an inverse")
}

impl DrawStroke {
    fn first_invalid(&self) -> Option<&'static str> {
        (self.width < 0.0 || self.miter_limit < 0.0 || self.dash.iter().any(|dash| *dash < 0.0))
            .then_some("stroke widths, miter limits and dashes cannot be negative")
    }
}

fn fraction(value: f64) -> Option<&'static str> {
    (!(0.0..=1.0).contains(&value)).then_some("opacities, stop offsets and alphas lie in 0..=1")
}

pub(super) fn rgba(color: &str) -> Option<&'static str> {
    let digits = color.strip_prefix('#').unwrap_or_default();
    (digits.len() != 8
        || !digits
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
    .then_some("a drawing color is #rrggbbaa in lower case")
}

fn non_finite(value: &serde_json::Value, at: String) -> Option<String> {
    match value {
        serde_json::Value::Number(number) => {
            number.as_f64().is_none_or(|n| !n.is_finite()).then_some(at)
        }
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(index, item)| non_finite(item, format!("{at}/{index}"))),
        serde_json::Value::Object(fields) => fields
            .iter()
            .find_map(|(name, item)| non_finite(item, format!("{at}/{name}"))),
        // JSON has no non-finite numbers; the serializer writes them as null.
        serde_json::Value::Null => Some(at),
        serde_json::Value::Bool(_) | serde_json::Value::String(_) => None,
    }
}
