//! Paints the symbols of list markers.

use super::borders::fill_polygons;
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Hsla, Pixels, Window, point, px, size};

fn ellipse_path(rect: Bounds<Pixels>, stroke: Option<Pixels>) -> Option<gpui::Path> {
    let mut builder = stroke.map_or_else(gpui::PathBuilder::fill, gpui::PathBuilder::stroke);
    let left = f32::from(rect.origin.x);
    let top = f32::from(rect.origin.y);
    let width = f32::from(rect.size.width);
    let height = f32::from(rect.size.height);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let center_x = left + width / 2.0;
    let radius = point(px(width / 2.0), px(height / 2.0));
    builder.move_to(point(px(center_x), px(top)));
    builder.arc_to(
        radius,
        px(0.0),
        true,
        true,
        point(px(center_x), px(top + height)),
    );
    builder.arc_to(radius, px(0.0), true, true, point(px(center_x), px(top)));
    builder.close();
    crate::transform::path(builder, rect)
}

pub(super) fn paint_marker_symbol(
    node: &BoxNode,
    symbol: &dui_layout::ListMarkerSymbol,
    right_to_left: bool,
    ink: Hsla,
    window: &mut Window,
) {
    if symbol.width <= 0.0 || symbol.height <= 0.0 {
        return;
    }
    let rect = Bounds {
        origin: point(
            px((node.x + symbol.x) as f32),
            px((node.y + symbol.y) as f32),
        ),
        size: size(px(symbol.width as f32), px(symbol.height as f32)),
    };
    match symbol.kind.as_str() {
        "square" => crate::transform::fill_rect(window, rect, Corners::default(), ink),
        "disc" => {
            if let Some(path) = ellipse_path(rect, None) {
                window.paint_path(path, ink);
            }
        }
        "circle" => {
            let stroke = px(1.0);
            let inset_width = (f32::from(rect.size.width) - 1.0).max(0.0);
            let inset_height = (f32::from(rect.size.height) - 1.0).max(0.0);
            let inset = Bounds {
                origin: point(rect.origin.x + px(0.5), rect.origin.y + px(0.5)),
                size: size(px(inset_width), px(inset_height)),
            };
            if let Some(path) = ellipse_path(inset, Some(stroke)) {
                window.paint_path(path, ink);
            }
        }
        "disclosure-open" | "disclosure-closed" => {
            // Counter Styles 3 §6.4 asks for a triangle; the shape is Chrome's.
            let corners = match (symbol.kind.as_str(), right_to_left) {
                ("disclosure-open", _) => [(0.0, 0.07), (0.5, 0.93), (1.0, 0.07)],
                (_, false) => [(0.0, 0.0), (0.86, 0.5), (0.0, 1.0)],
                (_, true) => [(1.0, 0.0), (0.14, 0.5), (1.0, 1.0)],
            };
            let corners = corners.map(|(x, y): (f32, f32)| {
                rect.origin + point(rect.size.width * x, rect.size.height * y)
            });
            fill_polygons(&[corners.to_vec()], ink, window);
        }
        _ => {}
    }
}
