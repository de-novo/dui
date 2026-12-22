//! Text decoration lines with their CSS Text Decoration 4 details.
//!
//! GPUI can draw only a plain underline and strikethrough with the glyphs of one run. This
//! module places every line itself, with its thickness, offset, pattern and own strikethrough
//! paint, and carries the lines of a box to the text of its descendants. Underlines and
//! overlines leave gaps where they would cross glyph ink (`crate::skip_ink`), and the lines
//! of a box stop short of its text start and end by `text-decoration-inset`.

use crate::{
    LengthValue, RValue,
    skip_ink::{Skip, kept},
};
use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, point, px, size};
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

/// The measurements that place decoration lines, in painted pixels.
#[derive(Clone, Copy, Debug)]
pub struct TextFrame {
    pub ascent: f32,
    pub descent: f32,
    pub font_size: f32,
    pub width: f32,
    /// Painted pixels in one model pixel.
    pub scale: f32,
    /// Device pixels in one painted pixel.
    pub device: f32,
    /// The fragment starts its decorating box, so the start inset applies.
    pub starts: bool,
    /// The fragment ends its decorating box, so the end inset applies.
    pub ends: bool,
}

/// The decoration lines that one box draws across a text fragment.
#[derive(Clone, Debug, PartialEq)]
pub struct Lines {
    lines: Vec<Line>,
    thickness: f32,
    /// Where the lines start after the start inset, from the text start.
    left: f32,
    /// The drawn length of the lines.
    width: f32,
    device: f32,
    skip: Skip,
}

/// The styles that describe a box's decoration lines.
const STYLES: &[&str] = &[
    "color",
    "lineThroughColor",
    "lineThroughStyle",
    "textDecorationColor",
    "textDecorationInsetEnd",
    "textDecorationInsetStart",
    "textDecorationLine",
    "textDecorationSkipInk",
    "textDecorationStyle",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textUnderlinePosition",
];

fn keyword<'a>(values: &'a Values, name: &str) -> Option<&'a str> {
    match values.get(name) {
        Some(RValue::Keyword(value)) => Some(value),
        _ => None,
    }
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
        Some(RValue::Length(LengthValue::Fraction(part))) => Some(part * frame.font_size),
        _ => None,
    }
}

/// The boxes whose lines cross the text inside a box, outermost first. CSS Text Decoration 3
/// §2: a decoration also crosses the text of descendants, but not of a box that is laid out
/// as one unit in its line, floats, or is positioned outside the flow.
pub fn propagate(outer: &[Rc<Values>], values: &Values, control: bool) -> Vec<Rc<Values>> {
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
        boxes.push(Rc::new(own));
    }
    boxes
}

/// Whether this module draws the detail `property` with its value.
pub fn paints(values: &Values, property: &str) -> bool {
    match property {
        "textDecorationStyle" => keyword(values, property).and_then(Pattern::parse).is_some(),
        "lineThroughStyle" => keyword(values, property)
            .is_some_and(|style| style == "auto" || Pattern::parse(style).is_some()),
        "textDecorationThickness" => {
            matches!(values.get(property), Some(RValue::Length(_)))
                || keyword(values, property) == Some("auto")
        }
        "lineThroughColor" => true,
        "textUnderlineOffset" => {
            matches!(values.get(property), Some(RValue::Length(_)))
                || keyword(values, property) == Some("auto")
        }
        // The side only matters in vertical lines.
        "textUnderlinePosition" => keyword(values, property)
            .is_some_and(|position| !position.split(' ').any(|word| word == "from-font")),
        "textDecorationSkipInk" => keyword(values, property).and_then(Skip::parse).is_some(),
        // `auto` lets the user agent pick an inset, which CSS does not define yet.
        "textDecorationInsetStart" | "textDecorationInsetEnd" => matches!(
            values.get(property),
            Some(RValue::Length(LengthValue::Px(_)))
        ),
        _ => false,
    }
}

/// The dash gap closest to `gap` that ends the line with a whole dash.
fn fitted_gap(width: f32, dash: f32, gap: f32) -> f32 {
    let fewer = ((width + gap) / (dash + gap)).floor();
    let gap_for = |count: f32| (width - count * dash) / (count - 1.0);
    let (wide, tight) = (gap_for(fewer), gap_for(fewer + 1.0));
    if fewer < 1.0 {
        gap
    } else if fewer > 1.0 && (tight <= 0.0 || (wide - gap).abs() < (tight - gap).abs()) {
        wide
    } else {
        tight.max(gap / 2.0)
    }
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
        let thickness = match length(values, "textDecorationThickness", frame) {
            Some(given) => snap(given),
            None => {
                (frame.font_size / 10.0)
                    .max(frame.scale)
                    .mul_add(device, 0.01)
                    .floor()
                    / device
            }
        }
        .max(1.0 / device);
        let offset = length(values, "textUnderlineOffset", frame);
        let second = thickness + 1.0 / device;
        let mut lines = Vec::new();
        let mut line = |over, top: f32, second, pattern, color| {
            lines.push(Line {
                over,
                top,
                second,
                pattern,
                color,
                gaps: Vec::new(),
            });
        };
        if has("underline") {
            let under = keyword(values, "textUnderlinePosition")
                .is_some_and(|position| position.split(' ').any(|word| word == "under"));
            let top = if under {
                // The bottom of an em box with the font's own proportions.
                let content = (frame.ascent + frame.descent).max(f32::EPSILON);
                frame.ascent + frame.descent * frame.font_size / content + offset.unwrap_or(0.0)
            } else {
                frame.ascent + offset.unwrap_or(thickness / 2.0)
            };
            line(false, top, second, pattern, base);
        }
        if has("overline") {
            line(false, -thickness, -second, pattern, base);
        }
        if has("line-through") {
            let pattern = keyword(values, "lineThroughStyle")
                .and_then(Pattern::parse)
                .unwrap_or(pattern);
            let ink = match keyword(values, "lineThroughColor") {
                Some("currentcolor") => color(values, "color"),
                _ => color(values, "lineThroughColor").or(base),
            };
            let top = frame.ascent * 2.0 / 3.0 - thickness / 2.0;
            line(true, top, second, pattern, ink);
        }
        // CSS Text Decoration 4 §2.5: a positive inset shortens the line at the start or end
        // of its decorating box, a negative one lengthens it.
        let inset = |name: &str, applies: bool| match values.get(name) {
            Some(RValue::Length(LengthValue::Px(value))) if applies => value * frame.scale,
            _ => 0.0,
        };
        let left = inset("textDecorationInsetStart", frame.starts);
        let right = inset("textDecorationInsetEnd", frame.ends);
        let skip = keyword(values, "textDecorationSkipInk")
            .and_then(Skip::parse)
            .unwrap_or(Skip::Auto);
        (!lines.is_empty()).then_some(Self {
            lines,
            thickness,
            left,
            width: (frame.width - left - right).max(0.0),
            device,
            skip,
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
        let clearance = self.thickness.max(1.0 / self.device);
        for index in 0..self.lines.len() {
            if self.lines[index].over {
                continue;
            }
            let (low, high) = self.extent(&self.lines[index]);
            let top = self.lines[index].top;
            let gaps = ink(top + low, top + high, self.skip, clearance);
            self.lines[index].gaps = gaps
                .into_iter()
                .map(|(start, end)| (start - self.left, end - self.left))
                .collect();
        }
    }

    /// The top and bottom of the painted stroke, from the top of the line.
    fn extent(&self, line: &Line) -> (f32, f32) {
        let thickness = self.thickness;
        match line.pattern {
            Pattern::Solid | Pattern::Dotted | Pattern::Dashed => (0.0, thickness),
            Pattern::Double => (
                line.second.min(0.0),
                (line.second + thickness).max(thickness),
            ),
            Pattern::Wavy => {
                // The curve swings at most 0.29 control point distances from its middle.
                let reach = self.wave().1 * 0.29 + thickness / 2.0;
                let middle = self.wave_middle(line);
                (middle - reach, middle + reach)
            }
        }
    }

    /// Paint the lines that go below the glyphs (`over` false) or above them.
    pub fn paint(
        &self,
        origin: Point<Pixels>,
        over: bool,
        ink: &impl Fn(Option<u32>) -> Hsla,
        window: &mut Window,
    ) {
        let origin = origin + point(px(self.left), px(0.0));
        for line in self.lines.iter().filter(|line| line.over == over) {
            let color = ink(line.color);
            let top = f32::from(origin.y) + line.top;
            let top = (top * self.device).round() / self.device;
            let at = |top: f32| point(origin.x, px(top));
            let spans = kept(0.0, self.width, &line.gaps);
            match line.pattern {
                Pattern::Solid => self.solid(at(top), &spans, color, window),
                Pattern::Double => {
                    self.solid(at(top), &spans, color, window);
                    self.solid(at(top + line.second), &spans, color, window);
                }
                Pattern::Dotted | Pattern::Dashed | Pattern::Wavy => {
                    // A wave is a whole number of periods long. Cut it where the text ends,
                    // and where it skips glyph ink.
                    let reach = px(self.wave().1 + self.thickness * 3.0);
                    for &(start, end) in &spans {
                        let bounds = Bounds {
                            origin: at(top) + point(px(start), -reach),
                            size: size(px(end - start), reach * 2.0),
                        };
                        crate::transform::with_mask(window, bounds, &mut |window| {
                            if let Some(path) =
                                crate::transform::path(self.path(at(top), line), bounds)
                            {
                                window.paint_path(path, color);
                            }
                        });
                    }
                }
            }
        }
    }

    fn solid(&self, origin: Point<Pixels>, spans: &[(f32, f32)], color: Hsla, window: &mut Window) {
        for &(start, end) in spans {
            let bounds = Bounds {
                origin: origin + point(px(start), px(0.0)),
                size: size(px(end - start), px(self.thickness)),
            };
            crate::transform::fill_rect(window, bounds, gpui::Corners::default(), color);
        }
    }

    /// The dash and gap of a broken line, and whether its marks are round.
    fn dashes(&self, pattern: Pattern) -> (f32, f32, bool) {
        let thickness = self.thickness;
        let thick = thickness * self.device >= 3.0;
        let (dash, gap) = match (pattern == Pattern::Dotted, thick) {
            (true, _) => (thickness, thickness),
            (false, true) => (thickness * 2.0, thickness),
            (false, false) => (thickness * 3.0, thickness * 2.0),
        };
        let gap = fitted_gap(self.width, dash, gap);
        (dash, gap, pattern == Pattern::Dotted && thick)
    }

    /// Half the length of a wave and its control point distance.
    fn wave(&self) -> (f32, f32) {
        let thickness = self.thickness * self.device;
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
        let thickness = self.thickness;
        let mut path = PathBuilder::stroke(px(thickness));
        let middle = origin.y + px(thickness / 2.0);
        let end = origin.x + px(self.width);
        match line.pattern {
            Pattern::Wavy => {
                let (step, swing) = self.wave();
                let (step, swing) = (px(step), px(swing));
                let middle = origin.y + px(self.wave_middle(line));
                let mut x = origin.x;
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
                let (dash, gap, round) = self.dashes(line.pattern);
                let mut start = origin.x;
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
        let (width, thickness) = (device(self.width), device(self.thickness).max(1));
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
                    let (dash, gap, round) = self.dashes(line.pattern);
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
                    let drop = self.wave_middle(line) - self.thickness / 2.0;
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

    const FRAME: TextFrame = TextFrame {
        ascent: 12.0,
        descent: 4.0,
        font_size: 16.0,
        width: 50.0,
        scale: 1.0,
        device: 2.0,
        starts: true,
        ends: true,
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
    fn automatic_lines_follow_the_font_size() {
        // A detail without a line draws nothing.
        assert_eq!(lines(&[("textDecorationStyle", word("wavy"))]), None);
        assert_eq!(lines(&[("textDecorationLine", word("none"))]), None);
        let drawn = lines(&[("textDecorationLine", word("underline overline"))]).unwrap();
        assert_eq!(drawn.thickness, 1.5);
        assert_eq!(drawn.lines[0].top, 12.75);
        assert_eq!(drawn.lines[1].top, -1.5);
    }

    #[test]
    fn offsets_count_from_the_baseline_or_below_the_text() {
        let offset = ("textUnderlineOffset", pixels(3.0));
        let line = ("textDecorationLine", word("underline"));
        let drawn = lines(&[line.clone(), offset.clone()]).unwrap();
        assert_eq!(drawn.lines[0].top, 15.0);
        let under = ("textUnderlinePosition", word("under"));
        let drawn = lines(&[line, offset, under]).unwrap();
        assert_eq!(drawn.lines[0].top, 19.0);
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
        assert_eq!(drawn.lines[0].top, 6.0);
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
    fn dashes_and_waves_match_measured_lines() {
        let drawn = |style: &str, thickness: f32| {
            let mut frame = FRAME;
            frame.width = 99.96;
            let styles = [
                ("textDecorationLine", word("underline")),
                ("textDecorationStyle", word(style)),
                ("textDecorationThickness", pixels(thickness)),
            ];
            Lines::new(&values(&styles), frame).unwrap()
        };
        // Chrome repeats these marks every 20.99, 15.33, 5.1 and 2 pixels.
        for (style, thickness, dash, period, round) in [
            ("dashed", 8.0, 16.0, 20.99, false),
            ("dotted", 8.0, 8.0, 15.327, true),
            ("dashed", 1.0, 3.0, 5.103, false),
            ("dotted", 1.0, 1.0, 2.0, false),
        ] {
            let lines = drawn(style, thickness);
            let (length, gap, dots) = lines.dashes(lines.lines[0].pattern);
            assert_eq!((length, dots), (dash, round), "{style} {thickness}");
            assert!(
                (length + gap - period).abs() < 0.03,
                "{style} {thickness}: {gap}"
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
        assert_eq!(drawn.marks(), [(0, 26, 100, 4), (0, 31, 100, 4)]);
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
    fn insets_shorten_the_lines_only_at_the_box_edges() {
        let styles = [
            ("textDecorationLine", word("underline")),
            ("textDecorationInsetStart", pixels(5.0)),
            ("textDecorationInsetEnd", pixels(-2.0)),
            ("textDecorationThickness", pixels(1.0)),
        ];
        let drawn = lines(&styles).unwrap();
        assert_eq!((drawn.left, drawn.width), (5.0, 47.0));
        assert_eq!(drawn.marks(), [(10, 25, 94, 2)]);
        // A fragment in the middle of its box keeps its full length.
        let mut frame = FRAME;
        frame.starts = false;
        frame.ends = false;
        let middle = Lines::new(&values(&styles), frame).unwrap();
        assert_eq!((middle.left, middle.width), (0.0, 50.0));
        // `auto` has no defined length yet, so it is not drawn as an inset.
        let auto = values(&[("textDecorationInsetStart", word("auto"))]);
        assert!(!paints(&auto, "textDecorationInsetStart"));
        assert!(paints(&values(&styles), "textDecorationInsetStart"));
    }

    #[test]
    fn skipped_ink_cuts_underlines_but_never_a_strike() {
        let mut drawn = lines(&[
            ("textDecorationLine", word("underline line-through")),
            ("textDecorationThickness", pixels(1.0)),
            ("textDecorationInsetStart", pixels(2.0)),
        ])
        .unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        drawn.skip_ink(|top, bottom, skip, clearance| {
            asked.borrow_mut().push((top, bottom, skip, clearance));
            vec![(10.0, 14.0)]
        });
        // One band for the underline, from its top to its thickness.
        assert_eq!(*asked.borrow(), [(12.5, 13.5, Skip::Auto, 1.0)]);
        // The gap is moved to the start of the inset line, 2px in.
        assert_eq!(drawn.lines[0].gaps, [(8.0, 12.0)]);
        assert!(drawn.lines[1].gaps.is_empty());
        let underline: Vec<_> = drawn.marks().into_iter().filter(|m| m.1 == 25).collect();
        assert_eq!(underline, [(4, 25, 16, 2), (28, 25, 72, 2)]);
        let mut none = lines(&[
            ("textDecorationLine", word("underline")),
            ("textDecorationSkipInk", word("none")),
        ])
        .unwrap();
        none.skip_ink(|_, _, _, _| panic!("skip-ink: none reads no glyphs"));
    }

    #[test]
    fn decorations_cross_descendants_but_not_boxes_laid_out_as_a_unit() {
        let line = values(&[("textDecorationLine", word("underline"))]);
        let outer = propagate(&[], &line, false);
        let plain = values(&[]);
        assert_eq!(propagate(&outer, &plain, false).len(), 1);
        assert_eq!(propagate(&outer, &line, false).len(), 2);
        // `none` on a descendant does not remove its ancestor's line.
        let none = values(&[("textDecorationLine", word("none"))]);
        assert_eq!(propagate(&outer, &none, false).len(), 1);
        for apart in [
            ("display", word("inline-block")),
            ("float", word("left")),
            ("position", word("absolute")),
        ] {
            assert!(propagate(&outer, &values(&[apart]), false).is_empty());
        }
        assert!(propagate(&outer, &plain, true).is_empty());
    }
}
