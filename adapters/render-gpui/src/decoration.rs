//! Text decoration lines with their CSS Text Decoration 4 details.
//!
//! GPUI can draw only a plain underline and strikethrough with the glyphs of one run. This
//! module places every line itself, with its thickness, offset, pattern and own strikethrough
//! paint, and carries the lines of a box to the text of its descendants. Underlines and
//! overlines leave gaps where they would cross glyph ink (`crate::skip_ink`), and the lines
//! of a box stop short of its text start and end by `text-decoration-inset`.

use crate::pen::PathBuilder;
use crate::{
    LengthValue, RValue,
    skip_ink::{Skip, kept},
};
use gpui::{Bounds, Hsla, Pixels, Point, Window, point, px, size};
use std::{collections::BTreeMap, rc::Rc};

type Values = BTreeMap<String, RValue>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pattern {
    Solid,
    Double,
    Dotted,
    Dashed,
    Wavy,
}

impl Pattern {
    fn parse(keyword: &str) -> Option<Self> {
        Some(match keyword {
            "solid" => Self::Solid,
            "double" => Self::Double,
            "dotted" => Self::Dotted,
            "dashed" => Self::Dashed,
            "wavy" => Self::Wavy,
            _ => return None,
        })
    }
}

/// One decoration line below the top of its text line.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    top: f32,
    /// The middle of a stroke that is drawn in marks. It lies on a device pixel of the page,
    /// so where it is drawn depends on where the text is.
    middle: Option<f32>,
    /// Where the second stroke of a double line goes.
    second: f32,
    pattern: Pattern,
    /// `None` is the text color.
    color: Option<u32>,
    /// A strikethrough covers the glyphs. The other lines stay below them.
    over: bool,
    /// Spans along the line, from its own start, where it is interrupted around glyph ink.
    gaps: Vec<(f32, f32)>,
}

/// The first available font of a decorating box, in painted pixels. CSS Text Decoration 4
/// §2.2: a line keeps one position and thickness across all the text it decorates, so they
/// come from the box that has the line and not from the text below it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    pub size: f32,
    pub ascent: f32,
    /// How far the em box of the font reaches below the baseline.
    pub em_bottom: f32,
    /// How far below the baseline the font puts its underline, and how thick it is.
    pub underline: Option<(f32, f32)>,
}

/// Where the text of a decorating box starts and ends on the line of a fragment, from the
/// start of the fragment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub left: f32,
    pub right: f32,
    /// The line is the first one of the decorating box, so the start inset applies.
    pub first: bool,
    /// The line is the last one of the decorating box, so the end inset applies.
    pub last: bool,
}

/// The measurements that place decoration lines, in painted pixels. Heights count from the
/// top of the painted text line.
#[derive(Clone, Copy, Debug)]
pub struct TextFrame {
    pub face: Face,
    /// The baseline of the decorating box.
    pub baseline: f32,
    /// The top of the fragment's own content area.
    pub top: f32,
    pub width: f32,
    /// Layout width after projection into painted pixels.
    pub fragment_width: f32,
    /// Painted pixels in one model pixel.
    pub scale: f32,
    /// Device pixels in one painted pixel.
    pub device: f32,
    pub reach: Reach,
}

/// A box whose decoration lines cross the text of its descendants.
#[derive(Clone, Debug, PartialEq)]
pub struct DecoratingBox {
    pub id: String,
    pub values: Values,
}

/// The decoration lines that one box draws across a text fragment.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    lines: Vec<Line>,
    /// The baseline of the decorating box, from the top of the line.
    baseline: f32,
    /// The painted thickness of whole lines, in whole device pixels.
    thickness: f32,
    /// The thickness of a dotted, dashed or wavy stroke, which keeps its fraction.
    stroke: f32,
    /// How far the lines stay clear of glyph ink.
    clearance: f32,
    /// Where the lines start after the start inset, from the text start.
    left: f32,
    /// The drawn length of the lines.
    width: f32,
    device: f32,
    skip: Skip,
    /// The lines leave out the spaces between words (`NSUnderlineStyle.byWord`).
    words: bool,
}

/// The styles that describe a box's decoration lines.
const STYLES: &[&str] = &[
    "color",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "lineThroughColor",
    "lineThroughStyle",
    "textDecorationColor",
    "textDecorationInsetEnd",
    "textDecorationInsetStart",
    "textDecorationLine",
    "textDecorationSkipInk",
    "textDecorationSkipSpaces",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "writingDirection",
];

fn keyword<'a>(values: &'a Values, name: &str) -> Option<&'a str> {
    match values.get(name) {
        Some(RValue::Keyword(value)) => Some(value),
        _ => None,
    }
}

// CSS accepts a single automatic inset for the pair, never "auto 0px".
fn automatic_insets(values: &Values) -> bool {
    keyword(values, "textDecorationInsetStart") == Some("auto")
        && keyword(values, "textDecorationInsetEnd") == Some("auto")
}

fn color(values: &Values, name: &str) -> Option<u32> {
    match values.get(name) {
        Some(RValue::Color(value)) => Some(*value),
        _ => None,
    }
}

fn length(values: &Values, name: &str, frame: TextFrame) -> Option<f32> {
    match values.get(name) {
        Some(RValue::Length(LengthValue::Px(value))) => Some(value * frame.scale),
        Some(RValue::Length(LengthValue::Fraction(part))) => Some(part * frame.face.size),
        _ => None,
    }
}

/// The boxes whose lines cross the text inside a box, outermost first. CSS Text Decoration 3
/// §2: a decoration also crosses the text of descendants, but not of a box that is laid out
/// as one unit in its line, floats, or is positioned outside the flow.
pub fn propagate(
    outer: &[Rc<DecoratingBox>],
    id: &str,
    values: &Values,
    control: bool,
) -> Vec<Rc<DecoratingBox>> {
    let apart = control
        || keyword(values, "display").is_some_and(|display| {
            matches!(
                display,
                "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
            )
        })
        || matches!(keyword(values, "float"), Some(side) if side != "none")
        || matches!(keyword(values, "position"), Some("absolute" | "fixed"));
    let mut boxes = if apart { Vec::new() } else { outer.to_vec() };
    if keyword(values, "textDecorationLine").is_some_and(|line| line != "none") {
        let own = STYLES
            .iter()
            .filter_map(|name| values.get(*name).map(|v| ((*name).to_owned(), v.clone())))
            .collect();
        boxes.push(Rc::new(DecoratingBox {
            id: id.to_owned(),
            values: own,
        }));
    }
    boxes
}

/// Older documents stored these rules in a typed refinement. Never read unresolved CSS text.
pub fn font_thickness<'v>(
    property: &str,
    value: &'v serde_json::Value,
) -> Option<&'v serde_json::Value> {
    if property != "textDecorationThickness" || value["kind"] != "unresolved" {
        return None;
    }
    let known = value.get("refinement")?;
    let keyword = known.get("value")?.as_str()?;
    (known["kind"] == "keyword" && matches!(keyword, "auto" | "from-font")).then_some(known)
}

/// Whether this module draws the detail `property` with its value.
pub fn paints(values: &Values, property: &str) -> bool {
    match property {
        "textDecorationStyle" => keyword(values, property).and_then(Pattern::parse).is_some(),
        "lineThroughStyle" => keyword(values, property)
            .is_some_and(|style| style == "auto" || Pattern::parse(style).is_some()),
        "textDecorationThickness" => {
            matches!(values.get(property), Some(RValue::Length(_)))
                || matches!(keyword(values, property), Some("auto" | "from-font"))
        }
        "lineThroughColor" => true,
        "textUnderlineOffset" => {
            matches!(values.get(property), Some(RValue::Length(_)))
                || keyword(values, property) == Some("auto")
        }
        // The side only matters in vertical lines.
        "textUnderlinePosition" => keyword(values, property).is_some(),
        // Chrome has no value that skips only the spaces at the ends of a line.
        "textDecorationSkipSpaces" => {
            keyword(values, property).is_some_and(|spaces| matches!(spaces, "none" | "all"))
        }
        "textDecorationSkipInk" => keyword(values, property).and_then(Skip::parse).is_some(),
        "textDecorationInsetStart" | "textDecorationInsetEnd" => {
            matches!(
                values.get(property),
                Some(RValue::Length(
                    LengthValue::Px(_) | LengthValue::Fraction(_)
                ))
            ) || automatic_insets(values)
        }
        _ => false,
    }
}

/// The whole pixels from `start` to `end` and the pixels at the ends with the part of them
/// that is covered.
fn covered(start: f32, end: f32) -> Vec<(f32, f32, f32)> {
    let near = |value: f32| {
        let whole = value.round();
        if (value - whole).abs() < 0.02 {
            whole
        } else {
            value
        }
    };
    let (start, end) = (near(start), near(end));
    let (first, last) = (start.ceil(), end.floor());
    if first > last {
        return vec![(last, first, end - start)];
    }
    let mut parts = Vec::new();
    if first > start {
        parts.push((first - 1.0, first, first - start));
    }
    if last > first {
        parts.push((first, last, 1.0));
    }
    if end > last {
        parts.push((last, last + 1.0, end - last));
    }
    parts
}

/// The gap closest to `gap` with which a line ends in a whole dash, for a line with room
/// for two dashes.
fn fitted_gap(width: f32, dash: f32, gap: f32) -> f32 {
    let fewer = ((width + gap) / (dash + gap)).floor();
    let gap_for = |count: f32| (width - count * dash) / (count - 1.0);
    let tight = gap_for(fewer + 1.0);
    if fewer <= 1.0 {
        return tight.max(0.0);
    }
    let wide = gap_for(fewer);
    if tight <= 0.0 || (wide - gap).abs() < (tight - gap).abs() {
        wide
    } else {
        tight
    }
}

/// The top of a dashed or dotted stroke. Its middle lies on a whole device pixel of the page
/// or, for an odd thickness, on the middle of one.
fn broken_top(middle: f32, thickness: f32, device: f32) -> f32 {
    let half = ((thickness * device).round() / 2.0).floor();
    ((middle * device + 0.01).floor() - half) / device
}

/// A measured font with no preferred width uses auto (CSS Text Decoration 4 §2.4).
/// Without access to the metrics we cannot establish that absence.
fn preferred_width(values: &Values, face: Face) -> Option<f32> {
    if keyword(values, "textDecorationThickness") != Some("from-font") {
        return None;
    }
    let Some((_, width)) = face.underline else {
        crate::raster::report(
            "textDecorationThickness",
            "the first available font's metrics are unavailable, using auto",
        );
        return None;
    };
    (width > 0.0).then_some(width)
}

impl Lines {
    /// The lines of one text fragment, or `None` without a decoration. CSS leaves the
    /// automatic sizes open. These follow what Chrome draws.
    pub fn new(values: &Values, frame: TextFrame) -> Option<Self> {
        let words = keyword(values, "textDecorationLine")?;
        let has = |name: &str| words.split_whitespace().any(|word| word == name);
        let pattern = keyword(values, "textDecorationStyle")
            .and_then(Pattern::parse)
            .unwrap_or(Pattern::Solid);
        let base = color(values, "textDecorationColor").or_else(|| color(values, "color"));
        // Whole device pixels keep both edges of a line sharp.
        let device = frame.device.max(0.01);
        let snap = |value: f32| (value * device).round() / device;
        let face = frame.face;
        let auto = (face.size / 10.0).max(frame.scale);
        // A given thickness is rounded. An automatic one or the font's own keeps its
        // fraction for the place of the line and loses it where the line is drawn.
        let exact = match length(values, "textDecorationThickness", frame) {
            Some(given) => snap(given),
            None => preferred_width(values, face).unwrap_or(auto),
        }
        .max(1.0 / device);
        let thickness = (exact * device + 0.01).floor() / device;
        let offset = length(values, "textUnderlineOffset", frame);
        let second = thickness + 1.0 / device;
        let mut lines = Vec::new();
        let mut line = |over, top: f32, second, pattern, color| {
            let middle = match pattern {
                Pattern::Solid | Pattern::Double | Pattern::Wavy => None,
                Pattern::Dotted | Pattern::Dashed => Some(top + exact / 2.0),
            };
            let top = middle.map_or(top, |middle| broken_top(middle, exact, device));
            lines.push(Line {
                over,
                top,
                middle,
                second,
                pattern,
                color,
                gaps: Vec::new(),
            });
        };
        if has("underline") {
            let position = |wanted: &str| {
                keyword(values, "textUnderlinePosition")
                    .is_some_and(|position| position.split(' ').any(|word| word == wanted))
            };
            let below = if position("under") {
                // Under the em box, with half a device pixel to it.
                face.em_bottom + 0.5 / device + offset.unwrap_or(0.0)
            } else if let Some((below, _)) = face.underline.filter(|_| position("from-font")) {
                below + offset.unwrap_or(0.0)
            } else {
                // Half the thickness away from the baseline, in whole device pixels.
                offset.unwrap_or_else(|| (exact * device / 2.0 - 0.01).ceil() / device)
            };
            let top = frame.baseline + snap(below);
            line(false, top, second, pattern, base);
        }
        if has("overline") {
            let height = match pattern {
                Pattern::Wavy => exact,
                Pattern::Solid | Pattern::Double | Pattern::Dotted | Pattern::Dashed => thickness,
            };
            line(false, frame.top - height, -second, pattern, base);
        }
        if has("line-through") {
            let pattern = keyword(values, "lineThroughStyle")
                .and_then(Pattern::parse)
                .unwrap_or(pattern);
            let ink = match keyword(values, "lineThroughColor") {
                Some("currentcolor") => color(values, "color"),
                _ => color(values, "lineThroughColor").or(base),
            };
            // At two thirds of the ascent of the decorating box, from the top of the text.
            let top = frame.top + face.ascent * 2.0 / 3.0 - exact / 2.0;
            line(true, top, second, pattern, ink);
        }
        // CSS Text Decoration 4 §2.5: a positive inset shortens the line at the start or end
        // of its decorating box, a negative one lengthens it. Text between those ends keeps
        // its own part of what is left.
        let reach = frame.reach;
        // Percentages take the whole decorated span on this line before
        // either inset. Chrome's automatic inset is half the line weight,
        // limited to one through two CSS pixels, including fractional edges.
        let inset = |name: &str, applies: bool| {
            if !applies {
                return 0.0;
            }
            match values.get(name) {
                Some(RValue::Length(LengthValue::Px(value))) => value * frame.scale,
                Some(RValue::Length(LengthValue::Fraction(part))) => {
                    part * (reach.right - reach.left)
                }
                Some(RValue::Keyword(_)) if automatic_insets(values) => {
                    (exact / 2.0).clamp(frame.scale, 2.0 * frame.scale)
                }
                _ => 0.0,
            }
        };
        let start = inset("textDecorationInsetStart", reach.first);
        let end = inset("textDecorationInsetEnd", reach.last);
        let (before, after) = if keyword(values, "writingDirection") == Some("rtl") {
            (end, start)
        } else {
            (start, end)
        };
        let near = |a: f32, b: f32| (a - b).abs() < 0.05 * frame.scale;
        let left = if near(reach.left, 0.0) {
            before
        } else {
            (reach.left + before).max(0.0)
        };
        // Keep the projected fragment bound for an untrimmed line. The
        // decorating span can cover several fragments when an inset is set.
        let right = if before == 0.0 && after == 0.0 {
            if frame.width - frame.fragment_width > 0.05 {
                frame.fragment_width
            } else {
                frame.width
            }
        } else if near(reach.right, frame.width) {
            frame.width - after
        } else {
            (reach.right - after).min(frame.width)
        };
        let skip = keyword(values, "textDecorationSkipInk")
            .and_then(Skip::parse)
            .unwrap_or(Skip::Auto);
        (!lines.is_empty()).then_some(Self {
            lines,
            baseline: frame.baseline,
            thickness,
            stroke: exact,
            // Chrome stops growing the distance at 13 device pixels.
            clearance: exact.min(13.0 / device),
            left,
            width: (right - left).max(0.0),
            device,
            skip,
            words: keyword(values, "textDecorationSkipSpaces") == Some("all"),
        })
    }

    /// Interrupt the underlines and overlines where they would cross glyph ink. `ink`
    /// receives the top and bottom of a stroke below the line top, and returns the spans
    /// from the text start that it must skip.
    pub fn skip_ink(&mut self, ink: impl Fn(f32, f32, Skip, f32) -> Vec<(f32, f32)>) {
        if self.skip == Skip::None {
            return;
        }
        // The spec asks for a small distance on either side of the glyph outline.
        let clearance = self.clearance;
        for index in 0..self.lines.len() {
            if self.lines[index].over {
                continue;
            }
            // Chrome looks for ink where the stroke is drawn, in whole device pixels from the
            // baseline, and lets glyphs reach a little into it.
            let line = &self.lines[index];
            let (low, high) = self.extent(line);
            let below = ((line.top - self.baseline) * self.device).round() / self.device;
            let top = self.baseline + below;
            let slack = self.slack(line.pattern, high - low);
            let gaps = ink(top + low + slack, top + high - slack, self.skip, clearance);
            self.lines[index].gaps = gaps
                .into_iter()
                .map(|(start, end)| (start - self.left, end - self.left))
                .collect();
        }
    }

    /// Interrupt every line at the spaces of `text`, when it draws words only. `place` gives
    /// the distance of a byte of the text from the text start.
    pub fn skip_spaces(&mut self, text: &str, place: impl Fn(usize) -> f32) {
        if !self.words {
            return;
        }
        let spaces: Vec<_> = text
            .char_indices()
            .filter(|(_, ch)| ch.is_whitespace())
            .map(|(at, ch)| {
                let (start, end) = (place(at), place(at + ch.len_utf8()));
                (start.min(end) - self.left, start.max(end) - self.left)
            })
            .collect();
        for line in &mut self.lines {
            line.gaps.extend(spaces.iter().copied());
            line.gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
    }

    /// How far a glyph may reach into a stroke of this height without a gap: a quarter of
    /// it and at most half a device pixel. A broken line of an odd width lies on the middle
    /// of a pixel, and has none.
    fn slack(&self, pattern: Pattern, height: f32) -> f32 {
        let odd = (self.unit() * self.device).round() as i32 % 2 == 1;
        if odd && matches!(pattern, Pattern::Dotted | Pattern::Dashed) {
            0.0
        } else {
            (height / 4.0).min(0.5 / self.device)
        }
    }

    /// The top and bottom of the painted stroke, from the top of the line.
    fn extent(&self, line: &Line) -> (f32, f32) {
        let thickness = self.thickness;
        match line.pattern {
            Pattern::Solid => (0.0, thickness),
            Pattern::Dotted | Pattern::Dashed => (0.0, self.unit()),
            Pattern::Double => (
                line.second.min(0.0),
                (line.second + thickness).max(thickness),
            ),
            Pattern::Wavy => {
                // The curve swings at most 0.29 control point distances from its middle.
                let reach = self.wave().1 * 0.29 + self.stroke / 2.0;
                let middle = self.wave_middle(line);
                // The whole device pixels around the curve.
                (
                    ((middle - reach) * self.device).floor() / self.device,
                    ((middle + reach) * self.device).ceil() / self.device,
                )
            }
        }
    }

    /// The top of a stroke of a text drawn at `y`, `drift` over its own place, on a whole
    /// device pixel.
    fn device_top(&self, y: f32, drift: f32, line: &Line) -> f32 {
        match line.middle {
            Some(middle) => broken_top(y + drift + middle, self.stroke, self.device),
            None => ((y + line.top) * self.device).round() / self.device,
        }
    }

    /// Paint the lines that go below the glyphs (`over` false) or above them. The text was put
    /// `drift` over its own place, on a device row. Only strokes in marks do not follow it.
    pub fn paint(
        &self,
        (origin, drift): (Point<Pixels>, f32),
        over: bool,
        ink: &impl Fn(Option<u32>) -> Hsla,
        window: &mut Window,
    ) {
        let origin = origin + point(px(self.left), px(0.0));
        // The ends beside glyph ink are sharp, like the long edges of a line.
        let sharp = |along: f32| {
            let start = f32::from(origin.x);
            ((start + along) * self.device).round() / self.device - start
        };
        for line in self.lines.iter().filter(|line| line.over == over) {
            let color = ink(line.color);
            let top = self.device_top(origin.y.into(), drift, line);
            let at = |top: f32| point(origin.x, px(top));
            let gaps: Vec<_> = line
                .gaps
                .iter()
                .map(|&(start, end)| (sharp(start), sharp(end)))
                .collect();
            let spans = kept(0.0, self.width, &gaps);
            match line.pattern {
                Pattern::Solid => self.solid(at(top), &spans, color, window),
                Pattern::Double => {
                    self.solid(at(top), &spans, color, window);
                    self.solid(at(top + line.second), &spans, color, window);
                }
                Pattern::Dotted | Pattern::Dashed | Pattern::Wavy => {
                    // A wave is a whole number of periods long. Cut it where the text ends,
                    // and where it skips glyph ink.
                    let reach = px(self.wave().1 + self.stroke * 3.0);
                    for &(start, end) in &spans {
                        let bounds = Bounds {
                            origin: at(top) + point(px(start), -reach),
                            size: size(px(end - start), reach * 2.0),
                        };
                        crate::transform::with_mask(window, bounds, &mut |window| {
                            if let Some(path) =
                                crate::transform::path(self.path(at(top), line), bounds)
                            {
                                crate::pen::path(window, path, color);
                            }
                        });
                    }
                }
            }
        }
    }

    /// A pixel that a line ends in gets the part of its color that the line covers.
    fn solid(&self, origin: Point<Pixels>, spans: &[(f32, f32)], color: Hsla, window: &mut Window) {
        let left = f32::from(origin.x) * self.device;
        for &(start, end) in spans {
            for (from, to, part) in covered(left + start * self.device, left + end * self.device) {
                let bounds = Bounds {
                    origin: point(px(from / self.device), origin.y),
                    size: size(px((to - from) / self.device), px(self.thickness)),
                };
                let color = color.opacity(part);
                crate::transform::fill_rect(window, bounds, gpui::Corners::default(), color);
            }
        }
    }

    /// The thickness that sizes and places the dashes of a line: whole device pixels.
    fn unit(&self) -> f32 {
        (self.stroke * self.device).round().max(1.0) / self.device
    }

    /// Where a dotted or dashed line starts and ends when its box is `from` away: both ends
    /// move back to whole device pixels.
    fn whole_ends(&self, from: f32) -> (f32, f32) {
        let whole = |value: f32| (value * self.device + 0.01).floor() / self.device;
        (whole(from), whole(from + self.width))
    }

    /// The dash and gap of a broken line, and whether its marks are round. No specification
    /// gives them. Chrome draws dots up to 3 device pixels thick as squares with even gaps,
    /// and fits the gaps of dashes and round dots to the length of the line.
    fn dashes(&self, pattern: Pattern, width: f32) -> (f32, f32, bool) {
        let thickness = self.unit();
        let dotted = pattern == Pattern::Dotted;
        let device = thickness * self.device;
        if dotted && device > 3.01 {
            let gap = if width < thickness * 2.0 {
                width.max(thickness)
            } else {
                fitted_gap(width, thickness, thickness)
            };
            return (thickness, gap, true);
        }
        let (dash, gap) = match (dotted, device > 2.99) {
            (true, _) => (thickness, thickness),
            (false, true) => (thickness * 2.0, thickness),
            (false, false) => (thickness * 3.0, thickness * 2.0),
        };
        let two = dash * 2.0 + gap;
        if width <= dash * 2.0 {
            // No room for a gap between two dashes.
            (width.max(dash), gap, false)
        } else if width <= two {
            (dash * width / two, gap * width / two, false)
        } else if dotted {
            (dash, gap, false)
        } else {
            (dash, fitted_gap(width, dash, gap), false)
        }
    }

    /// Half the length of a wave and its control point distance.
    fn wave(&self) -> (f32, f32) {
        let thickness = self.stroke * self.device;
        let step = (2.0 * thickness + 0.5).round() + 0.5;
        let swing = (3.0 * thickness + 0.5).round() + 0.5;
        (step / self.device, swing / self.device)
    }

    /// How far the middle of a wave is below the top of the line. A wave keeps clear of the
    /// text as the second stroke of a double line does, but a strike stays in place.
    fn wave_middle(&self, line: &Line) -> f32 {
        let half = 0.5 / self.device;
        if line.over { half } else { line.second + half }
    }

    fn path(&self, origin: Point<Pixels>, line: &Line) -> PathBuilder {
        let mut path = PathBuilder::stroke(px(self.stroke));
        let middle = origin.y + px(self.unit() / 2.0);
        match line.pattern {
            Pattern::Wavy => {
                let (step, swing) = self.wave();
                let (step, swing) = (px(step), px(swing));
                let middle = origin.y + px(self.wave_middle(line));
                let end = origin.x + px(self.width);
                // One wave more at the start, so that its slanted end stays out of sight.
                let mut x = origin.x - step * 2.0;
                path.move_to(point(x, middle));
                while x < end {
                    let next = x + step * 2.0;
                    path.cubic_bezier_to(
                        point(next, middle),
                        point(x + step, middle + swing),
                        point(x + step, middle - swing),
                    );
                    x = next;
                }
            }
            Pattern::Dotted | Pattern::Dashed | Pattern::Solid | Pattern::Double => {
                let (start, end) = self.whole_ends(origin.x.into());
                let (mut start, end) = (px(start), px(end));
                let (dash, gap, round) = self.dashes(line.pattern, (end - start).into());
                if round {
                    // A dash without a length and with round ends is a dot.
                    if let gpui::PathStyle::Stroke(options) = &mut path.style {
                        options.line_cap = gpui::LineCap::Round;
                    }
                    path = path.dash_array(&[px(0.01), px(dash + gap - 0.01)]);
                    start += px(dash / 2.0);
                } else {
                    path = path.dash_array(&[px(dash), px(gap)]);
                }
                path.move_to(point(start, middle));
                path.line_to(point(end, middle));
            }
        }
        path
    }

    /// The device pixel rectangles (left, top, width, height) of the lines, for a mask.
    pub fn marks(&self) -> Vec<(i32, i32, i32, i32)> {
        let device = |value: f32| (value * self.device).round() as i32;
        let left = device(self.left);
        let mut marks = Vec::new();
        for line in &self.lines {
            let gaps: Vec<_> = line
                .gaps
                .iter()
                .map(|&(start, end)| (device(start), device(end)))
                .collect();
            for (x, top, width, height) in self.line_marks(line) {
                let mut from = x;
                let end = x + width;
                for &(gap_start, gap_end) in &gaps {
                    if gap_end <= from || gap_start >= end {
                        continue;
                    }
                    if gap_start > from {
                        marks.push((left + from, top, gap_start - from, height));
                    }
                    from = from.max(gap_end);
                }
                if from < end {
                    marks.push((left + from, top, end - from, height));
                }
            }
        }
        marks
    }

    /// The device pixel rectangles of one line, from the start of the lines, without gaps.
    fn line_marks(&self, line: &Line) -> Vec<(i32, i32, i32, i32)> {
        let device = |value: f32| (value * self.device).round() as i32;
        let width = device(self.width);
        let thickness = match line.pattern {
            Pattern::Solid | Pattern::Double => device(self.thickness).max(1),
            Pattern::Dotted | Pattern::Dashed | Pattern::Wavy => device(self.unit()),
        };
        let mut marks = Vec::new();
        {
            let top = device(line.top);
            match line.pattern {
                Pattern::Solid => marks.push((0, top, width, thickness)),
                Pattern::Double => {
                    marks.push((0, top, width, thickness));
                    marks.push((0, top + device(line.second), width, thickness));
                }
                Pattern::Dashed | Pattern::Dotted => {
                    let (dash, gap, round) = self.dashes(line.pattern, self.whole_ends(0.0).1);
                    let mut start = 0.0;
                    while start < self.width {
                        let left = device(start);
                        let length = device(dash).min(width - left);
                        for row in 0..thickness {
                            // A round mark is narrower near its top and bottom.
                            let radius = thickness as f32 / 2.0;
                            let away = (row as f32 + 0.5 - radius) / radius;
                            let inset = if round {
                                (radius * (1.0 - (1.0 - away * away).sqrt())).round() as i32
                            } else {
                                0
                            };
                            marks.push((left + inset, top + row, length - inset * 2, 1));
                        }
                        start += dash + gap;
                    }
                }
                Pattern::Wavy => {
                    let (step, swing) = self.wave();
                    let drop = self.wave_middle(line) - self.unit() / 2.0;
                    for left in 0..width {
                        let at = (left as f32 + 0.5) / self.device / (step * 2.0);
                        let y = drop + swing * wave_height(at.fract());
                        marks.push((left, top + device(y), 1, thickness));
                    }
                }
            }
        }
        marks.retain(|(_, _, width, _)| *width > 0);
        marks
    }
}

/// The height of one wave at a fraction of its length, in control point distances.
fn wave_height(at: f32) -> f32 {
    // Both control points sit in the middle, so solve x(t) = 1.5t - 1.5t² + t³ for t.
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..12 {
        let t = (low + high) / 2.0;
        if 1.5 * t - 1.5 * t * t + t * t * t < at {
            low = t;
        } else {
            high = t;
        }
    }
    3.0 * low * (1.0 - low) * (1.0 - 2.0 * low)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arial at 16px, whose em box and underline come from its own font tables.
    const FACE: Face = Face {
        size: 16.0,
        ascent: 14.0,
        em_bottom: 3.588,
        underline: Some((1.695, 1.172)),
    };

    const FRAME: TextFrame = TextFrame {
        face: FACE,
        baseline: 14.0,
        top: 0.0,
        width: 50.0,
        fragment_width: 50.0,
        scale: 1.0,
        device: 2.0,
        reach: Reach {
            left: 0.0,
            right: 50.0,
            first: true,
            last: true,
        },
    };

    fn values(styles: &[(&str, RValue)]) -> Values {
        styles
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect()
    }

    fn lines(styles: &[(&str, RValue)]) -> Option<Lines> {
        Lines::new(&values(styles), FRAME)
    }

    fn word(value: &str) -> RValue {
        RValue::Keyword(value.to_owned())
    }

    fn pixels(value: f32) -> RValue {
        RValue::Length(LengthValue::Px(value))
    }

    #[test]
    fn underline_stops_at_the_projected_fragment_end() {
        let style = values(&[("textDecorationLine", word("underline"))]);
        for scale in [1.0, 2.0] {
            let fragment_width = 50.0 * scale;
            let draw = |width| {
                Lines::new(
                    &style,
                    TextFrame {
                        width,
                        fragment_width,
                        scale,
                        ..FRAME
                    },
                )
                .unwrap()
            };
            let line = draw(fragment_width + 1.0);
            assert_eq!(line.marks()[0].2, (fragment_width * FRAME.device) as i32);
            assert_eq!(draw(fragment_width + 0.06).width, fragment_width);
            assert_eq!(draw(fragment_width + 0.04).width, fragment_width + 0.04);
            assert_eq!(draw(fragment_width - 1.0).width, fragment_width - 1.0);
        }
    }

    #[test]
    fn automatic_lines_follow_the_font_size() {
        // A detail without a line draws nothing.
        assert_eq!(lines(&[("textDecorationStyle", word("wavy"))]), None);
        assert_eq!(lines(&[("textDecorationLine", word("none"))]), None);
        let drawn = lines(&[("textDecorationLine", word("underline overline"))]).unwrap();
        assert_eq!(drawn.thickness, 1.5);
        assert_eq!(drawn.lines[0].top, 15.0);
        assert_eq!(drawn.lines[1].top, -1.5);
    }

    #[test]
    fn automatic_lines_are_where_chrome_draws_them() {
        // Chrome at one device pixel per CSS pixel, Arial: size, rounded ascent, then the top
        // from the baseline and the thickness of the underline, the overline and the strike.
        for (size, ascent, under, over, strike) in [
            (10.0, 9.0, (1.0, 1.0), -10.0, -3.0),
            (16.0, 14.0, (1.0, 1.0), -15.0, -5.0),
            (20.0, 18.0, (1.0, 2.0), -20.0, -7.0),
            (24.0, 22.0, (2.0, 2.0), -24.0, -9.0),
            (29.0, 26.0, (2.0, 2.0), -28.0, -10.0),
            (48.0, 43.0, (3.0, 4.0), -47.0, -17.0),
            (64.0, 58.0, (4.0, 6.0), -64.0, -23.0),
        ] {
            let mut frame = FRAME;
            frame.device = 1.0;
            frame.baseline = ascent;
            frame.face = Face {
                size,
                ascent,
                ..FACE
            };
            let styles = values(&[(
                "textDecorationLine",
                word("underline overline line-through"),
            )]);
            let drawn = Lines::new(&styles, frame).unwrap();
            // Painting rounds the top, a half up.
            let tops: Vec<_> = drawn
                .lines
                .iter()
                .map(|line| (line.top - ascent + 100.5).floor() - 100.0)
                .collect();
            assert_eq!(tops, [under.0, over, strike], "{size}");
            assert_eq!(drawn.thickness, under.1, "{size}");
        }
    }

    #[test]
    fn from_font_distinguishes_unavailable_metrics_from_no_preferred_width() {
        let measure = |rule, underline| {
            let mut frame = FRAME;
            frame.face.size = 48.0;
            frame.face.underline = underline;
            let styles = values(&[
                ("textDecorationLine", word("underline")),
                ("textDecorationThickness", word(rule)),
            ]);
            crate::raster::collect(|| Lines::new(&styles, frame).expect("underline").thickness)
        };
        let (auto, reports) = measure("auto", None);
        assert!(reports.is_empty());
        for width in [0.0, -1.0] {
            assert_eq!(measure("from-font", Some((1.0, width))), (auto, vec![]));
        }
        let (fallback, missing) = measure("from-font", None);
        assert_eq!(fallback, auto);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].0, "textDecorationThickness");
        assert_eq!(measure("from-font", Some((1.0, 2.5))), (2.5, vec![]));
    }

    #[test]
    fn lines_from_the_font_and_under_the_em_box_match_chrome() {
        // Arial's em box ends at 0.22425em and its underline is at 0.10596em, 0.07324em thick.
        let top = |size: f32, position: &str, offset: f32| {
            let mut frame = FRAME;
            frame.device = 1.0;
            frame.baseline = 0.0;
            frame.face = Face {
                size,
                ascent: 0.0,
                em_bottom: 0.22425 * size,
                underline: Some((0.10596 * size, 0.07324 * size)),
            };
            let styles = values(&[
                ("textDecorationLine", word("underline")),
                ("textUnderlinePosition", word(position)),
                ("textDecorationThickness", word("from-font")),
                ("textUnderlineOffset", pixels(offset)),
            ]);
            let drawn = Lines::new(&styles, frame).unwrap();
            ((drawn.lines[0].top + 0.5).floor(), drawn.thickness)
        };
        for (size, under, font, thickness) in [
            (10.0, 3.0, 1.0, 1.0),
            (16.0, 4.0, 2.0, 1.0),
            (20.0, 5.0, 2.0, 1.0),
            (29.0, 7.0, 3.0, 2.0),
            (48.0, 11.0, 5.0, 3.0),
            (64.0, 15.0, 7.0, 4.0),
        ] {
            assert_eq!(top(size, "under", 0.0), (under, thickness), "{size}");
            assert_eq!(top(size, "from-font", 0.0), (font, thickness), "{size}");
        }
        assert_eq!(top(16.0, "under", 2.5).0, 7.0);
        assert_eq!(top(20.0, "under", 2.5).0, 7.0);
        assert_eq!(top(29.0, "under", 2.5).0, 10.0);
    }

    #[test]
    fn a_line_stays_in_place_across_text_of_another_size() {
        // Chrome: `<u style="font-size:20px">aaaa<span style="font-size:40px">` keeps the
        // underline of the 20px box under the larger text, puts the overline over that text,
        // and the strike at the height it has in the 20px box, from the top of that text.
        let mut frame = FRAME;
        frame.device = 1.0;
        frame.baseline = 64.0;
        frame.top = 28.0;
        frame.face = Face {
            size: 20.0,
            ascent: 18.0,
            ..FACE
        };
        let styles = values(&[(
            "textDecorationLine",
            word("underline overline line-through"),
        )]);
        let drawn = Lines::new(&styles, frame).unwrap();
        let tops: Vec<_> = drawn.lines.iter().map(|line| line.top).collect();
        assert_eq!(tops, [65.0, 26.0, 39.0]);
    }

    #[test]
    fn offsets_count_from_the_baseline_or_below_the_text() {
        let offset = ("textUnderlineOffset", pixels(3.0));
        let line = ("textDecorationLine", word("underline"));
        let drawn = lines(&[line.clone(), offset.clone()]).unwrap();
        assert_eq!(drawn.lines[0].top, 17.0);
        let under = ("textUnderlinePosition", word("under"));
        let drawn = lines(&[line, offset, under]).unwrap();
        // The em box ends 3.588 below the baseline, and the line is on whole device pixels.
        assert_eq!(drawn.lines[0].top, 21.0);
    }

    #[test]
    fn thickness_uses_the_font_size_and_keeps_the_strike_centered() {
        let part = RValue::Length(LengthValue::Fraction(0.25));
        let drawn = lines(&[
            ("textDecorationLine", word("line-through")),
            ("textDecorationThickness", part),
        ])
        .unwrap();
        assert_eq!(drawn.thickness, 4.0);
        assert_eq!(drawn.lines[0].top, 14.0 * 2.0 / 3.0 - 2.0);
    }

    #[test]
    fn a_strike_can_have_its_own_pattern_and_color() {
        let drawn = lines(&[
            ("color", RValue::Color(0x000000ff)),
            ("textDecorationLine", word("underline line-through")),
            ("lineThroughStyle", word("double")),
            ("lineThroughColor", RValue::Color(0xff0000ff)),
        ])
        .unwrap();
        assert_eq!(drawn.lines[0].pattern, Pattern::Solid);
        assert_eq!(drawn.lines[0].color, Some(0x000000ff));
        assert_eq!(drawn.lines[1].pattern, Pattern::Double);
        assert_eq!(drawn.lines[1].color, Some(0xff0000ff));
    }

    #[test]
    fn a_line_can_leave_out_the_spaces_between_words() {
        let gaps = |spaces: &str| {
            let mut drawn = lines(&[
                ("textDecorationLine", word("underline line-through")),
                ("textDecorationSkipSpaces", word(spaces)),
            ])
            .unwrap();
            drawn.skip_spaces("ab c", |at| at as f32 * 10.0);
            drawn
                .lines
                .iter()
                .map(|line| line.gaps.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(gaps("all"), [[(20.0, 30.0)], [(20.0, 30.0)]]);
        assert_eq!(gaps("none"), [[], []]);
    }

    /// Chrome 161 at one device pixel per CSS pixel: the first row of the marks under a text
    /// whose top is at a part of a pixel. Each row is the font size, the baseline under that
    /// top, the offset and the rows for four parts.
    #[test]
    fn marks_lie_on_the_device_pixels_of_the_page() {
        for (size, baseline, offset, rows) in [
            (16.0, 27.0, 4.0, [30.0, 31.0, 31.0, 31.0]),
            (16.0, 27.0, 3.0, [29.0, 30.0, 30.0, 30.0]),
            (16.0, 27.0, 4.6, [31.0, 32.0, 32.0, 32.0]),
            (20.0, 29.0, 4.0, [33.0, 33.0, 33.0, 33.0]),
            (13.0, 26.0, 4.0, [30.0, 30.0, 31.0, 31.0]),
        ] {
            let frame = TextFrame {
                face: Face { size, ..FACE },
                baseline,
                device: 1.0,
                ..FRAME
            };
            for style in ["dashed", "dotted"] {
                let values = values(&[
                    ("textDecorationLine", word("underline")),
                    ("textDecorationStyle", word(style)),
                    ("textUnderlineOffset", pixels(offset)),
                ]);
                let drawn = Lines::new(&values, frame).expect("a line");
                let top = |part: f32| {
                    drawn.device_top(part.round(), part - part.round(), &drawn.lines[0])
                };
                assert_eq!(
                    [0.0, 0.3, 0.5, 0.7].map(top),
                    rows,
                    "{style} {size} {offset}"
                );
            }
        }
    }

    #[test]
    fn dashes_and_waves_match_measured_lines() {
        let drawn = |style: &str, thickness: f32| {
            let mut frame = FRAME;
            frame.width = 99.96;
            frame.fragment_width = frame.width;
            let styles = [
                ("textDecorationLine", word("underline")),
                ("textDecorationStyle", word(style)),
                ("textDecorationThickness", pixels(thickness)),
            ];
            Lines::new(&values(&styles), frame).unwrap()
        };
        // At two device pixels per pixel the line is 99.5 long. Chrome repeats these marks
        // every 20.875, 15.25, 5.08 and 2 pixels.
        for (style, thickness, dash, period, round) in [
            ("dashed", 8.0, 16.0, 20.875, false),
            ("dotted", 8.0, 8.0, 15.25, true),
            ("dashed", 1.0, 3.0, 5.079, false),
            ("dotted", 1.0, 1.0, 2.0, false),
        ] {
            let lines = drawn(style, thickness);
            let (length, gap, dots) = lines.dashes(lines.lines[0].pattern, lines.whole_ends(0.0).1);
            assert_eq!((length, dots), (dash, round), "{style} {thickness}");
            assert!(
                (length + gap - period).abs() < 0.005,
                "{style} {thickness}: {gap}"
            );
        }
        // One device pixel per pixel: how long the dashes are, how far apart and which are
        // round. A line without room for a gap is one dash, and one without room for a
        // whole second dash shrinks both.
        for (style, thickness, width, dash, gap, round) in [
            ("dotted", 2.0, 40.0, 2.0, 2.0, false),
            ("dotted", 2.0, 42.5, 2.0, 2.0, false),
            ("dotted", 3.0, 40.0, 3.0, 3.0, false),
            ("dotted", 3.0, 7.0, 7.0 / 3.0, 7.0 / 3.0, false),
            ("dotted", 4.0, 7.0, 4.0, 7.0, true),
            ("dotted", 4.0, 9.0, 4.0, 1.0, true),
            ("dotted", 4.0, 14.0, 4.0, 6.0, true),
            ("dotted", 4.0, 40.0, 4.0, 3.2, true),
            ("dashed", 1.0, 7.0, 2.625, 1.75, false),
            ("dashed", 1.0, 41.0, 3.0, 1.75, false),
            ("dashed", 2.0, 10.0, 10.0, 4.0, false),
            ("dashed", 2.0, 14.0, 5.25, 3.5, false),
            ("dashed", 2.0, 20.0, 6.0, 1.0, false),
            ("dashed", 3.0, 40.0, 6.0, 2.5, false),
            ("dashed", 4.0, 45.0, 8.0, 4.333, false),
        ] {
            let mut frame = FRAME;
            frame.device = 1.0;
            frame.width = width;
            frame.fragment_width = width;
            let styles = [
                ("textDecorationLine", word("underline")),
                ("textDecorationStyle", word(style)),
                ("textDecorationThickness", pixels(thickness)),
            ];
            let lines = Lines::new(&values(&styles), frame).unwrap();
            let (length, space, dots) =
                lines.dashes(lines.lines[0].pattern, lines.whole_ends(0.0).1);
            assert!(
                (length - dash).abs() < 0.001 && (space - gap).abs() < 0.001 && dots == round,
                "{style} {thickness} {width}: {length} {space} {dots}"
            );
        }
        // Chrome repeats a wave every 5.5 and 33.5 pixels.
        assert_eq!(drawn("wavy", 1.0).wave().0 * 2.0, 5.5);
        assert_eq!(drawn("wavy", 8.0).wave().0 * 2.0, 33.5);
        assert_eq!(drawn("double", 8.0).lines[0].second, 8.5);
        // Its middle is 1.75 below the middle of a straight 2px line, and 0.75 above it
        // for a strike.
        let mut wavy = drawn("wavy", 2.0);
        assert_eq!(wavy.wave_middle(&wavy.lines[0]) - 1.0, 1.75);
        wavy.lines[0].over = true;
        assert_eq!(wavy.wave_middle(&wavy.lines[0]) - 1.0, -0.75);
    }

    #[test]
    fn marks_cover_the_same_pixels_as_the_painted_lines() {
        let drawn = lines(&[
            ("textDecorationLine", word("underline")),
            ("textDecorationStyle", word("double")),
            ("textDecorationThickness", pixels(2.0)),
        ])
        .unwrap();
        assert_eq!(drawn.marks(), [(0, 30, 100, 4), (0, 35, 100, 4)]);
        let wave = lines(&[
            ("textDecorationLine", word("underline")),
            ("textDecorationStyle", word("wavy")),
        ])
        .unwrap();
        let tops = wave.marks().iter().map(|mark| mark.1).collect::<Vec<_>>();
        assert_eq!(tops.len(), 100);
        assert!(tops.iter().max() > tops.iter().min());
    }

    #[test]
    fn decoration_inset_percentages_use_the_untrimmed_decorating_span() {
        let fraction = |value| RValue::Length(LengthValue::Fraction(value));
        let styles = values(&[
            ("textDecorationLine", word("underline")),
            ("textDecorationInsetStart", fraction(0.25)),
            ("textDecorationInsetEnd", fraction(-0.125)),
        ]);
        assert!(paints(&styles, "textDecorationInsetStart"));
        let mut frame = FRAME;
        frame.width = 40.0;
        frame.reach.right = 80.0;
        let first = Lines::new(&styles, frame).expect("first fragment");
        assert_eq!((first.left, first.width), (20.0, 20.0));
        frame.reach.left = -40.0;
        frame.reach.right = 40.0;
        let second = Lines::new(&styles, frame).expect("second fragment");
        assert_eq!((second.left, second.width), (0.0, 50.0));
    }

    #[test]
    fn decoration_inset_auto_tracks_thickness_with_two_bounds() {
        for (weight, inset) in [(1.0, 1.0), (3.0, 1.5), (4.0, 2.0), (8.0, 2.0)] {
            let styles = values(&[
                ("textDecorationLine", word("overline")),
                ("textDecorationInsetStart", word("auto")),
                ("textDecorationInsetEnd", word("auto")),
                ("textDecorationThickness", pixels(weight)),
            ]);
            assert!(paints(&styles, "textDecorationInsetEnd"));
            let line = Lines::new(&styles, FRAME).expect("automatic inset");
            assert_eq!((line.left, line.width), (inset, 50.0 - 2.0 * inset));
        }
    }

    #[test]
    fn insets_shorten_the_lines_only_at_the_box_edges() {
        let styles = [
            ("textDecorationLine", word("underline")),
            ("textDecorationInsetStart", pixels(5.0)),
            ("textDecorationInsetEnd", pixels(-2.0)),
            ("textDecorationThickness", pixels(1.0)),
        ];
        let drawn = lines(&styles).unwrap();
        assert_eq!((drawn.left, drawn.width), (5.0, 47.0));
        assert_eq!(drawn.marks(), [(10, 29, 94, 2)]);
        // A line in the middle of its box keeps its full length.
        let mut frame = FRAME;
        frame.reach.first = false;
        frame.reach.last = false;
        let middle = Lines::new(&values(&styles), frame).unwrap();
        assert_eq!((middle.left, middle.width), (0.0, 50.0));
        // Chrome: `text-decoration-inset: 30px 10px`, Arial 40px. The line of
        // `<u>a<b>bbb</b></u>` runs from 30 to 85, though the first text ends at 22.25.
        let nested = |left: f32, right: f32| {
            let mut frame = FRAME;
            frame.width = right - left;
            frame.reach = Reach {
                left: -left,
                right: 95.0 - left,
                first: true,
                last: true,
            };
            let styles = values(&[
                ("textDecorationLine", word("underline")),
                ("textDecorationInsetStart", pixels(30.0)),
                ("textDecorationInsetEnd", pixels(10.0)),
            ]);
            let drawn = Lines::new(&styles, frame).unwrap();
            (left + drawn.left, drawn.width)
        };
        assert_eq!(nested(0.0, 22.25), (30.0, 0.0));
        assert_eq!(nested(22.25, 95.0), (30.0, 55.0));
        // In a right-to-left box the start is on the right: `שלום אב` from 165 to 300 has its
        // line from 175 to 270.
        let mut frame = FRAME;
        frame.width = 135.0;
        frame.reach.right = 135.0;
        let styles = values(&[
            ("textDecorationLine", word("underline")),
            ("writingDirection", word("rtl")),
            ("textDecorationInsetStart", pixels(30.0)),
            ("textDecorationInsetEnd", pixels(10.0)),
        ]);
        let drawn = Lines::new(&styles, frame).unwrap();
        assert_eq!((drawn.left, drawn.width), (10.0, 95.0));
        // A solitary `auto` has no CSS counterpart. Only the pair is supported.
        let auto = values(&[("textDecorationInsetStart", word("auto"))]);
        assert!(!paints(&auto, "textDecorationInsetStart"));
        assert!(paints(&styles, "textDecorationInsetStart"));
    }

    #[test]
    fn skipped_ink_cuts_underlines_but_never_a_strike() {
        let mut drawn = lines(&[
            ("textDecorationLine", word("underline line-through")),
            ("textDecorationThickness", pixels(1.0)),
        ])
        .unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        drawn.skip_ink(|top, bottom, skip, clearance| {
            asked.borrow_mut().push((top, bottom, skip, clearance));
            vec![(10.0, 14.0)]
        });
        // At 32 device pixels Chrome skips by the thickness, and by at most 13 of them.
        let thick = lines(&[
            ("textDecorationLine", word("underline")),
            ("textDecorationThickness", pixels(20.0)),
        ])
        .unwrap();
        assert_eq!(thick.clearance, 6.5);
        // One band for the underline, from its top to its thickness less what glyphs may
        // reach into it.
        assert_eq!(*asked.borrow(), [(14.75, 15.25, Skip::Auto, 1.0)]);
        assert_eq!(drawn.lines[0].gaps, [(10.0, 14.0)]);
        assert!(drawn.lines[1].gaps.is_empty());
        let underline: Vec<_> = drawn.marks().into_iter().filter(|m| m.1 == 29).collect();
        assert_eq!(underline, [(0, 29, 20, 2), (28, 29, 72, 2)]);
        let mut none = lines(&[
            ("textDecorationLine", word("underline")),
            ("textDecorationSkipInk", word("none")),
        ])
        .unwrap();
        none.skip_ink(|_, _, _, _| panic!("skip-ink: none reads no glyphs"));
    }

    #[test]
    fn a_line_covers_a_part_of_the_pixels_it_ends_in() {
        assert_eq!(covered(1.0, 4.0), [(1.0, 4.0, 1.0)]);
        assert_eq!(
            covered(0.75, 4.5),
            [(0.0, 1.0, 0.25), (1.0, 4.0, 1.0), (4.0, 5.0, 0.5)]
        );
        assert_eq!(covered(2.25, 2.75), [(2.0, 3.0, 0.5)]);
    }

    #[test]
    fn broken_lines_and_skipped_ink_follow_chrome() {
        // Chrome at one device pixel per CSS pixel, Arial: size, rounded ascent, then the top
        // from the baseline of the dashes of an underline, an overline and a strike, and the
        // band searched for ink.
        for (size, ascent, tops, unit, band) in [
            (13.0, 12.0, [1.0, -13.0, -4.0], 1.0, (1.0, 2.0)),
            (16.0, 14.0, [0.0, -16.0, -6.0], 2.0, (0.5, 1.5)),
            (24.0, 22.0, [2.0, -24.0, -9.0], 2.0, (2.5, 3.5)),
            (28.0, 25.0, [2.0, -27.0, -10.0], 3.0, (2.0, 5.0)),
            (48.0, 43.0, [3.0, -47.0, -17.0], 5.0, (3.0, 8.0)),
        ] {
            let mut frame = FRAME;
            frame.device = 1.0;
            frame.baseline = 0.0;
            frame.top = -ascent;
            frame.face = Face {
                size,
                ascent,
                ..FACE
            };
            let styles = values(&[
                (
                    "textDecorationLine",
                    word("underline overline line-through"),
                ),
                ("textDecorationStyle", word("dashed")),
            ]);
            let mut drawn = Lines::new(&styles, frame).unwrap();
            let found: Vec<_> = drawn.lines.iter().map(|line| line.top).collect();
            assert_eq!(found, tops, "{size}");
            assert_eq!((drawn.unit(), drawn.stroke), (unit, size / 10.0), "{size}");
            let asked = std::cell::RefCell::new(Vec::new());
            drawn.skip_ink(|top, bottom, _, _| {
                asked.borrow_mut().push((top, bottom));
                Vec::new()
            });
            assert_eq!(asked.borrow()[0], band, "{size}");
        }
        // A wave of 3px reaches half a pixel over its line, one of 2px stays in it.
        for (thickness, top) in [(2.0, 1.5), (3.0, 0.5)] {
            let mut frame = FRAME;
            frame.device = 1.0;
            frame.baseline = 0.0;
            let styles = values(&[
                ("textDecorationLine", word("underline")),
                ("textDecorationStyle", word("wavy")),
                ("textDecorationThickness", pixels(thickness)),
                ("textUnderlineOffset", pixels(1.0)),
            ]);
            let mut drawn = Lines::new(&styles, frame).unwrap();
            let asked = std::cell::Cell::new(0.0);
            drawn.skip_ink(|top, _, _, _| {
                asked.set(top);
                Vec::new()
            });
            assert_eq!(asked.get(), top, "{thickness}");
        }
    }

    #[test]
    fn decorations_cross_descendants_but_not_boxes_laid_out_as_a_unit() {
        let line = values(&[("textDecorationLine", word("underline"))]);
        let outer = propagate(&[], "u", &line, false);
        assert_eq!(outer[0].id, "u");
        let plain = values(&[]);
        assert_eq!(propagate(&outer, "b", &plain, false).len(), 1);
        assert_eq!(propagate(&outer, "b", &line, false).len(), 2);
        // `none` on a descendant does not remove its ancestor's line.
        let none = values(&[("textDecorationLine", word("none"))]);
        assert_eq!(propagate(&outer, "b", &none, false).len(), 1);
        for apart in [
            ("display", word("inline-block")),
            ("float", word("left")),
            ("position", word("absolute")),
        ] {
            assert!(propagate(&outer, "b", &values(&[apart]), false).is_empty());
        }
        assert!(propagate(&outer, "b", &plain, true).is_empty());
    }
}
