//! Pictures an app draws with commands (`drawing` in the model), drawn with the code that
//! draws inline SVG: the command list becomes SVG markup that `usvg` reads and `resvg`
//! rasterizes.
//!
//! The current transform and clip of each command become a `transform` on its shape and a
//! chain of `clipPath`s on a group around it (SVG 2 §14.3.5: a clip path is in the user
//! space of the element that references it, so the group has no transform of its own).
//! `clear` masks out what was drawn before, as the HTML Standard's `clearRect` makes those
//! pixels transparent black. A drawing with more than SVG says is composed on its pixels
//! ([`sheet`]), with the same writer for the shapes. A command that neither draws is left out
//! and named by [`issues`]; nothing is drawn in its place.

mod filters;
mod ink;
mod light;
mod markup;
mod mesh;
mod mode;
mod operators;
mod paths;
mod picture;
mod pictures;
mod projection;
mod shade;
mod sheet;
#[cfg(test)]
mod sheet_tests;
mod shrink;
mod sources;
#[cfg(test)]
mod tests;
mod words;

pub(super) use mode::{Mode, mode};
pub(super) use pictures::content_box;

use super::{
    draw_text::{self, Letters},
    image_content,
    images::{Drawn, Image},
    painter::SharedPainter,
    style_values::Values,
};
use crate::vector_image::Vector;
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{App, Bounds, Pixels, Window};
use markup::{Markup, NO_BOXES};
use pictures::ElementPictures;
use serde_json::Value;
use std::rc::Rc;

/// The drawing of a model node, when it has one.
pub(super) fn read(node: &Value) -> Option<sm::Drawing> {
    serde_json::from_value(node.get("drawing")?.clone()).ok()
}

/// Whether the node has a drawing.
pub(super) fn has_drawing(node: &Value) -> bool {
    node.get("drawing").is_some()
}

/// What the node's drawing contains that is not drawn, as (command, reason) pairs. What
/// only painting finds out, such as a picture without pixels, is reported then.
pub(crate) fn issues(node: &Value) -> Vec<(String, String)> {
    match node.get("drawing") {
        None => Vec::new(),
        Some(_) => match read(node) {
            Some(drawing) => {
                let mut out = Vec::new();
                undrawn(&drawing, false, &mut out);
                out
            }
            None => vec![(
                "drawing".to_owned(),
                "the drawing does not match the model".to_owned(),
            )],
        },
    }
}

/// Adds the commands of `drawing` that no way of drawing it covers.
fn undrawn(drawing: &sm::Drawing, nested: bool, out: &mut Vec<(String, String)>) {
    let mut add = |name: &str, reason: &str| {
        let item = (name.to_owned(), reason.to_owned());
        if !out.contains(&item) {
            out.push(item);
        }
    };
    let mut inner = Vec::new();
    for command in &drawing.commands {
        command.each_image(&mut |image| {
            if let sm::DrawImageSource::Drawing { drawing, .. } = image {
                inner.push(drawing);
            }
        });
        match command {
            sm::DrawCommand::Unsupported { name, reason } => add(name, reason),
            sm::DrawCommand::Text {
                max_width: Some(_), ..
            } => add(
                "maxWidth",
                "condensing text to a maximum width needs its measured width",
            ),
            sm::DrawCommand::TextBox { .. } if nested => add(
                "textBox",
                "a text box of a drawing inside a drawing is not laid out",
            ),
            sm::DrawCommand::Save
            | sm::DrawCommand::Restore
            | sm::DrawCommand::Transform { .. }
            | sm::DrawCommand::SetTransform { .. }
            | sm::DrawCommand::Clip { .. }
            | sm::DrawCommand::Fill { .. }
            | sm::DrawCommand::Stroke { .. }
            | sm::DrawCommand::Clear { .. }
            | sm::DrawCommand::Text { .. }
            | sm::DrawCommand::TextBox { .. }
            | sm::DrawCommand::Image { .. }
            | sm::DrawCommand::Content
            | sm::DrawCommand::BeginLayer { .. }
            | sm::DrawCommand::EndLayer => {}
        }
    }
    for drawing in inner {
        undrawn(drawing, true, out);
    }
}

/// The commands of a drawing that one picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Whole,
    /// Those under the element's content, and those over it.
    Under,
    Over,
}

/// The pixels a drawing of `size` pixels per side fills when drawn in `draw`.
fn pixel_size(drawing: &sm::Drawing, draw: Bounds<Pixels>, window: &Window) -> (u32, u32) {
    match drawing.source {
        // The HTML Standard: a canvas is a bitmap of `width` by `height` pixels that is
        // scaled to its box.
        sm::DrawingSource::Canvas2d => {
            (drawing.width.round() as u32, drawing.height.round() as u32)
        }
        sm::DrawingSource::ComposeDrawScope
        | sm::DrawingSource::AndroidCanvas
        | sm::DrawingSource::SwiftuiGraphicsContext
        | sm::DrawingSource::CoreGraphics
        | sm::DrawingSource::FlutterCanvas
        | sm::DrawingSource::GtkSnapshot
        | sm::DrawingSource::Win2d => {
            let device = window.scale_factor() * crate::transform::raster_stretch(draw);
            let sides = (f32::from(draw.size.width), f32::from(draw.size.height));
            crate::raster::svg_size(sides, device)
        }
    }
}

/// A part of the drawing as an image and the rectangle it fills, placed in `area` like any
/// replaced content (`object-fit`, `object-position`).
pub(super) fn image(
    painter: &SharedPainter<'_>,
    (node, entry, part): (&BoxNode, &Value, Part),
    values: &Values,
    (area, opacity): (Bounds<Pixels>, f32),
    (window, cx): (&Window, &App),
) -> Option<(Image, Bounds<Pixels>)> {
    let drawing = read(entry)?;
    let drawing = match part {
        Part::Whole => drawing,
        Part::Under => mode::side(&drawing, false),
        Part::Over => mode::side(&drawing, true),
    };
    let natural = (drawing.width as f32, drawing.height as f32);
    let draw = super::image_paint::fitted_rect(area, natural, values, painter.env, painter.scale)?;
    let id = entry.get("id").and_then(Value::as_str)?;
    let key = format!("{id}*{part:?}");
    let adjust = image_content::adjust(values);
    let target = (draw, opacity, adjust);
    let image = pixels(painter, (node, id, &key), &drawing, target, (window, cx))?;
    Some((image, draw))
}

/// A drawing the renderer makes itself, such as that of particles, as an image of `draw`.
pub(super) fn placed(
    painter: &SharedPainter<'_>,
    (node, key): (&BoxNode, &str),
    drawing: &sm::Drawing,
    (draw, opacity): (Bounds<Pixels>, f32),
    (window, cx): (&Window, &App),
) -> Option<Image> {
    let target = (draw, opacity, image_content::FROM_IMAGE);
    pixels(
        painter,
        (node, &node.id, key),
        drawing,
        target,
        (window, cx),
    )
}

/// The pixels of a drawing in `draw`, kept under `key`. `id` is the element whose text boxes
/// layout has broken into lines.
fn pixels(
    painter: &SharedPainter<'_>,
    (node, id, key): (&BoxNode, &str, &str),
    drawing: &sm::Drawing,
    (draw, opacity, adjust): (Bounds<Pixels>, f32, image_content::Adjust),
    (window, cx): (&Window, &App),
) -> Option<Image> {
    let size = pixel_size(drawing, draw, window);
    let density = draw_text::density(size.0, drawing.width);
    let upright = (draw_text::density(size.1, drawing.height) - density).abs() < 1e-3;
    let letters = Letters {
        window,
        cx,
        density,
        web: painter.context.web,
    };
    let write = || {
        let tools = sheet::Tools {
            fonts: &font_facts,
            letters: upright.then_some(&letters),
            boxes: painter.context.drawing_text.get(id).unwrap_or(&NO_BOXES),
            pictures: &ElementPictures {
                painter,
                node,
                unit: f64::from(f32::from(draw.size.width)) / drawing.width,
                window,
                cx,
            },
        };
        drawn(drawing, density, tools)
    };
    // The glyphs in the drawing are those of its own resolution.
    let key = format!("{key}*{density:.4}");
    painter
        .context
        .drawing_pixels(&key, write, size, opacity, adjust)
}

/// The drawing as SVG shapes when they say all of it, or else composed on its pixels.
fn drawn(drawing: &sm::Drawing, density: f64, tools: sheet::Tools<'_>) -> Option<Drawn> {
    let fonts = (tools.fonts, tools.letters);
    let (markup, unsaid) = Markup::write(drawing, fonts, Some(tools.boxes));
    if unsaid.is_empty() {
        return Vector::placed(markup.as_bytes()).map(|vector| Drawn::Shapes(Rc::new(vector)));
    }
    let raster = sheet::draw(drawing, density, tools)?;
    Some(Drawn::Pixels(Rc::new(picture::bgra(&raster)?)))
}

/// The families of the font as the page's text uses them, and its em box from the first
/// installed one.
fn font_facts(font: &sm::DrawFont) -> (String, Option<f64>) {
    let names = super::font_families::shared_family_names(&font.families.join(", "), true);
    let below = names.iter().find_map(|name| {
        super::text_font::em_box(&super::font_families::exact_gpui_font(
            name,
            font.weight,
            font.italic,
        ))
    });
    (names.join(", "), below.map(f64::from))
}
