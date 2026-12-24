//! The value bar of `<progress>` and `<meter>` (HTML §4.10.13, §4.10.14).
//!
//! Attribute values are parsed with the HTML rules for floating-point numbers (§2.3.4.3):
//! the longest number at the start of a string, after ASCII whitespace; what follows it is
//! ignored. A value without a number at its start is invalid and its default applies.
//!
//! No specification gives the bar's look. The painter draws what browsers draw:
//!
//! - With native chrome the bar is a pill half the box high. A progress value has the
//!   `accent-color`; a meter value has the color of its region and ignores `accent-color`.
//! - An author background, border or radius, or `appearance: none`, replaces the native
//!   chrome with plain rectangles in the content box: a green value on a gray track for
//!   progress, and glossy bars of half the height for meter. `box-shadow` does not.
//!
//! The bar starts on the right in a right-to-left element. A progress bar without a value
//! is indeterminate: a fifth of the bar moves along it, as far as `activityOffset` says.

use super::{
    controls::control_part_color,
    native_controls,
    style_values::{Rect, Values, edges, frame, keyword, number as number_value, with_opacity},
    tick_marks,
};
use crate::{RenderEnv, hsla, literal_prop};
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Edges, Window, point, px, size};
use serde_json::{Value, json};

/// The length of the longest floating-point number `text` starts with.
fn number_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(sign);
    let mut end = sign + whole;
    let mut fraction = 0;
    if bytes.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        if whole + fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole + fraction == 0 {
        return 0;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits((end + 1 + sign).min(bytes.len()));
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    end
}

/// A floating-point attribute value.
pub(super) fn number(value: Option<&Value>) -> Option<f64> {
    let parsed = match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => {
            let text = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
            text[..number_length(text)].parse::<f64>().ok()
        }
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    };
    parsed.filter(|number| number.is_finite())
}

/// The filled fraction of a progress bar: `value / max`, with `max` 1 unless it is above
/// zero, and an invalid value 0.
fn progress(value: Option<f64>, max: Option<f64>) -> f32 {
    let max = max.filter(|max| *max > 0.0).unwrap_or(1.0);
    (value.unwrap_or(0.0).clamp(0.0, max) / max) as f32
}

/// How good the value of a meter is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Region {
    Optimum,
    Fair,
    Poor,
}

/// The attributes of a meter.
#[derive(Clone, Copy, Debug, Default)]
struct Meter {
    value: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    low: Option<f64>,
    high: Option<f64>,
    optimum: Option<f64>,
}

impl Meter {
    /// The filled fraction and the region of the value (HTML §4.10.14).
    fn reading(self) -> (f32, Region) {
        let min = self.min.unwrap_or(0.0);
        let max = self.max.unwrap_or(1.0).max(min);
        let value = self.value.unwrap_or(0.0).clamp(min, max);
        let low = self.low.unwrap_or(min).clamp(min, max);
        let high = self.high.unwrap_or(max).clamp(low, max);
        let optimum = self
            .optimum
            .unwrap_or(min + (max - min) / 2.0)
            .clamp(min, max);
        let region = if optimum < low {
            match value {
                value if value <= low => Region::Optimum,
                value if value <= high => Region::Fair,
                _ => Region::Poor,
            }
        } else if optimum > high {
            match value {
                value if value >= high => Region::Optimum,
                value if value >= low => Region::Fair,
                _ => Region::Poor,
            }
        } else if (low..=high).contains(&value) {
            Region::Optimum
        } else {
            Region::Fair
        };
        let fraction = if max > min {
            (value - min) / (max - min)
        } else {
            0.0
        };
        (fraction as f32, region)
    }
}

/// What the bar of an element shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reading {
    Progress(f32),
    /// A progress bar without a value.
    Indeterminate,
    Meter(f32, Region),
}

fn tag(node: &Value) -> &str {
    node.get("tag").and_then(Value::as_str).unwrap_or_default()
}

/// Whether an element is drawn as a value bar.
pub(super) fn is_bar(node: &Value) -> bool {
    matches!(tag(node), "progress" | "meter")
}

fn reading(node: &Value) -> Reading {
    let attribute = |name: &str| number(literal_prop(node, name).as_ref());
    if tag(node) == "meter" {
        let meter = Meter {
            value: attribute("value"),
            min: attribute("min"),
            max: attribute("max"),
            low: attribute("low"),
            high: attribute("high"),
            optimum: attribute("optimum"),
        };
        let (fraction, region) = meter.reading();
        return Reading::Meter(fraction, region);
    }
    let value = node.get("props").and_then(|props| props.get("value"));
    // `null` and `undefined` leave the attribute out.
    let absent = value.is_none_or(|value| {
        value.get("kind").and_then(Value::as_str) == Some("undefined")
            || value.get("value").is_some_and(Value::is_null)
    });
    if absent {
        Reading::Indeterminate
    } else {
        Reading::Progress(progress(attribute("value"), attribute("max")))
    }
}

/// Whether the bar keeps its native look.
pub(super) fn native(node: &Value, values: &Values) -> bool {
    let mut declarations = node
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|declaration| {
            declaration.pointer("/from/syntax").and_then(Value::as_str) != Some("userAgent")
        });
    let replaced = declarations.any(|declaration| {
        declaration
            .get("property")
            .and_then(Value::as_str)
            .is_some_and(|property| {
                property != "boxShadow"
                    && super::controls::CONTROL_BOX_PROPERTIES.contains(&property)
            })
    });
    !replaced && keyword(values, "appearance") != Some("none")
}

/// The part of `area` a value fills, from the inline start.
fn filled(area: Rect, fraction: f32, right_to_left: bool) -> Rect {
    let width = area.size.width * fraction.clamp(0.0, 1.0);
    let mut filled = area;
    filled.size.width = width;
    if right_to_left {
        filled.origin.x = area.right() - width;
    }
    filled
}

/// How far the moving part is on its way along the bar.
fn activity(values: &Values) -> f32 {
    number_value(values, "activityOffset").map_or(0.0, |offset| offset.clamp(0.0, 1.0) as f32)
}

/// The moving part after `offset` of its way from one end of the track to the other. Chrome
/// moves it by whole pixels.
fn moved(mut part: Rect, track: Rect, offset: f32, right_to_left: bool) -> Rect {
    let way = ((track.size.width - part.size.width) * offset).floor();
    part.origin.x += if right_to_left { -way } else { way };
    part
}

/// The middle half of `area`.
pub(super) fn half_height(area: Rect) -> Rect {
    let height = area.size.height * 0.5;
    Bounds {
        origin: point(area.origin.x, area.origin.y + height * 0.5),
        size: size(area.size.width, height),
    }
}

/// Paints the bar of a progress or meter element, above its background and border.
pub(super) fn paint(
    node: &BoxNode,
    entry: &Value,
    values: &Values,
    (env, dark): (&RenderEnv, bool),
    opacity: f32,
    window: &mut Window,
) {
    let right_to_left = keyword(values, "writingDirection") == Some("rtl");
    let reading = reading(entry);
    if native(entry, values) {
        let place = (frame(node), right_to_left);
        paint_native(place, reading, dark, values, opacity, window);
        return;
    }
    let border = edges(node.border);
    let padding = edges(node.padding);
    let content = frame(node).extend(Edges {
        top: -border.top - padding.top,
        right: -border.right - padding.right,
        bottom: -border.bottom - padding.bottom,
        left: -border.left - padding.left,
    });
    if content.is_empty() {
        return;
    }
    let mut plain = |area: Rect, color: u32| {
        let ink = with_opacity(hsla(color), opacity);
        crate::transform::fill_rect(window, area, Corners::default(), ink);
    };
    match reading {
        Reading::Indeterminate => plain(content, 0x808080ff),
        Reading::Progress(fraction) => {
            plain(content, 0x808080ff);
            if fraction > 0.0 {
                plain(filled(content, fraction, right_to_left), 0x008000ff);
            }
        }
        Reading::Meter(fraction, region) => {
            let track = half_height(content);
            paint_gloss(track, TRACK_GLOSS, env, opacity, window);
            if fraction > 0.0 {
                let area = filled(track, fraction, right_to_left);
                paint_gloss(area, gloss(region), env, opacity, window);
            }
        }
    }
}

/// The edge, the light and the middle color of a glossy bar.
type Gloss = [&'static str; 3];

const TRACK_GLOSS: Gloss = ["#dddddd", "#eeeeee", "#cccccc"];

fn gloss(region: Region) -> Gloss {
    match region {
        Region::Optimum => ["#aadd77", "#cceeaa", "#77aa33"],
        Region::Fair => ["#ffee77", "#ffffcc", "#ddbb33"],
        Region::Poor => ["#ff7777", "#ffcccc", "#dd4444"],
    }
}

fn paint_gloss(
    area: Rect,
    [edge, light, middle]: Gloss,
    env: &RenderEnv,
    opacity: f32,
    window: &mut Window,
) {
    let stop =
        |color: &str, at: u32| json!({"color": color, "start": {"value": at, "unit": "percent"}});
    let paint = json!({"kind": "linearGradient", "angle": 180, "stops": [
        stop(edge, 0), stop(light, 20), stop(middle, 45), stop(middle, 55), stop(edge, 100),
    ]});
    let (width, height) = (f32::from(area.size.width), f32::from(area.size.height));
    if let Some(image) = crate::gradient::image(&paint, width, height, opacity, env, window) {
        let image = crate::color_filter::image(image);
        crate::transform::image(window, area, area, Corners::default(), image);
    }
}

/// The native look: a pill with a thin border.
fn paint_native(
    (area, right_to_left): (Rect, bool),
    reading: Reading,
    dark: bool,
    values: &Values,
    opacity: f32,
    window: &mut Window,
) {
    let accent = match reading {
        Reading::Indeterminate | Reading::Progress(_) => control_part_color(values, "accentColor"),
        Reading::Meter(..) => None,
    };
    let palette = native_controls::palette(dark, false, accent);
    let (fraction, color, border) = match reading {
        Reading::Indeterminate => (0.0, palette.accent, palette.track_border),
        Reading::Progress(fraction) => (fraction, palette.accent, palette.track_border),
        Reading::Meter(fraction, region) => {
            let color = match (region, dark) {
                (Region::Optimum, false) => 0x107c10ff,
                (Region::Fair, false) => 0xffb900ff,
                (Region::Poor, false) => 0xd83b01ff,
                (Region::Optimum, true) => 0x74b374ff,
                (Region::Fair, true) => 0xf2c812ff,
                (Region::Poor, true) => 0xe98f6dff,
            };
            let border = if dark {
                palette.track_border
            } else {
                0xcbcbcbff
            };
            (fraction, color, border)
        }
    };
    let mut track = half_height(area);
    if matches!(reading, Reading::Meter(..)) {
        // The bar of a meter is a box of its own and stands on whole pixels.
        let (top, bottom) = (track.top().round(), track.bottom().round());
        track.origin.y = top;
        track.size.height = bottom - top;
    }
    if track.is_empty() {
        return;
    }
    let radius = track.size.height.min(track.size.width) * 0.5;
    let track_color = control_part_color(values, "controlTrackColor").unwrap_or(palette.track);
    let ink = |color: u32| with_opacity(hsla(color), opacity);
    let whole = [track.origin.y, track.size.height]
        .into_iter()
        .all(|length| f32::from(length).fract() == 0.0);
    let pill = |area: Rect| native_controls::rounded(area, radius);
    if whole {
        crate::transform::fill_rect(window, track, Corners::all(radius), ink(track_color));
    } else {
        // A quad stands on whole device pixels; Chrome leaves half covered rows here.
        super::borders::fill_polygons(&[pill(track)], ink(track_color), window);
    }
    let part = match reading {
        Reading::Indeterminate => {
            // The part that goes to and fro, where it starts without an animation.
            let part = filled(track, MOVING_PART, right_to_left);
            Some(pill(moved(part, track, activity(values), right_to_left)))
        }
        Reading::Progress(_) | Reading::Meter(..) => {
            (fraction > 0.0).then(|| pill_part(track, filled(track, fraction, right_to_left)))
        }
    };
    if let Some(part) = part {
        super::borders::fill_polygons(&[part], ink(color), window);
    }
    if whole {
        let mut ring =
            super::background::quad(track, Corners::all(radius), gpui::Hsla::transparent_black());
        ring.border_widths = Edges::all(px(1.0));
        ring.border_color = ink(border);
        crate::transform::paint_quad(window, ring, None);
    } else {
        let inside = track.extend(Edges::all(px(-1.0)));
        let inside = native_controls::rounded(inside, radius - px(1.0));
        super::borders::fill_polygons(
            &[pill(track), native_controls::hole(inside)],
            ink(border),
            window,
        );
    }
    // AppKit `NSLevelIndicator`: the first and the last mark stand at the ends of the bar.
    if let Some(marks) = tick_marks::asked(values) {
        let mut pen = native_controls::Pen {
            window,
            opacity,
            unit: 1.0,
        };
        tick_marks::paint(track, 0.5, &marks, values, &mut pen);
    }
}

/// The share of the track the moving part of a bar without a value takes in Chrome.
const MOVING_PART: f32 = 0.2;

/// The outline of the pill `track` inside the columns of `part`: only the ends of the track
/// are round, the end of the value is straight.
pub(super) fn pill_part(track: Rect, part: Rect) -> Vec<gpui::Point<gpui::Pixels>> {
    let radius = f32::from(track.size.height.min(track.size.width)) * 0.5;
    let corner = super::radii::EllipticalRadius {
        horizontal: radius,
        vertical: radius,
        curve: None,
        beyond: (0.0, 0.0),
    };
    let radii = super::radii::EllipticalRadii {
        top_left: corner,
        top_right: corner,
        bottom_right: corner,
        bottom_left: corner,
    };
    let mut outline = super::radii::contour_points(track, radii);
    if part.right() < track.right() {
        let end = (part.top_right(), part.bottom_right());
        outline = super::line_pattern::cut(&outline, end);
    }
    if part.left() > track.left() {
        let start = (part.bottom_left(), part.origin);
        outline = super::line_pattern::cut(&outline, start);
    }
    outline
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_the_number_at_the_start_of_its_attribute() {
        // Regression: `value="0.6"` reached the painter as a string and drew no bar, and
        // `value="60%"` counted as absent. The values Chrome reads.
        for (text, value) in [
            ("0.6", Some(0.6)),
            (" 7 ", Some(7.0)),
            ("60%", Some(60.0)),
            ("100px", Some(100.0)),
            ("+0.6", Some(0.6)),
            (".6", Some(0.6)),
            ("6e-1", Some(0.6)),
            ("5.%", Some(5.0)),
            ("-.5x", Some(-0.5)),
            ("1e", Some(1.0)),
            ("1e+x", Some(1.0)),
            ("0x10", Some(0.0)),
            ("abc", None),
            ("", None),
            (".", None),
            ("-", None),
            ("Infinity", None),
            ("1e999", None),
            ("\u{a0}1", None),
        ] {
            assert_eq!(number(Some(&json!(text))), value, "{text:?}");
        }
        assert_eq!(number(Some(&json!(3))), Some(3.0));
        assert_eq!(number(Some(&json!(true))), None);
        assert_eq!(number(None), None);
    }

    fn element(tag: &str, attributes: &[(&str, Value)]) -> Value {
        let mut props = serde_json::Map::new();
        for (name, value) in attributes {
            props.insert((*name).into(), json!({"kind": "literal", "value": value}));
        }
        json!({"kind": "element", "tag": tag, "props": props})
    }

    #[test]
    fn the_moving_part_goes_from_the_start_of_the_bar_to_its_end() {
        let track = Bounds {
            origin: point(px(10.0), px(0.0)),
            size: size(px(100.0), px(8.0)),
        };
        let left = |offset, right_to_left| {
            let part = filled(track, MOVING_PART, right_to_left);
            f32::from(moved(part, track, offset, right_to_left).origin.x)
        };
        assert_eq!(
            [left(0.0, false), left(0.5, false), left(1.0, false)],
            [10.0, 50.0, 90.0]
        );
        assert_eq!([left(0.0, true), left(1.0, true)], [90.0, 10.0]);
    }

    #[test]
    fn progress_clamps_its_value_and_defaults_its_max() {
        let read = |attributes: &[(&str, Value)]| reading(&element("progress", attributes));
        assert_eq!(read(&[("value", json!("0.6"))]), Reading::Progress(0.6));
        assert_eq!(
            read(&[("value", json!(30)), ("max", json!("60px"))]),
            Reading::Progress(0.5)
        );
        assert_eq!(
            read(&[("value", json!(2)), ("max", json!(-1))]),
            Reading::Progress(1.0)
        );
        assert_eq!(read(&[("value", json!(-3))]), Reading::Progress(0.0));
        // An invalid value is zero; only a missing one is indeterminate.
        assert_eq!(read(&[("value", json!("abc"))]), Reading::Progress(0.0));
        assert_eq!(read(&[("max", json!(5))]), Reading::Indeterminate);
        assert_eq!(read(&[("value", Value::Null)]), Reading::Indeterminate);
    }

    #[test]
    fn a_meter_takes_the_color_of_its_region() {
        let read = |value: f64, low: f64, high: f64, optimum: f64| {
            Meter {
                value: Some(value),
                low: Some(low),
                high: Some(high),
                optimum: Some(optimum),
                ..Meter::default()
            }
            .reading()
            .1
        };
        // Regression: every meter was blue. Chrome: red, yellow, green.
        assert_eq!(read(0.2, 0.3, 0.8, 0.9), Region::Poor);
        assert_eq!(read(0.5, 0.3, 0.8, 0.9), Region::Fair);
        assert_eq!(read(0.9, 0.3, 0.8, 0.9), Region::Optimum);
        assert_eq!(read(0.9, 0.3, 0.8, 0.1), Region::Poor);
        assert_eq!(read(0.2, 0.3, 0.8, 0.1), Region::Optimum);
        // With the optimum in the middle nothing is poor.
        assert_eq!(read(0.2, 0.3, 0.8, 0.5), Region::Fair);
        assert_eq!(read(0.9, 0.3, 0.8, 0.5), Region::Fair);
        let plain = |value, min, max| Meter {
            value,
            min,
            max,
            ..Meter::default()
        };
        assert_eq!(
            plain(Some(15.0), Some(10.0), Some(20.0)).reading(),
            (0.5, Region::Optimum)
        );
        assert_eq!(plain(None, None, None).reading().0, 0.0);
        assert_eq!(plain(Some(1.0), Some(2.0), Some(1.0)).reading().0, 0.0);
    }

    #[test]
    fn only_box_styles_other_than_a_shadow_replace_the_native_bar() {
        let styled = |property: &str| {
            let mut node = element("progress", &[]);
            node["style"] = json!([{"property": property}]);
            native(&node, &Values::new())
        };
        // Regression: any of them removed the bar. Chrome keeps the native one next to a
        // shadow and draws the plain one for the others.
        assert!(styled("boxShadow") && styled("width"));
        assert!(!styled("background") && !styled("borderStyle") && !styled("borderRadius"));
        let mut values = Values::new();
        values.insert("appearance".into(), crate::RValue::Keyword("none".into()));
        assert!(!native(&element("meter", &[]), &values));
    }

    #[test]
    fn the_bar_starts_at_the_inline_start() {
        // Chrome, 60% of 200px: 0 to 120 from the left, 80 to 200 with dir=rtl.
        let area = Bounds::new(point(px(0.), px(0.)), size(px(200.), px(20.)));
        let ends = |part: Rect| {
            (
                f32::from(part.left()).round(),
                f32::from(part.right()).round(),
            )
        };
        assert_eq!(ends(filled(area, 0.6, false)), (0.0, 120.0));
        assert_eq!(ends(filled(area, 0.6, true)), (80.0, 200.0));
        // The pill is rows 5 to 15 of 20, and the value ends in a straight edge.
        let track = half_height(area);
        assert_eq!(
            (f32::from(track.top()), f32::from(track.bottom())),
            (5.0, 15.0)
        );
        let part = pill_part(track, filled(track, 0.6, true));
        let edge = part
            .iter()
            .filter(|p| (f32::from(p.x) - 80.0).abs() < 0.01)
            .count();
        assert_eq!(edge, 2);
        assert!(part.iter().all(|p| p.x >= px(79.99)));
        assert!(!part.contains(&point(px(200.0), px(5.0))));
    }
}
