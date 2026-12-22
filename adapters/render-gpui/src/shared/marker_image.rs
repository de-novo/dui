//! Paints a list marker image in the rectangle `dui-layout` gave its marker symbol.

use crate::RenderEnv;
use gpui::{Bounds, Corners, Window, point, px, size};
use std::collections::BTreeMap;

/// Draws the marker symbol's paint over its rectangle in the marker box `node`. `values`
/// are the list item's, for its image filters and sampling.
pub(super) fn paint(
    node: &dui_layout::BoxNode,
    symbol: &dui_layout::ListMarkerSymbol,
    (opacity, values, env): (f32, &BTreeMap<String, crate::RValue>, &RenderEnv),
    window: &mut Window,
) {
    let Some(paint) = symbol
        .paint
        .as_ref()
        .and_then(|paint| serde_json::to_value(paint).ok())
    else {
        return;
    };
    let rect = Bounds {
        origin: point(
            px((node.x + symbol.x) as f32),
            px((node.y + symbol.y) as f32),
        ),
        size: size(px(symbol.width as f32), px(symbol.height as f32)),
    };
    let tile = (rect, (symbol.width as f32, symbol.height as f32));
    if let Some(image) = crate::fill_layers::sprite(&paint, tile, opacity, (values, env), window) {
        crate::transform::image(window, rect, rect, Corners::default(), image);
    }
}
