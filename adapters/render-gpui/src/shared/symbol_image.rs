//! Places the picture of an icon set in its box.
//!
//! A symbol is `fontSize` tall and centered in its content box, as Flutter centers an icon
//! in a larger box. `replacedContentFit: contain` scales it to the box, as Compose does.

use super::{
    context::SharedPaintContext,
    image_content,
    images::{Image, Images},
    painter::SharedPainter,
    radii::{elliptical_radii, inset, snap},
    style_values::{Rect, Values, edges, frame, keyword, length_px_value},
};
use crate::{RenderEnv, symbol};
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Window, point, px, size};
use serde_json::Value;

/// Properties that only a symbol reads. Elsewhere they change nothing.
pub(crate) fn support(property: &str) -> Option<Result<(), &'static str>> {
    matches!(
        property,
        "symbolRenderingMode"
            | "symbolVariableValue"
            | "symbolVariant"
            | "symbolSecondaryColor"
            | "symbolTertiaryColor"
            | "symbolScale"
            | "symbolColorRenderingMode"
            | "symbolVariableValueMode"
    )
    .then_some(Ok(()))
}

impl SharedPaintContext {
    fn symbol_file(&self, name: &str, env: &RenderEnv, images: &Images) -> Option<Vec<u8>> {
        if let Some(bytes) = images.assets.get(name) {
            return Some(bytes.to_vec());
        }
        if self.archive_only {
            return None;
        }
        std::fs::read(env.asset_dir.as_ref()?.join(name)).ok()
    }
}

/// The window applies the current transform. A group has its own raster scale.
pub(super) enum Target {
    Window(f32),
    Group(f32),
}

/// Share the glyph, tint, overhang and raster cache across both paint paths.
/// An empty destination draws nothing. Missing pictures keep the caller's fallback.
pub(super) fn picture(
    painter: &SharedPainter<'_>,
    model_node: &Value,
    values: &Values,
    area: Rect,
    opacity: f32,
    target: Target,
) -> Result<Option<(Image, Rect)>, ()> {
    let symbol = symbol::of(model_node).ok_or(())?;
    let mut look = symbol::look(model_node, values);
    look.set_dark(painter.env.color_scheme == "dark");
    let mut adjust = image_content::adjust(values);
    // A tint is the ink of a picture with one color.
    if let Some(tint) = adjust.take_plain_tint() {
        look.set_ink(tint);
    }
    let mut images = painter.context.images.borrow_mut();
    let mut mask = look.clone();
    if symbol.glyph.is_some() {
        mask.set_ink(0xffffffff);
    }
    let picture = symbol::picture(&symbol, &mask, |name| {
        painter.context.symbol_file(name, painter.env, &images)
    });
    let Ok(picture) = picture else {
        return Err(());
    };
    let em = length_px_value(values, "fontSize").unwrap_or(16.0 * painter.scale);
    let (width, height) = picture.extent(&look);
    let natural = (width * em, height * em);
    let fit = (f32::from(area.size.width) / natural.0).min(f32::from(area.size.height) / natural.1);
    let factor = match keyword(values, "replacedContentFit") {
        Some("contain" | "fill") => fit,
        Some("scale-down") => fit.min(1.0),
        Some(_) | None => 1.0,
    };
    let (width, height) = (natural.0 * factor, natural.1 * factor);
    if width <= 0.0 || height <= 0.0 {
        return Ok(None);
    }
    let (left, right) = picture.overhang();
    let (left, right) = (left * em * factor, right * em * factor);
    let ink = super::image_paint::positioned_rect(
        area,
        (width, height),
        values,
        painter.env,
        painter.scale,
    )
    .ok_or(())?;
    let place = Bounds {
        origin: point(ink.origin.x - px(left), ink.origin.y),
        size: size(px(left + width + right), px(height)),
    };
    let (place, stretch) = match target {
        Target::Window(device) => {
            let destination = if crate::transform::active() {
                place
            } else {
                snap(place, device)
            };
            (
                destination,
                device * crate::transform::raster_stretch(destination),
            )
        }
        Target::Group(scale) => (snap(place, scale), scale),
    };
    if place.is_empty() {
        return Ok(None);
    }
    let sides = (f32::from(place.size.width), f32::from(place.size.height));
    let (columns, rows) = crate::raster::svg_size(sides, stretch);
    let key = format!("{symbol:?}{look:?}{}{opacity}", adjust.key());
    let size = (columns, rows, sides);
    let known = images
        .symbols
        .get(&key)
        .filter(|(cached, _)| *cached == size)
        .map(|(_, image)| image.clone());
    let image: Option<Image> = known.unwrap_or_else(|| {
        let image = picture
            .pixels(columns, rows, sides)
            .map(|mut pixels| {
                if symbol.glyph.is_some() {
                    look.tint_glyph(&mut pixels);
                }
                crate::render_image(image_content::apply(pixels, adjust))
            })
            .and_then(|image| crate::image_with_opacity(image, opacity));
        let old = images.symbols.insert(key, (size, image.clone()));
        if let Some((_, Some(old))) = old {
            crate::raster::discard(old);
        }
        image
    });
    Ok(Some((image.ok_or(())?, place)))
}

pub(super) fn paint(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    model_node: &Value,
    values: &Values,
    opacity: f32,
    window: &mut Window,
) {
    let rect = frame(node);
    let (padding, radii) = inset(rect, elliptical_radii(values, rect), edges(node.border));
    let (area, _) = inset(padding, radii, edges(node.padding));
    if area.is_empty() || opacity <= 0.0 {
        return;
    }
    let target = Target::Window(window.scale_factor());
    match picture(painter, model_node, values, area, opacity, target) {
        Ok(Some((image, place))) => {
            let image = crate::color_filter::image(image);
            crate::transform::image(window, place, place, Corners::default(), image);
        }
        Ok(None) => {}
        Err(()) => super::image_paint::paint_missing(area, window),
    }
}
