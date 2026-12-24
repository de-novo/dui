//! The paint calls of a card. Everything the painter draws goes to the window through here,
//! so that [`Recording`] can keep what one card drew and draw it again at another place and
//! size without its boxes.

mod glyphs;
mod outline;
mod recording;
pub(crate) mod span;
#[cfg(test)]
mod sources;

pub(crate) use outline::{Path, PathBuilder};
pub(crate) use recording::{Place, Recording, record};

use gpui::{
    Background, Bounds, BoxShadow, ContentMask, Corners, Hsla, PaintQuad, Pixels, Point,
    RenderImage, ShapedLine, Window,
};
use recording::{Call, begin_mask, cut_by_window, end_mask, keep, recorded_mask};
use std::sync::Arc;

type Area = Bounds<Pixels>;

/// The part of the window that shows. In a recording it is the part of the card, also where
/// the window ends before it, so that the card can move into view later.
pub(crate) fn mask(window: &Window) -> Area {
    recorded_mask().unwrap_or_else(|| window.content_mask().bounds)
}

/// The part of the window that shows, for what draws only that part. A recording of it does
/// not hold the rest.
pub(crate) fn window_mask(window: &Window) -> Area {
    let shown = window.content_mask().bounds;
    cut_by_window(shown);
    shown
}

/// Runs `paint` with only `bounds` showing.
pub(crate) fn masked<R>(
    window: &mut Window,
    bounds: Area,
    paint: impl FnOnce(&mut Window) -> R,
) -> R {
    let recorded = begin_mask(bounds);
    let result = window.with_content_mask(Some(ContentMask { bounds }), paint);
    if recorded {
        end_mask();
    }
    result
}

pub(crate) fn quad(window: &mut Window, quad: PaintQuad) {
        let _span = crate::pen::span::span("pen.quad");
    keep(|| Call::Quad(Box::new(quad.clone())));
    window.paint_quad(quad);
}

pub(crate) fn path(window: &mut Window, path: Path, ink: impl Into<Background>) {
        let _span = crate::pen::span::span("pen.path");
    let ink = ink.into();
    window.paint_path(path.shape.clone(), ink);
    keep(|| Call::Path(Box::new((path, ink))));
}

/// Draws the part of an image that is in `bounds`; the whole image fills `whole`.
pub(crate) fn image(
    window: &mut Window,
    (bounds, whole): (Area, Area),
    corners: Corners<Pixels>,
    image: Arc<RenderImage>,
) -> gpui::Result<()> {
        let _span = crate::pen::span::span("pen.image");
    keep(|| Call::Image(Box::new((bounds, whole, corners, image.clone()))));
    window.paint_image(bounds, whole, corners, image, 0, false)
}

/// Draws a shadow outside or inside of `bounds`, as the shadow says.
pub(crate) fn shadow(
    window: &mut Window,
    bounds: Area,
    corners: Corners<Pixels>,
    shadow: BoxShadow,
) {
    let shadows = std::slice::from_ref(&shadow);
    if shadow.inset {
        window.paint_inset_shadows(bounds, corners, shadows);
    } else {
        window.paint_drop_shadows(bounds, corners, shadows);
    }
    keep(|| Call::Shadow(Box::new((bounds, corners, shadow))));
}

/// Draws a line of one color with the start of its baseline at `baseline`.
pub(crate) fn line(window: &mut Window, line: &ShapedLine, baseline: Point<Pixels>, ink: Hsla) {
        let _span = crate::pen::span::span("pen.line");
    let layout = &**line;
    glyphs::paint(window, layout, baseline, 1.0, ink);
    keep(|| Call::Line(layout.clone(), baseline, ink));
}
