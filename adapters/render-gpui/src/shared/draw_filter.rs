//! Filters of drawing layers. A layer's pixels pass through its filters in order before
//! the layer is composited. The layer is cut at the drawing's edges first, as a canvas
//! layer is a bitmap of the canvas's size, so a blur reads transparent black past the
//! edges and an offset drops what it moves out. The filter region reaches past the
//! drawing so a blur near an edge is not cut short; the drawing's viewport cuts the
//! result. Lengths are in the drawing's own units: the layer's group has no transform of
//! its own, as the HTML Standard measures canvas filters.
//!
//! A color matrix works on unpremultiplied sRGB components (`color-interpolation-filters:
//! sRGB`), as Filter Effects 1 defines `feColorMatrix`.

use dui_core::source_model as sm;
use std::fmt::Write as _;

/// How far a blur reaches, in standard deviations.
const REACH: f64 = 3.0;

/// `content` of a layer with `filters`, cut at the drawing and filtered, after writing the
/// clip and filter into `defs` with ids that start with `id`; `content` itself when there
/// are no filters.
pub(super) fn filtered(
    defs: &mut String,
    id: &str,
    filters: &[sm::DrawFilter],
    (width, height): (f64, f64),
    content: &str,
) -> String {
    if filters.is_empty() {
        return content.to_owned();
    }
    let margin = filters.iter().map(reach).sum::<f64>();
    let _ = write!(
        defs,
        "<clipPath id=\"{id}-cut\" clipPathUnits=\"userSpaceOnUse\">\
         <rect width=\"{width}\" height=\"{height}\"/></clipPath>\
         <filter id=\"{id}\" filterUnits=\"userSpaceOnUse\" primitiveUnits=\"userSpaceOnUse\" \
         x=\"{x}\" y=\"{x}\" width=\"{w}\" height=\"{h}\" \
         color-interpolation-filters=\"sRGB\">",
        x = -margin,
        w = width + 2.0 * margin,
        h = height + 2.0 * margin,
    );
    for filter in filters {
        primitive(defs, filter);
    }
    defs.push_str("</filter>");
    format!("<g filter=\"url(#{id})\"><g clip-path=\"url(#{id}-cut)\">{content}</g></g>")
}

/// Whether `filtered` writes the filter; the drawing's own raster applies the others.
pub(super) fn writes(filter: &sm::DrawFilter) -> bool {
    match filter {
        sm::DrawFilter::Blur { past, .. } => past.is_decal(),
        sm::DrawFilter::Offset { .. } | sm::DrawFilter::ColorMatrix { .. } => true,
        sm::DrawFilter::Shadow { .. } | sm::DrawFilter::AlphaThreshold { .. } => false,
    }
}

/// How far past its input a filter can move or spread pixels.
pub(super) fn reach(filter: &sm::DrawFilter) -> f64 {
    match filter {
        sm::DrawFilter::Blur {
            std_deviation_x,
            std_deviation_y,
            ..
        } => REACH * std_deviation_x.max(*std_deviation_y),
        sm::DrawFilter::Offset { dx, dy } => dx.abs().max(dy.abs()),
        sm::DrawFilter::Shadow {
            std_deviation,
            dx,
            dy,
            ..
        } => REACH * std_deviation + dx.abs().max(dy.abs()),
        sm::DrawFilter::ColorMatrix { .. } | sm::DrawFilter::AlphaThreshold { .. } => 0.0,
    }
}

/// One filter primitive, reading the result of the one before it.
fn primitive(defs: &mut String, filter: &sm::DrawFilter) {
    let _ = match filter {
        sm::DrawFilter::Blur {
            std_deviation_x,
            std_deviation_y,
            ..
        } => write!(
            defs,
            "<feGaussianBlur stdDeviation=\"{std_deviation_x} {std_deviation_y}\"/>"
        ),
        sm::DrawFilter::Offset { dx, dy } => write!(defs, "<feOffset dx=\"{dx}\" dy=\"{dy}\"/>"),
        sm::DrawFilter::ColorMatrix { values } => {
            let values = values
                .iter()
                .map(f64::to_string)
                .collect::<Vec<_>>()
                .join(" ");
            write!(defs, "<feColorMatrix type=\"matrix\" values=\"{values}\"/>")
        }
        // `writes` keeps these out.
        sm::DrawFilter::Shadow { .. } | sm::DrawFilter::AlphaThreshold { .. } => Ok(()),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_without_filters_is_its_content() {
        let mut defs = String::new();
        assert_eq!(filtered(&mut defs, "f", &[], (10.0, 10.0), "<x/>"), "<x/>");
        assert!(defs.is_empty());
    }

    #[test]
    fn filters_are_chained_in_order_after_the_cut() {
        let mut defs = String::new();
        let filters = [
            sm::DrawFilter::Blur {
                std_deviation_x: 2.0,
                std_deviation_y: 1.0,
                past: sm::DrawTile::Decal,
            },
            sm::DrawFilter::Offset { dx: 3.0, dy: -4.0 },
        ];
        let group = filtered(&mut defs, "f", &filters, (30.0, 20.0), "<x/>");
        assert_eq!(
            group,
            "<g filter=\"url(#f)\"><g clip-path=\"url(#f-cut)\"><x/></g></g>"
        );
        assert!(defs.contains("<rect width=\"30\" height=\"20\"/>"));
        // Six for the blur and four for the offset.
        assert!(defs.contains("x=\"-10\" y=\"-10\" width=\"50\" height=\"40\""));
        let blur = defs.find("feGaussianBlur stdDeviation=\"2 1\"");
        let offset = defs.find("feOffset dx=\"3\" dy=\"-4\"");
        assert!(blur.is_some() && offset.is_some() && blur < offset);
    }
}
