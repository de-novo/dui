//! Text of a drawing: lines from their glyphs or as SVG text, and laid-out text boxes.

use super::{
    super::draw_text::Words,
    ink::{rgba, stroke_attributes},
    markup::Markup,
    paths::{matrix_text, rectangle},
};
use dui_core::source_model as sm;

/// The family list a font is drawn with and the part of its em box below the baseline,
/// when the font's metrics are known.
pub(super) type Fonts = dyn Fn(&sm::DrawFont) -> (String, Option<f64>);

impl Markup<'_> {
    /// The lines layout broke a text box into, each drawn as a line of text, inside the
    /// box's clip when it has a height.
    pub(super) fn text_box(&mut self, index: usize, command: &sm::DrawCommand) {
        let sm::DrawCommand::TextBox {
            font,
            paint,
            right_to_left,
            stroke,
            ..
        } = command
        else {
            return;
        };
        let Some(boxes) = self.text_boxes else {
            return;
        };
        let layout = match boxes.get(&index) {
            Some(Ok(layout)) => layout,
            Some(Err(reason)) => return self.issue("textBox", reason),
            None => return self.issue("textBox", "the text box was not laid out"),
        };
        let state = self.state.clone();
        if let Some([x, y, width, height]) = layout.clip {
            let rect = rectangle(x, y, width, height);
            self.clip(&rect, sm::DrawFillRule::Nonzero);
        }
        for line in &layout.lines {
            self.text(&sm::DrawCommand::Text {
                text: line.text.clone(),
                x: line.x,
                y: line.baseline,
                font: font.clone(),
                align: sm::DrawTextAlign::Left,
                baseline: sm::DrawTextBaseline::Alphabetic,
                right_to_left: *right_to_left,
                paint: paint.clone(),
                stroke: stroke.clone(),
                max_width: None,
                exact_positions: false,
            });
        }
        self.state = state;
    }

    /// The start of an image of the text drawn from its glyphs with the baseline at `y`, `None`
    /// when it is drawn as `<text>`.
    pub(super) fn letters_image(&self, command: &sm::DrawCommand, y: f64) -> Option<String> {
        let sm::DrawCommand::Text {
            text,
            x,
            font,
            align,
            paint,
            stroke,
            ..
        } = command
        else {
            return None;
        };
        let sm::DrawPaintSource::Color { color } = &paint.source else {
            return None;
        };
        let (rgb, alpha) = rgba(color);
        let rgb = u32::from_str_radix(rgb.trim_start_matches('#'), 16).ok()?;
        let alpha = (alpha * paint.opacity).clamp(0.0, 1.0) * 255.0;
        self.letters?.image(&Words {
            text,
            font,
            at: (*x, y),
            before: match anchor(*align, command) {
                "middle" => 0.5,
                "end" => 1.0,
                _ => 0.0,
            },
            matrix: self.state.matrix,
            color: rgb << 8 | alpha.round() as u32,
            stroke: stroke.as_ref(),
        })
    }

    pub(super) fn text(&mut self, command: &sm::DrawCommand) {
        let sm::DrawCommand::Text {
            text,
            x,
            y,
            font,
            align,
            baseline,
            paint,
            stroke,
            max_width,
            exact_positions,
            ..
        } = command
        else {
            return;
        };
        if max_width.is_some() {
            self.issue(
                "maxWidth",
                "condensing text to a maximum width needs its measured width",
            );
            return;
        }
        let (families, below) = (self.fonts)(font);
        // Chrome's canvas puts `top` and `bottom` on the em box from the font's typographic
        // metrics scaled to the font size, and `middle` halfway between them.
        let (y, baseline) = match (baseline, below) {
            (sm::DrawTextBaseline::Top, Some(below)) => {
                (y + font.size * (1.0 - below), "alphabetic")
            }
            (sm::DrawTextBaseline::Bottom, Some(below)) => (y - font.size * below, "alphabetic"),
            (sm::DrawTextBaseline::Middle, Some(below)) => {
                (y + font.size * (0.5 - below), "alphabetic")
            }
            (other, _) => (*y, dominant_baseline(*other)),
        };
        let y = if self.whole_pixel_baselines && !exact_positions && baseline == "alphabetic" {
            whole_pixel_baseline(self.state.matrix, y)
        } else {
            y
        };
        let drawn = (baseline == "alphabetic" && !exact_positions && paint.antialias)
            .then(|| self.letters_image(command, y))
            .flatten();
        if let Some(open) = drawn {
            let Some(blend) = self.blend(paint.blend) else {
                return;
            };
            let content = self.shadowed(paint, &blend, &format!("{open}{blend}/>"));
            return self.clipped(&content);
        }
        let open = format!(
            "<text x=\"{x}\" y=\"{y}\" font-family=\"{}\" font-size=\"{}\" font-weight=\"{}\" \
             font-style=\"{}\" text-anchor=\"{}\" dominant-baseline=\"{}\" xml:space=\"preserve\"",
            escape(&families),
            font.size,
            font.weight,
            if font.italic { "italic" } else { "normal" },
            anchor(*align, command),
            baseline,
        );
        let edges = if paint.antialias {
            ""
        } else {
            " text-rendering=\"optimizeSpeed\""
        };
        let Some(blend) = self.blend(paint.blend) else {
            return;
        };
        let Some(ink) = self.paint(paint) else {
            return;
        };
        let attributes = match stroke {
            None => format!(" fill=\"{}\" fill-opacity=\"{}\"", ink.0, ink.1),
            Some(stroke) => format!(
                " fill=\"none\" stroke=\"{}\" stroke-opacity=\"{}\"{}",
                ink.0,
                ink.1,
                stroke_attributes(stroke)
            ),
        };
        let content = format!(
            "{open}{attributes}{edges} transform=\"{}\"{blend}>{}</text>",
            matrix_text(self.state.matrix),
            escape(text)
        );
        let content = self.shadowed(paint, &blend, &content);
        self.clipped(&content);
    }
}

/// The SVG anchor of a text alignment. `usvg` places `start` at the left edge whatever
/// the direction, so physical alignments map to it directly.
pub(super) fn anchor(align: sm::DrawTextAlign, command: &sm::DrawCommand) -> &'static str {
    let right_to_left = matches!(
        command,
        sm::DrawCommand::Text {
            right_to_left: true,
            ..
        }
    );
    match (align, right_to_left) {
        (sm::DrawTextAlign::Left, _)
        | (sm::DrawTextAlign::Start, false)
        | (sm::DrawTextAlign::End, true) => "start",
        (sm::DrawTextAlign::Right, _)
        | (sm::DrawTextAlign::End, false)
        | (sm::DrawTextAlign::Start, true) => "end",
        (sm::DrawTextAlign::Center, _) => "middle",
    }
}

/// The HTML Standard's text baselines as SVG 2 `dominant-baseline` values: `top` and
/// `bottom` are the edges of the em square, `middle` its middle.
pub(super) fn dominant_baseline(baseline: sm::DrawTextBaseline) -> &'static str {
    match baseline {
        sm::DrawTextBaseline::Alphabetic => "alphabetic",
        sm::DrawTextBaseline::Top => "text-before-edge",
        sm::DrawTextBaseline::Hanging => "hanging",
        sm::DrawTextBaseline::Middle => "central",
        sm::DrawTextBaseline::Ideographic => "ideographic",
        sm::DrawTextBaseline::Bottom => "text-after-edge",
    }
}

pub(super) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The baseline `y` moved so that it lies on a whole pixel under `matrix`, when the matrix
/// keeps text upright and unskewed; otherwise `y` itself.
pub(super) fn whole_pixel_baseline([a, b, c, d, _, f]: [f64; 6], y: f64) -> f64 {
    if b != 0.0 || c != 0.0 || a <= 0.0 || d <= 0.0 {
        return y;
    }
    ((d * y + f).round() - f) / d
}
