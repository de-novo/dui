//! `pixelSnapping`. dui-layout marks each box with its value
//! ([`dui_layout::BoxNode::pixel_snapping`]); the device scale is known only here.
//!
//! - `round` and `round-half-down`: after the card is projected the painter moves the box's edges, and the origins
//!   and baselines of its text lines, to the nearest device pixels. What `textAlign` and
//!   `textIndent` put before a line inside the width of its text stays a part of a pixel.
//! - `auto` and `half-down` leave the box where it is; [`super::style_values::frame`] and the
//!   overflow clips say to which pixel a half goes.
//! - `none`: the background and border cover the pixels at their edges in part
//!   ([`paint_split`]). In a zoomed card nearly every edge lies between two pixels, whatever
//!   the platform does, so the value counts only at the natural size.

use super::{
    group::fill_ring,
    radii::EllipticalRadii,
    style_table::StyleTable,
    style_values::{Rect, Values, keyword, length_px_value},
};
use crate::raster::{self, Place, Raster};
use dui_layout::{BoxNode, PixelSnapping, TextLineFragment};
use gpui::{Hsla, Rgba, Window};

/// Rounded areas are drawn on this part of a device pixel, far finer than a color can show.
pub(super) const FINEST: f64 = 1.0 / 4096.0;

/// Whether `rect` has an edge between two device pixels that it covers in part.
fn splits_pixels(rect: Rect, device: f32) -> bool {
    /// Less of a pixel than a color of 8 bits can show.
    const LEAST: f32 = 1.0 / 512.0;
    let between = |at: gpui::Pixels| {
        let at = f32::from(at) * device;
        (at - at.round()).abs() > LEAST
    };
    [rect.left(), rect.top(), rect.right(), rect.bottom()]
        .into_iter()
        .any(between)
}

/// [`paint_shares`] for an area of a box that stays between two pixels.
pub(super) fn paint_split(
    node: &BoxNode,
    outer: (Rect, EllipticalRadii),
    inner: Option<(Rect, EllipticalRadii)>,
    ink: Hsla,
    window: &mut Window,
) -> bool {
    node.pixel_snapping == PixelSnapping::None && paint_shares(outer, inner, ink, window)
}

/// Fill the rounded `outer` area outside the rounded `inner` one, each pixel by the share of
/// it that lies there. GPUI draws its quads on whole pixels, so this is done on the CPU.
/// `false` when no edge lies between two pixels, so that a quad draws the same, and under a
/// transform, whose areas are never put on pixels.
pub(super) fn paint_shares(
    outer: (Rect, EllipticalRadii),
    inner: Option<(Rect, EllipticalRadii)>,
    ink: Hsla,
    window: &mut Window,
) -> bool {
    let device = window.scale_factor();
    let splits = |area: &(Rect, EllipticalRadii)| splits_pixels(area.0, device);
    if crate::transform::active() || !(splits(&outer) || inner.as_ref().is_some_and(splits)) {
        return false;
    }
    let (area, offset) = raster::local(outer.0, device);
    let inner = inner.map(|(rect, radii)| (rect - offset, radii));
    let color = Rgba::from(ink);
    let key = format!("split:{area:?}:{:?}:{inner:?}:{color:?}:{device}", outer.1);
    let place = Place {
        zoom: FINEST,
        ..Place::default()
    };
    let draw = || {
        let mut out = Raster::placed(area, device, place)?;
        let ink = raster::premultiply([color.r, color.g, color.b, color.a]);
        fill_ring(&mut out, (area, outer.1), inner, |pixel, share| {
            *pixel = ink.map(|value| value * share);
        });
        Some(out)
    };
    crate::color_filter::settled(|| raster::paint_cached(key, offset, window, draw)).is_some()
}

/// `edgeAntialiasing`: the top, right, bottom and left edges that are smoothed, or `None` when
/// the box leaves it to its platform.
fn smoothed(values: &Values) -> Option<[bool; 4]> {
    match keyword(values, "edgeAntialiasing")? {
        "auto" => None,
        listed => Some(
            ["top", "right", "bottom", "left"].map(|edge| listed.split(' ').any(|own| own == edge)),
        ),
    }
}

/// Puts the edges that `edgeAntialiasing` leaves rough on whole device pixels, and lets the
/// other ones cover theirs in part. Core Animation draws the pixels whose middle is between
/// two rough edges. An edge on a middle goes up or left when the layer smooths no edge, and
/// down or right when it smooths another one (`edges-*` in scripts/platforms/value-cases).
pub(super) fn settle_edges(node: &mut BoxNode, styles: &StyleTable, device: f64) {
    if device > 0.0
        && let Some([top, right, bottom, left]) = styles.get(&node.id).and_then(smoothed)
    {
        let any = top || right || bottom || left;
        let edge = |at: f64, smooth: bool| match (smooth, any) {
            (true, _) => at,
            (false, true) => (at * device + 0.5).floor() / device,
            (false, false) => (at * device - 0.5).ceil() / device,
        };
        let (from_x, from_y) = (edge(node.x, left), edge(node.y, top));
        let to_x = edge(node.x + node.width, right);
        let to_y = edge(node.y + node.height, bottom);
        for line in &mut node.text_lines {
            line.x += node.x - from_x;
            line.y += node.y - from_y;
            line.baseline += node.y - from_y;
        }
        (node.x, node.y) = (from_x, from_y);
        (node.width, node.height) = (to_x - from_x, to_y - from_y);
        node.pixel_snapping = if any {
            PixelSnapping::None
        } else {
            PixelSnapping::Auto
        };
    }
    for child in &mut node.children {
        settle_edges(child, styles, device);
    }
}

/// How far, in device pixels or points, a text may lie beside a whole one and still stand on
/// it. Sums and shares of a box carry less noise; a text a little wider than a whole number
/// is more than this beside its place.
const ON_PLACE: f64 = 1e-3;

/// How far, in device pixels, the noise of sums takes a box off half a pixel. Little enough for
/// a text that is hardly wider than whole pixels: `AM` of a Compose time picker, 25.0016 wide,
/// stands 0.0008 before the half.
const NOISE: f64 = 3e-4;

/// Where a text of a box starts, from its place there: at the whole point before it with
/// `text-point`, at the device pixel before it with `text-pixel`. With `text-nearest-point`
/// it starts across at the nearest whole point, and from halfway at the farther one.
fn start_of_text(snapping: PixelSnapping, device: f64, (x, y): (f64, f64)) -> Option<(f64, f64)> {
    let unit = match snapping {
        PixelSnapping::TextPoint | PixelSnapping::TextNearestPoint => 1.0,
        PixelSnapping::TextPixel if device > 0.0 => device,
        PixelSnapping::TextPixel
        | PixelSnapping::Auto
        | PixelSnapping::Round
        | PixelSnapping::RoundHalfDown
        | PixelSnapping::HalfDown
        | PixelSnapping::None => return None,
    };
    let before = |at: f64| (at * unit + ON_PLACE).floor() / unit;
    let across = match snapping {
        PixelSnapping::TextNearestPoint => before(x + 0.5),
        PixelSnapping::TextPoint
        | PixelSnapping::TextPixel
        | PixelSnapping::Auto
        | PixelSnapping::Round
        | PixelSnapping::RoundHalfDown
        | PixelSnapping::HalfDown
        | PixelSnapping::None => before(x),
    };
    Some((across, before(y)))
}

/// What puts a line in the middle across.
#[derive(Clone, Copy, PartialEq)]
enum Middle {
    /// The box around the text centers its content: the text and its room are one view.
    Room,
    /// The text is a view of its own that starts at a device pixel, and aligns its lines to
    /// the middle.
    Own,
}

impl Middle {
    /// What the box of a text says of its lines, or else what centers them: that box, or the
    /// one around it.
    fn of(own: Option<&Values>, around: Option<&Values>) -> Option<Self> {
        if let Some(align) = own.and_then(|values| keyword(values, "textAlign")) {
            return (align == "center").then_some(Self::Own);
        }
        let centers = |values: &Values| {
            let direction = keyword(values, "direction");
            let column = direction.is_some_and(|value| value.starts_with("column"));
            let along = if column {
                "alignItems"
            } else {
                "justifyContent"
            };
            keyword(values, along) == Some("center")
        };
        (own.is_some_and(centers) || around.is_some_and(centers)).then_some(Self::Room)
    }

    /// Where Android starts a line of this width, all in device pixels: it takes the width,
    /// less what goes past an even number, from that of the view, and drops the odd half of
    /// what is left. A view ends at whole pixels, so its middle is at a whole or a half one.
    fn start(self, (from, room): (f64, f64), width: f64) -> f64 {
        let half = (width / 2.0 + ON_PLACE).floor();
        let middle = |at: f64| (at * 2.0).round() / 2.0;
        match self {
            Self::Room => middle(from + room / 2.0).floor() - half,
            Self::Own => {
                let from = middle(from).floor();
                (from + room.round() / 2.0).floor() - half
            }
        }
    }
}

/// Move the lines of a box together, so that the text they are starts where the box says. A
/// line in the middle of an Android view starts by its own width.
fn settle_text(node: &mut BoxNode, device: f64, centered: Option<Middle>) {
    let least = |at: fn(&TextLineFragment) -> f64| node.text_lines.iter().map(at).reduce(f64::min);
    let (Some(x), Some(y)) = (least(|line| line.x), least(|line| line.y)) else {
        return;
    };
    let (x, y) = (node.x + x, node.y + y);
    let Some((to_x, to_y)) = start_of_text(node.pixel_snapping, device, (x, y)) else {
        return;
    };
    let centered = centered.filter(|_| node.pixel_snapping == PixelSnapping::TextPixel);
    for line in &mut node.text_lines {
        let beside = (line.x + (line.width - node.width) / 2.0).abs() * device;
        line.x = match centered {
            Some(middle) if beside < 1.0 => {
                let view = (node.x * device, node.width * device);
                middle.start(view, line.width * device) / device - node.x
            }
            _ => line.x + to_x - x,
        };
        line.y += to_y - y;
        line.baseline += to_y - y;
    }
}

/// How far a line starts inside the text it belongs to: a text takes whole pixels, `textAlign`
/// shares out what the line leaves of them, and `textIndent` moves the first line.
fn inside_text(own: Option<&Values>, line: &TextLineFragment, device: f64) -> f64 {
    let Some(values) = own else { return 0.0 };
    let width = line.width * device;
    let left = ((width - ON_PLACE).ceil() - width).max(0.0) / device;
    let aligned = match keyword(values, "textAlign") {
        Some("center") => left / 2.0,
        Some("end" | "right") => left,
        Some(_) | None => 0.0,
    };
    let indent = match line.line {
        0 => length_px_value(values, "textIndent").unwrap_or(0.0),
        _ => 0.0,
    };
    aligned + f64::from(indent)
}

/// The place and length in a zoomed card of a side that is hardly less than a device pixel long:
/// the whole pixel that its middle is on. Both its edges can be nearest to the same edge of a
/// pixel, and a line of the page would vanish at some places of the card and not at others.
fn whole_hairline(at: f64, length: f64, device: f64) -> Option<(f64, f64)> {
    let pixels = length * device;
    (0.5..1.0).contains(&pixels).then(|| {
        (
            ((at + length / 2.0) * device).floor() / device,
            1.0 / device,
        )
    })
}

/// Snap the marked boxes of a projected tree, `device` pixels to a point. `zoomed` when the
/// card is not drawn at its natural size.
pub(super) fn apply(node: &mut BoxNode, styles: &StyleTable, device: f64, zoomed: bool) {
    settle(node, styles, (device, zoomed), None);
}

fn settle(
    node: &mut BoxNode,
    styles: &StyleTable,
    (device, zoomed): (f64, bool),
    around: Option<&Values>,
) {
    if zoomed && node.pixel_snapping == PixelSnapping::None {
        node.pixel_snapping = PixelSnapping::Auto;
    }
    if zoomed {
        if let Some(across) = whole_hairline(node.x, node.width, device) {
            (node.x, node.width) = across;
        }
        if let Some(down) = whole_hairline(node.y, node.height, device) {
            (node.y, node.height) = down;
        }
    }
    let own = styles.get(&node.id);
    let half_down = node.pixel_snapping == PixelSnapping::RoundHalfDown;
    if (half_down || node.pixel_snapping == PixelSnapping::Round) && device > 0.0 {
        // The noise of sums, such as that of seven shares of a row, does not turn a half.
        let farther = |at: f64| (at * device + 0.5 + NOISE).floor() / device;
        let edge = |at: f64| match half_down {
            true => (at * device - 0.5 - NOISE).ceil() / device,
            false => farther(at),
        };
        let (left, top) = (edge(node.x), edge(node.y));
        let (right, bottom) = (edge(node.x + node.width), edge(node.y + node.height));
        let (dx, dy) = (node.x - left, node.y - top);
        node.x = left;
        node.y = top;
        node.width = right - left;
        node.height = bottom - top;
        for line in &mut node.text_lines {
            // Line positions are relative to the box; keep them where they were on the page,
            // then snap them.
            let inside = inside_text(own, line, device);
            line.x = edge(left + line.x + dx - inside) - left + inside;
            let baseline = farther(top + line.baseline + dy) - top;
            line.y += baseline - line.baseline;
            line.baseline = baseline;
        }
    }
    settle_text(node, device, Middle::of(own, around));
    for child in &mut node.children {
        settle(child, styles, (device, zoomed), own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(snapping: PixelSnapping) -> BoxNode {
        let mut value = serde_json::from_value::<BoxNode>(serde_json::json!({
            "id": "b", "kind": "element", "x": 10.3, "y": 20.7, "width": 30.4, "height": 9.9,
        }))
        .expect("box");
        value.pixel_snapping = snapping;
        value
    }

    #[test]
    fn only_the_listed_edges_cover_a_part_of_their_pixels() {
        // Core Animation covers the columns 10 to 20 of a box from 10.3 to 20.6 when no edge
        // is smoothed, and a share of 0.7 of column 10 when the left one is.
        let settled = |edges: &str| {
            let mut settled = node(PixelSnapping::Auto);
            (settled.x, settled.y) = (10.3, 10.3);
            (settled.width, settled.height) = (10.3, 10.3);
            let value = crate::RValue::Keyword(edges.into());
            let values = Values::from([("edgeAntialiasing".into(), value)]);
            settle_edges(
                &mut settled,
                &StyleTable::from_iter([("b".to_owned(), values)]),
                1.0,
            );
            settled
        };
        let rough = settled("none");
        assert_eq!((rough.x, rough.width), (10.0, 11.0));
        assert_eq!((rough.y, rough.height), (10.0, 11.0));
        assert_eq!(rough.pixel_snapping, PixelSnapping::Auto);
        let left = settled("left");
        assert_eq!((left.x, left.y, left.height), (10.3, 10.0, 11.0));
        assert!((left.x + left.width - 21.0).abs() < 1e-9);
        assert_eq!(left.pixel_snapping, PixelSnapping::None);
    }

    #[test]
    fn an_edge_on_the_middle_of_a_pixel_goes_right_beside_a_smoothed_one() {
        let right_edge = |edges: &str| {
            let mut settled = node(PixelSnapping::Auto);
            (settled.x, settled.width) = (10.5, 10.0);
            let value = crate::RValue::Keyword(edges.into());
            let values = Values::from([("edgeAntialiasing".into(), value)]);
            settle_edges(
                &mut settled,
                &StyleTable::from_iter([("b".to_owned(), values)]),
                1.0,
            );
            settled.x + settled.width
        };
        assert_eq!([right_edge("none"), right_edge("top")], [20.0, 21.0]);
    }

    #[test]
    fn a_text_starts_at_a_whole_point_or_pixel() {
        let mut centered = node(PixelSnapping::TextPoint);
        let style = serde_json::json!({"font": {"family": "sans-serif", "size": 10.0, "weight": 400.0, "italic": false, "letterSpacing": 0.0}, "whiteSpace": "normal", "overflowWrap": "normal"});
        centered.text_lines = serde_json::from_value(serde_json::json!([
            {"line": 0, "text": "one", "x": 5.2, "y": 0.8, "width": 9.0, "height": 4.0, "baseline": 3.9, "style": style},
            {"line": 1, "text": "longer", "x": 1.0, "y": 4.8, "width": 17.4, "height": 4.0, "baseline": 7.9, "style": style},
        ]))
        .expect("lines");
        apply(&mut centered, &StyleTable::default(), 1.0, false);
        assert_eq!((centered.x, centered.y), (10.3, 20.7));
        let near = |found: f64, wanted: f64| assert!((found - wanted).abs() < 1e-9, "{found}");
        let lines = &centered.text_lines;
        // The longer line starts at 11.3 and goes to 11; the shorter one keeps its distance.
        near(centered.x + lines[1].x, 11.0);
        near(centered.x + lines[0].x, 15.2);
        near(centered.y + lines[0].y, 21.0);
        near(centered.y + lines[0].baseline, 24.1);
        near(centered.y + lines[1].y, 25.0);
        let start = |x: f64| start_of_text(PixelSnapping::TextNearestPoint, 2.0, (x, 7.5));
        assert_eq!(
            [132.4, 132.5, 133.0].map(start),
            [132.0, 133.0, 133.0].map(|x| Some((x, 7.0)))
        );
        let mut pixels = node(PixelSnapping::TextPixel);
        pixels.text_lines = centered.text_lines.clone();
        (pixels.x, pixels.y) = (10.9, 21.4);
        apply(&mut pixels, &StyleTable::default(), 2.0, false);
        // 11.6 across goes to 11.5 and 21.7 down to 21.5, with two pixels for a point.
        near(pixels.x + pixels.text_lines[1].x, 11.5);
        near(pixels.y + pixels.text_lines[0].y, 21.5);
    }

    #[test]
    fn android_centers_a_line_by_an_even_width() {
        // Texts of Material buttons, tabs and rails (android-material2.v1.json), in pixels:
        // the place and width of the text, its own width, and where the host starts it.
        for (middle, from, room, width, start) in [
            (Middle::Room, 48.0, 122.0, 121.34, 49.0),
            (Middle::Room, 540.0, 40.0, 39.5, 541.0),
            (Middle::Room, 236.5, 83.0, 82.5, 237.0),
            (Middle::Own, 106.0, 60.0, 60.0, 106.0),
            (Middle::Own, 342.5, 67.0, 66.21, 342.0),
            (Middle::Own, 567.5, 97.0, 97.0, 567.0),
            (Middle::Own, 56.0, 64.0, 63.98, 57.0),
        ] {
            assert_eq!(
                middle.start((from, room), width),
                start,
                "{width} in {room}"
            );
        }
    }

    #[test]
    fn marked_edges_go_on_whole_device_pixels() {
        let mut snapped = node(PixelSnapping::Round);
        apply(&mut snapped, &StyleTable::default(), 2.0, false);
        assert_eq!(
            (snapped.x, snapped.y, snapped.width, snapped.height),
            (10.5, 20.5, 30.0, 10.0)
        );
        for other in [
            PixelSnapping::Auto,
            PixelSnapping::HalfDown,
            PixelSnapping::None,
        ] {
            let mut free = node(other);
            apply(&mut free, &StyleTable::default(), 2.0, false);
            assert_eq!((free.x, free.width), (10.3, 30.4));
        }
    }

    #[test]
    fn half_a_pixel_goes_to_the_farther_or_the_nearer_one() {
        let start = |snapping, x: f64| {
            let mut snapped = node(snapping);
            (snapped.x, snapped.width) = (x, 35.0);
            apply(&mut snapped, &StyleTable::default(), 1.0, false);
            (snapped.x, snapped.width)
        };
        // Shares of a row, such as a seventh, bring a half a hair less.
        for x in [10.5, 10.4998] {
            assert_eq!(start(PixelSnapping::Round, x), (11.0, 35.0));
        }
        assert_eq!(start(PixelSnapping::Round, 13.4992).0, 13.0);
        // The label under an icon of a Compose bar (`tab-bar-item.short-compose`).
        for x in [10.5, 10.5002] {
            assert_eq!(start(PixelSnapping::RoundHalfDown, x), (10.0, 35.0));
        }
        assert_eq!(start(PixelSnapping::RoundHalfDown, 10.6), (11.0, 35.0));
    }

    #[test]
    fn a_line_keeps_its_place_inside_a_rounded_text() {
        // The digit of a day in a Compose date picker: 9.48 wide in the middle of 10 pixels
        // (date-picker-compose-light@1x, the 1).
        let start = |values: &[(&str, crate::RValue)]| {
            let mut day = node(PixelSnapping::Round);
            (day.x, day.y, day.width, day.height) = (176.0, 232.0, 40.0, 40.0);
            let style = serde_json::json!({"font": {"family": "sans-serif", "size": 16.0, "weight": 400.0, "italic": false, "letterSpacing": 0.5}, "whiteSpace": "normal", "overflowWrap": "normal"});
            day.text_lines = serde_json::from_value(serde_json::json!([
                {"line": 0, "text": "1", "x": 15.26, "y": 8.0, "width": 9.48, "height": 24.0, "baseline": 25.0, "style": style},
            ]))
            .expect("line");
            let values = values
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()));
            apply(
                &mut day,
                &StyleTable::from_iter([("b".to_owned(), values.collect())]),
                1.0,
                false,
            );
            day.text_lines[0].x
        };
        let near = |found: f64, wanted: f64| assert!((found - wanted).abs() < 1e-6, "{found}");
        near(start(&[]), 15.0);
        near(
            start(&[("textAlign", crate::RValue::Keyword("center".into()))]),
            15.26,
        );
    }

    /// The divider under the heading of a settings page, one pixel high, at a zoom of 96%.
    #[test]
    fn a_line_of_one_pixel_stays_in_a_zoomed_card() {
        for at in [0.0, 10.5, 10.52, 10.9, 178.53] {
            let mut line = node(PixelSnapping::Auto);
            (line.y, line.height) = (at, 0.96);
            apply(&mut line, &StyleTable::default(), 1.0, true);
            let rows = (line.y + line.height).round() - line.y.round();
            assert_eq!(rows, 1.0, "at {at}");
        }
        let mut faint = node(PixelSnapping::Auto);
        faint.height = 0.2;
        apply(&mut faint, &StyleTable::default(), 1.0, true);
        assert_eq!(faint.height, 0.2);
    }

    #[test]
    fn a_zoomed_card_splits_no_pixels() {
        for (zoomed, expected) in [(false, PixelSnapping::None), (true, PixelSnapping::Auto)] {
            let mut free = node(PixelSnapping::None);
            apply(&mut free, &StyleTable::default(), 2.0, zoomed);
            assert_eq!(free.pixel_snapping, expected);
        }
    }

    #[test]
    fn only_free_edges_split_a_pixel() {
        let at = |x: f32| Rect {
            origin: gpui::point(gpui::px(x), gpui::px(2.0)),
            size: gpui::size(gpui::px(4.0), gpui::px(1.0)),
        };
        assert!(splits_pixels(&node(PixelSnapping::None), at(7.5), 1.0));
        assert!(!splits_pixels(&node(PixelSnapping::None), at(7.5), 2.0));
        assert!(!splits_pixels(&node(PixelSnapping::Auto), at(7.5), 1.0));
    }
}
