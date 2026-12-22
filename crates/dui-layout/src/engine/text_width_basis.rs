//! A box of text as wide as its longest line (`textWidthBasis: longest-line`).
//!
//! Flutter's `TextWidthBasis.longestLine` sizes the paragraph to its longest line once the
//! lines are broken at the available width, instead of to that width: `TextPainter` takes
//! `Paragraph.longestLine` as its width for that basis, and `RenderParagraph` sizes itself to
//! the painter (github.com/flutter/flutter/blob/master/packages/flutter/lib/src/painting/
//! text_painter.dart, github.com/flutter/flutter/blob/master/packages/flutter/lib/src/rendering/
//! paragraph.dart). Lines are broken first, then the box narrows, and each line keeps its place
//! relative to the edges it is aligned to.

use super::{BoxNode, style_values::keyword};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// A box whose content is more than its lines, where narrowing it is not laid out.
pub(super) const NOT_TEXT_ONLY: &str =
    "textWidthBasis: longest-line is laid out for a block of text only";

/// Whether the style sizes its box to the longest line: a block box whose width is not set.
pub(super) fn longest_line(style: &ComputedStyle) -> bool {
    let block = matches!(
        keyword(&style.values, sm::StyleProperty::Display),
        None | Some("block" | "flow-root")
    );
    let automatic = match style.values.get(&sm::StyleProperty::Width) {
        None => true,
        Some(sm::StyleValue::Keyword { value }) => value == "auto",
        Some(_) => false,
    };
    block
        && automatic
        && keyword(&style.values, sm::StyleProperty::TextWidthBasis) == Some("longest-line")
}

/// Narrow a block box with an automatic width to the longest of its lines.
pub(super) fn narrow(out: &mut BoxNode) {
    if out.text_lines.is_empty() {
        return;
    }
    let content_x = out.border.left + out.padding.left;
    let content_width = out.width - content_x - out.border.right - out.padding.right;
    if !out.children.is_empty() || !out.inline_fragments.is_empty() {
        out.unresolved.push(NOT_TEXT_ONLY.to_owned());
        return;
    }
    let mut lines: Vec<(usize, f64, f64)> = Vec::new();
    for fragment in &out.text_lines {
        let (left, right) = (fragment.x, fragment.x + fragment.width);
        match lines.iter_mut().find(|line| line.0 == fragment.line) {
            Some(line) => (line.1, line.2) = (line.1.min(left), line.2.max(right)),
            None => lines.push((fragment.line, left, right)),
        }
    }
    let longest = lines
        .iter()
        .map(|(_, left, right)| right - left)
        .fold(0.0f64, f64::max);
    let room = content_width - longest;
    if room <= 0.0 {
        return;
    }
    for fragment in &mut out.text_lines {
        let Some(&(_, left, right)) = lines.iter().find(|line| line.0 == fragment.line) else {
            continue;
        };
        // The share of its free room the line had before its start edge: 0 for a line at
        // the left, 1 at the right, a half when centered.
        let free = content_width - (right - left);
        let share = if free > 0.0 {
            ((left - content_x) / free).clamp(0.0, 1.0)
        } else {
            0.0
        };
        fragment.x -= share * room;
    }
    out.width -= room;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TextLineFragment;

    fn fragment(line: usize, x: f64, width: f64) -> TextLineFragment {
        serde_json::from_value(serde_json::json!({
            "line": line, "text": "a", "x": x, "y": 0.0, "width": width, "height": 20.0,
            "baseline": 16.0, "style": crate::TextStyle::default(),
        }))
        .expect("fragment")
    }

    #[test]
    fn the_box_narrows_to_its_longest_line_and_lines_keep_their_alignment() {
        let mut out: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "p", "kind": "element", "x": 0.0, "y": 0.0, "width": 210.0, "height": 40.0,
            "padding": { "left": 10.0, "top": 0.0, "right": 0.0, "bottom": 0.0 }
        }))
        .expect("box");
        // Content from 10 to 210: a centered line of 60 and one of 120.
        out.text_lines = vec![fragment(0, 80.0, 60.0), fragment(1, 50.0, 120.0)];
        narrow(&mut out);
        assert_eq!(out.width, 130.0);
        assert_eq!(out.text_lines[0].x, 40.0);
        assert_eq!(out.text_lines[1].x, 10.0);
    }
}
