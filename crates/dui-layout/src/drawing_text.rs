//! Text boxes of drawings: paragraphs that a platform's text system lays out inside a
//! drawing (`textBox` commands, docs/en/source-model.md, Drawings). They are broken into
//! lines here, with the measurer that lays out the page's text, so a painter only draws
//! the lines it is given.
//!
//! Lines break at the opportunities of UAX #14 (<https://www.unicode.org/reports/tr14/>)
//! as the page's text does, and always at hard breaks. Spaces at the end of a line hang:
//! they do not count against the width (CSS Text 3 §4.1.3). A segment wider than the box
//! overflows it instead of breaking inside a word. Each line box is `lineHeight` tall with
//! its baseline placed by half-leading from the first available font's ascent and
//! descent (CSS 2.1 §10.8.1), rounded as the page's line boxes are.

use crate::measure::{TextFont, TextMeasurer, TextStyle};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use unicode_linebreak::{BreakOpportunity, linebreaks};

/// One laid-out line in the drawing's space: its text, the left end and the baseline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextBoxLine {
    pub text: String,
    pub x: f64,
    pub baseline: f64,
    pub width: f64,
}

/// The lines of one text box and the rectangle it is clipped to, when it has a height.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextBoxLayout {
    pub lines: Vec<TextBoxLine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<[f64; 4]>,
}

/// For each element with a drawing, by element id: the layout of each of its text boxes
/// by command index, or why it cannot be laid out.
pub type DrawingTextLayouts = BTreeMap<String, BTreeMap<usize, Result<TextBoxLayout, String>>>;

/// The text boxes of every drawing in `root`, laid out with `measurer`.
pub fn lay_out_drawings(root: &sm::Node, measurer: &mut dyn TextMeasurer) -> DrawingTextLayouts {
    fn walk(node: &sm::Node, measurer: &mut dyn TextMeasurer, out: &mut DrawingTextLayouts) {
        if let sm::Node::Element(element) = node
            && let Some(drawing) = &element.drawing
        {
            let boxes: BTreeMap<_, _> = drawing
                .commands
                .iter()
                .enumerate()
                .filter_map(|(index, command)| Some((index, lay_out(command, measurer)?)))
                .collect();
            if !boxes.is_empty() {
                out.insert(element.id.clone(), boxes);
            }
        }
        for child in node.children() {
            walk(child, measurer, out);
        }
    }
    let mut out = DrawingTextLayouts::new();
    walk(root, measurer, &mut out);
    out
}

/// The layout of a `textBox` command, or `None` for any other command.
pub fn lay_out(
    command: &sm::DrawCommand,
    measurer: &mut dyn TextMeasurer,
) -> Option<Result<TextBoxLayout, String>> {
    let sm::DrawCommand::TextBox {
        text,
        x,
        y,
        width,
        height,
        anchor,
        font,
        line_height,
        align,
        right_to_left,
        max_lines,
        range,
        ..
    } = command
    else {
        return None;
    };
    let style = text_style(font, *line_height);
    let block = Block {
        origin: [*x, *y],
        size: [*width, *height],
        anchor: *anchor,
        side: side(*align, *right_to_left),
        max_lines: *max_lines,
        range: *range,
    };
    Some(block.lay_out(text, &style, measurer))
}

/// The style of a line of a drawing's text.
pub fn text_style(font: &sm::DrawFont, line_height: Option<f64>) -> TextStyle {
    TextStyle {
        font: TextFont {
            family: font.families.join(", "),
            size: font.size,
            weight: font.weight,
            italic: font.italic,
            ..TextFont::default()
        },
        line_height,
        // The platforms draw the string as given: spaces and breaks are kept.
        white_space: "pre-wrap".to_owned(),
        overflow_wrap: "normal".to_owned(),
    }
}

/// Where a line sits in the block: 0 at the left, 1 at the right.
fn side(align: sm::DrawTextAlign, right_to_left: bool) -> f64 {
    use sm::DrawTextAlign as A;
    match (align, right_to_left) {
        (A::Left, _) | (A::Start, false) | (A::End, true) => 0.0,
        (A::Right, _) | (A::End, false) | (A::Start, true) => 1.0,
        (A::Center, _) => 0.5,
    }
}

struct Block {
    origin: [f64; 2],
    size: [Option<f64>; 2],
    anchor: [f64; 2],
    side: f64,
    max_lines: Option<u32>,
    /// The UTF-16 offsets the painted part starts and ends at.
    range: Option<[u32; 2]>,
}

impl Block {
    fn lay_out(
        &self,
        text: &str,
        style: &TextStyle,
        measurer: &mut dyn TextMeasurer,
    ) -> Result<TextBoxLayout, String> {
        let line_height = match style.line_height {
            Some(height) => height,
            None => measurer
                .font_metrics(style)
                .normal_line_height
                .ok_or("the font's normal line height is not known")?,
        };
        let (ascent, descent) = measurer
            .first_available_font_metrics(style)
            .ok_or("the font's ascent and descent are not known")?;
        // As page text: the font's metrics rounded, the half-leading above floored.
        let (ascent, descent) =
            crate::engine::first_font_layout_metrics(measurer, style, (ascent, descent));
        let (baseline, _) = crate::measure::inline_leading_metrics(ascent, descent, line_height);
        let mut lines = break_lines(text, self.size[0], style, measurer);
        if let Some(most) = self.max_lines {
            lines.truncate(most as usize);
        }
        let widest = lines.iter().map(|line| line.width).fold(0.0, f64::max);
        let width = self.size[0].unwrap_or(widest);
        let height = self.size[1].unwrap_or(line_height * lines.len() as f64);
        let left = self.origin[0] - self.anchor[0] * width;
        let top = self.origin[1] - self.anchor[1] * height;
        Ok(TextBoxLayout {
            lines: lines
                .into_iter()
                .enumerate()
                .filter_map(|(index, line)| {
                    let x = left + (width - line.width) * self.side;
                    let baseline = top + line_height * index as f64 + baseline;
                    let (before, line) = self.painted(text, line, style, measurer)?;
                    Some(TextBoxLine {
                        text: line.text,
                        x: x + before,
                        baseline,
                        width: line.width,
                    })
                })
                .collect(),
            clip: self.size[1].map(|height| [left, top, width, height]),
        })
    }
}

/// A line of the text without its hanging spaces, and the byte it starts at.
struct Line {
    start: usize,
    text: String,
    width: f64,
}

impl Block {
    /// The part of `line` inside the painted range and the width before it, or `None` when
    /// the range has nothing of it.
    fn painted(
        &self,
        text: &str,
        line: Line,
        style: &TextStyle,
        measurer: &mut dyn TextMeasurer,
    ) -> Option<(f64, Line)> {
        let Some([from, to]) = self.range else {
            return Some((0.0, line));
        };
        let end = line.start + line.text.len();
        let [from, to] = [from, to].map(|at| byte_offset(text, at).clamp(line.start, end));
        if from == to {
            return None;
        }
        let mut measure = |part: &str| measurer.measure(part, style, None).width;
        let part = &text[from..to];
        let before = measure(&text[line.start..from]);
        Some((
            before,
            Line {
                start: from,
                width: measure(part),
                text: part.to_owned(),
            },
        ))
    }
}

/// The byte offset of a UTF-16 offset, at the end of the character that holds it.
fn byte_offset(text: &str, utf16: u32) -> usize {
    let mut units = 0;
    for (at, character) in text.char_indices() {
        if units >= utf16 as usize {
            return at;
        }
        units += character.len_utf16();
    }
    text.len()
}

/// The lines of `text` and their widths without hanging spaces, filled greedily up to
/// `width`.
fn break_lines(
    text: &str,
    width: Option<f64>,
    style: &TextStyle,
    measurer: &mut dyn TextMeasurer,
) -> Vec<Line> {
    let mut measure = |part: &str| measurer.measure(hung(part), style, None).width;
    let mut lines = Vec::new();
    let mut start = 0;
    let mut last = None;
    for (offset, kind) in linebreaks(text) {
        if let (Some(width), Some(fit)) = (width, last)
            && measure(&text[start..offset]) > width
        {
            lines.push((start, &text[start..fit]));
            start = fit;
        }
        last = Some(offset);
        if kind == BreakOpportunity::Mandatory {
            lines.push((start, &text[start..offset]));
            start = offset;
            last = None;
        }
    }
    lines
        .into_iter()
        .map(|(start, line)| {
            let shown = hung(line);
            Line {
                start,
                text: shown.to_owned(),
                width: measure(shown),
            }
        })
        .collect()
}

/// The line without what hangs past its end: spaces and the hard break.
fn hung(line: &str) -> &str {
    line.trim_end_matches([
        '\n', '\r', '\u{2028}', '\u{2029}', '\u{b}', '\u{c}', '\u{85}',
    ])
    .trim_end_matches([' ', '\t'])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::{FontMetrics, TextMeasure};

    /// Every character is 10 wide; the font has an ascent of 8 and a descent of 2.
    struct Fixed;

    impl TextMeasurer for Fixed {
        fn measure(&mut self, text: &str, _: &TextStyle, _: Option<f64>) -> TextMeasure {
            TextMeasure {
                width: 10.0 * text.chars().count() as f64,
                height: 10.0,
                ascent: 8.0,
            }
        }

        fn first_available_font_metrics(&mut self, _: &TextStyle) -> Option<(f64, f64)> {
            Some((8.0, 2.0))
        }

        fn font_metrics(&mut self, _: &TextStyle) -> FontMetrics {
            FontMetrics {
                normal_line_height: Some(12.0),
                ..FontMetrics::default()
            }
        }
    }

    fn text_box(text: &str, width: Option<f64>, anchor: [f64; 2], align: &str) -> sm::DrawCommand {
        serde_json::from_value(serde_json::json!({
            "op": "textBox", "text": text, "x": 100.0, "y": 50.0, "width": width,
            "anchor": anchor, "align": align, "rightToLeft": false,
            "font": {"families": ["sans-serif"], "size": 10.0, "weight": 400.0, "italic": false},
            "paint": {"source": {"kind": "color", "color": "#000000ff"}, "opacity": 1.0,
                      "blend": "source-over"}
        }))
        .expect("text box")
    }

    fn lines(command: &sm::DrawCommand) -> Vec<(String, f64, f64)> {
        lay_out(command, &mut Fixed)
            .expect("a text box")
            .expect("laid out")
            .lines
            .into_iter()
            .map(|line| (line.text, line.x, line.baseline))
            .collect()
    }

    #[test]
    fn words_fill_the_width_and_hard_breaks_always_break() {
        // "one two " is 80 wide with its hanging space; "one two three" would be 130.
        let command = text_box("one two three\nfour", Some(90.0), [0.0, 0.0], "left");
        assert_eq!(
            lines(&command),
            [
                ("one two".to_owned(), 100.0, 59.0),
                ("three".to_owned(), 100.0, 71.0),
                ("four".to_owned(), 100.0, 83.0),
            ]
        );
    }

    #[test]
    fn a_word_wider_than_the_box_overflows_it() {
        let command = text_box("unbreakable", Some(30.0), [0.0, 0.0], "left");
        assert_eq!(lines(&command), [("unbreakable".to_owned(), 100.0, 59.0)]);
    }

    #[test]
    fn the_anchor_places_the_block_and_alignment_places_each_line() {
        // Without a width the block is as wide as its widest line, 50.
        let command = text_box("ab\nabcde", None, [0.5, 1.0], "center");
        assert_eq!(
            lines(&command),
            [
                ("ab".to_owned(), 90.0, 35.0),
                ("abcde".to_owned(), 75.0, 47.0)
            ]
        );
        let command = text_box("ab", Some(60.0), [0.0, 0.0], "end");
        assert_eq!(lines(&command), [("ab".to_owned(), 140.0, 59.0)]);
    }

    #[test]
    fn a_range_keeps_the_places_of_its_characters() {
        let mut command = text_box("one two three", Some(90.0), [0.0, 0.0], "left");
        if let sm::DrawCommand::TextBox { range, .. } = &mut command {
            *range = Some([4, 10]);
        }
        assert_eq!(
            lines(&command),
            [
                ("two".to_owned(), 140.0, 59.0),
                ("th".to_owned(), 100.0, 71.0),
            ]
        );
    }

    #[test]
    fn other_commands_are_not_text_boxes() {
        assert!(lay_out(&sm::DrawCommand::Save, &mut Fixed).is_none());
    }
}
