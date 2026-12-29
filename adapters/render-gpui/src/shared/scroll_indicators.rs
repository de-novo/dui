//! The classic scroll indicators of a scroll container. dui-layout places the tracks, the
//! corner and the thumbs ([`dui_layout::ScrollIndicators`]); the painter fills them in the
//! colors Chrome 161 draws on macOS with overlay scrollbars off, or in the
//! `scrollbarColor` thumb and track colors.
//!
//! Measured in Chrome 161: the track is #fafafa with a 1px #e8e8e8 line on its content
//! side and a 1px #ededed line on its outer side, both along its whole length; the corner
//! is #fafafa with #ededed outer lines; the thumb is #c1c1c1 with fully rounded ends. With
//! `scrollbarColor` the track is one plain color and the thumb takes the thumb color.

use super::style_values::{Values, with_opacity};
use crate::{hsla, parse_color};
use dui_layout::{BoxNode, IndicatorRect, ScrollIndicator};
use gpui::{Bounds, Corners, Hsla, Rgba, Window, point, px, size};

const TRACK: u32 = 0xfafafaff;
const CONTENT_LINE: u32 = 0xe8e8e8ff;
const OUTER_LINE: u32 = 0xedededff;
const THUMB: u32 = 0xc1c1c1ff;

/// The thumb and track colors of `scrollbarColor`, when it names them.
fn colors(values: &Values) -> Option<(u32, u32)> {
    let crate::RValue::FillLayers(value) = values.get("scrollbarColor")? else {
        return None;
    };
    let color = |key: &str| value.get(key)?.as_str().and_then(parse_color);
    Some((color("thumb")?, color("track")?))
}

/// One filled rectangle, in the painter's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fill {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) color: u32,
    /// Whether its ends are fully rounded.
    pub(super) round: bool,
}

fn fill(origin: (f64, f64), rect: IndicatorRect, color: u32, round: bool) -> Fill {
    Fill {
        x: origin.0 + rect.x,
        y: origin.1 + rect.y,
        width: rect.width,
        height: rect.height,
        color,
        round,
    }
}

/// The 1px lines of a track along its length: the content side, then the outer side.
fn lines(track: IndicatorRect, vertical: bool, content_before: bool) -> [IndicatorRect; 2] {
    let line = |before: bool| {
        if vertical {
            let x = if before {
                track.x
            } else {
                track.x + track.width - 1.0
            };
            IndicatorRect {
                x,
                width: 1.0,
                ..track
            }
        } else {
            let y = if before {
                track.y
            } else {
                track.y + track.height - 1.0
            };
            IndicatorRect {
                y,
                height: 1.0,
                ..track
            }
        }
    };
    [line(content_before), line(!content_before)]
}

fn bar(
    origin: (f64, f64),
    indicator: &ScrollIndicator,
    vertical: bool,
    (custom, round): (Option<(u32, u32)>, bool),
    out: &mut Vec<Fill>,
) {
    let track = indicator.track;
    match custom {
        Some((_, color)) => out.push(fill(origin, track, color, false)),
        None => {
            out.push(fill(origin, track, TRACK, false));
            let [content, outer] = lines(track, vertical, indicator.content_before);
            out.push(fill(origin, content, CONTENT_LINE, false));
            out.push(fill(origin, outer, OUTER_LINE, false));
        }
    }
    if let Some(thumb) = indicator.thumb {
        let color = custom.map_or(THUMB, |(thumb, _)| thumb);
        out.push(fill(origin, thumb, color, round));
    }
}

/// The corner's outer lines: its right or left edge, whichever faces out, and its bottom.
fn corner(origin: (f64, f64), rect: IndicatorRect, left: bool, out: &mut Vec<Fill>) {
    out.push(fill(origin, rect, TRACK, false));
    let x = if left {
        rect.x
    } else {
        rect.x + rect.width - 1.0
    };
    let side = IndicatorRect {
        x,
        width: 1.0,
        ..rect
    };
    let bottom = IndicatorRect {
        y: rect.y + rect.height - 1.0,
        height: 1.0,
        ..rect
    };
    out.push(fill(origin, side, OUTER_LINE, false));
    out.push(fill(origin, bottom, OUTER_LINE, false));
}

/// The rectangles of `node`'s indicators, back to front.
pub(super) fn fills(node: &BoxNode, values: &Values) -> Vec<Fill> {
    let mut out = Vec::new();
    let Some(indicators) = node.scroll_indicators.as_ref() else {
        return out;
    };
    let origin = (node.x, node.y);
    let custom = colors(values);
    // The thumb of a bar with a thickness of its own is an Android one, with square ends.
    let round = !matches!(
        values.get("scrollbarThickness"),
        Some(crate::RValue::Length(_))
    );
    if let Some(rect) = indicators.corner {
        match custom {
            Some((_, track)) => out.push(fill(origin, rect, track, false)),
            None => {
                let left = indicators
                    .vertical
                    .as_ref()
                    .is_some_and(|bar| !bar.content_before);
                corner(origin, rect, left, &mut out);
            }
        }
    }
    if let Some(vertical) = &indicators.vertical {
        bar(origin, vertical, true, (custom, round), &mut out);
    }
    if let Some(horizontal) = &indicators.horizontal {
        bar(origin, horizontal, false, (custom, round), &mut out);
    }
    out
}

/// An indicator with its own thickness uses an eight-bit premultiplied
/// source. Give GPUI the straight components that yield that source when
/// it blends the quad. Leave CSS indicators and group opacity alone.
fn indicator_ink(color: u32, own: bool) -> Hsla {
    let ink = hsla(color);
    if !own || ink.a <= 0. || ink.a >= 1. {
        return ink;
    }
    let Rgba { r, g, b, a } = Rgba::from(ink);
    let alpha = a * 255.;
    let [r, g, b] = [r, g, b].map(|channel| (channel * alpha).round() / alpha);
    Rgba { r, g, b, a }.into()
}

/// Fill the scroll indicators of `node`.
pub(super) fn paint(node: &BoxNode, values: &Values, opacity: f32, window: &mut Window) {
    let own = matches!(
        values.get("scrollbarThickness"),
        Some(crate::RValue::Length(_))
    );
    for fill in fills(node, values) {
        let bounds = Bounds::new(
            point(px(fill.x as f32), px(fill.y as f32)),
            size(px(fill.width as f32), px(fill.height as f32)),
        );
        let radius = if fill.round {
            px((fill.width.min(fill.height) / 2.0) as f32)
        } else {
            px(0.0)
        };
        let ink = with_opacity(indicator_ink(fill.color, own), opacity);
        crate::transform::fill_rect(window, bounds, Corners::all(radius), ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_layout::ScrollIndicators;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> IndicatorRect {
        IndicatorRect {
            x,
            y,
            width,
            height,
        }
    }

    fn node(indicators: ScrollIndicators) -> BoxNode {
        let mut node: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "s", "kind": "element", "x": 10.0, "y": 20.0, "width": 200.0, "height": 100.0,
        }))
        .expect("box");
        node.scroll_indicators = Some(Box::new(indicators));
        node
    }

    fn classic() -> ScrollIndicators {
        ScrollIndicators {
            vertical: Some(ScrollIndicator {
                track: rect(185.0, 0.0, 15.0, 85.0),
                thumb: Some(rect(189.0, 3.0, 8.0, 18.0)),
                content_before: true,
            }),
            horizontal: None,
            corner: Some(rect(185.0, 85.0, 15.0, 15.0)),
        }
    }

    #[test]
    fn an_eight_bit_source_over_the_window_and_contrasting_backgrounds() {
        let thumb = 0x5d5f6884;
        assert_eq!(indicator_ink(thumb, false), hsla(thumb));
        let Rgba { r, g, b, a } = Rgba::from(indicator_ink(thumb, true));
        let over = |base: [u8; 3]| {
            std::array::from_fn::<_, 3, _>(|i| {
                ([r, g, b][i] * a * 255. + f32::from(base[i]) * (1. - a)).round() as u8
            })
        };
        assert_eq!(over([0; 3]), [48, 49, 54]);
        assert_eq!(over([255; 3]), [171, 172, 177]);
        assert_eq!(over([237, 237, 246]), [162, 163, 173]);
    }

    #[test]
    fn classic_bars_use_the_colors_chrome_161_draws() {
        let fills = fills(&node(classic()), &Values::new());
        let colors: Vec<u32> = fills.iter().map(|fill| fill.color).collect();
        assert_eq!(
            colors,
            [
                TRACK,
                OUTER_LINE,
                OUTER_LINE,
                TRACK,
                CONTENT_LINE,
                OUTER_LINE,
                THUMB
            ]
        );
        // The content line is the track's left column, the outer line its right column.
        assert_eq!((fills[4].x, fills[4].width), (195.0, 1.0));
        assert_eq!((fills[5].x, fills[5].width), (209.0, 1.0));
        // The corner's outer side is its right column and its bottom row.
        assert_eq!((fills[1].x, fills[1].width), (209.0, 1.0));
        assert_eq!((fills[2].y, fills[2].height), (119.0, 1.0));
        let thumb = fills[6];
        assert!(thumb.round);
        assert_eq!((thumb.x, thumb.y, thumb.width), (199.0, 23.0, 8.0));
    }

    #[test]
    fn scrollbar_color_draws_plain_tracks() {
        let mut values = Values::new();
        values.insert(
            "scrollbarColor".to_owned(),
            crate::RValue::FillLayers(serde_json::json!({
                "kind": "scrollbarColor", "thumb": "#ff0000", "track": "#0000ff",
            })),
        );
        let fills = fills(&node(classic()), &values);
        let colors: Vec<u32> = fills.iter().map(|fill| fill.color).collect();
        assert_eq!(colors, [0x0000ffff, 0x0000ffff, 0xff0000ff]);
    }

    #[test]
    fn a_box_without_indicators_draws_nothing() {
        let mut plain = node(classic());
        plain.scroll_indicators = None;
        assert!(fills(&plain, &Values::new()).is_empty());
    }
}
