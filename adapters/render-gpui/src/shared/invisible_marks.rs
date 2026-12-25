//! Marks observed in the native text hosts. Spaces use the font's open box glyph
//! in the ordinary run. Other marks occupy their own layout fragment and keep the
//! source scalar, including tabs whose advance is decided by the paragraph.
use super::{
    borders::fill_polygons,
    style_values::{Values, keyword},
    text_runs::styled_runs,
};
use dui_layout::{BoxNode, TextLineFragment, invisible_marks::VisibleMark};
use gpui::{App, Bounds, Corners, Hsla, Window, point, px, size};

const PROPERTY: &str = "invisibleCharacterMarks";

pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    (property == PROPERTY).then(|| {
        if keyword(values, property).is_some_and(|v| v.split(' ').any(|word| word == "controls")) {
            Err("control character marks have no measured visible presentation")
        } else {
            Ok(())
        }
    })
}

struct Cell {
    x: f32,
    center: f32,
    width: f32,
    em: f32,
    stroke: f32,
    color: Hsla,
}

impl Cell {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, window: &mut Window) {
        if w > 0. && h > 0. {
            let rect = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
            crate::transform::fill_rect(window, rect, Corners::default(), self.color);
        }
    }

    // The shaft spans the middle three fifths of the tab. The return arrow
    // points back and bends up at its end (U+2028 in the marks.py captures).
    fn arrow(&self, returns: bool, window: &mut Window) {
        let s = self.stroke;
        let left = self.x + self.width * 0.2;
        let right = self.x + self.width * 0.8;
        let (tip, tail, y, direction) = if returns {
            (left, right, self.center + 2.5 * s, 1.)
        } else {
            (right, left, self.center, -1.)
        };
        let base = tip + direction * (8. * s).min(right - left);
        self.rect(base.min(tail), y - s / 2., (base - tail).abs(), s, window);
        if returns {
            self.rect(tail - s / 2., self.center - 5. * s, s, 8. * s, window);
        } else {
            self.rect(tail - s / 2., y - 2.5 * s, s, 5. * s, window);
        }
        fill_polygons(
            &[vec![
                point(px(tip), px(y)),
                point(px(base), px(y - 2.5 * s)),
                point(px(base), px(y + 2.5 * s)),
            ]],
            self.color,
            window,
        );
    }

    fn label(&self, rows: (&'static str, &'static str), window: &mut Window, cx: &mut App) {
        let s = self.stroke;
        let height = 0.65943 * self.em + 6. * s;
        let top = self.center - height / 2.;
        let left = self.x + s;
        let width = self.width - 2. * s;
        for edge in [top, top + height - s] {
            self.rect(left, edge, width, s, window);
        }
        for edge in [left, left + width - s] {
            self.rect(edge, top + s, s, height - 2. * s, window);
        }
        // The label uses a monospaced cell, independent of the surrounding type.
        // Both rows start in the same column, even for the five-letter ZWNBS.
        let style = dui_layout::TextStyle {
            font: dui_layout::TextFont {
                size: f64::from(self.em * 0.427),
                family: "monospace".to_owned(),
                weight: 400.,
                ..Default::default()
            },
            ..Default::default()
        };
        let offset = if rows.1.is_empty() {
            0.
        } else {
            (height - 3. * s) / 4.
        };
        let mut x = px(left);
        for (index, text) in [rows.0, rows.1].into_iter().enumerate() {
            if text.is_empty() {
                continue;
            }
            let mut runs = styled_runs(window.text_system(), text, &style, false);
            for run in &mut runs {
                run.color = self.color;
            }
            let line = window.text_system().shape_line(
                text.into(),
                px(style.font.size as f32),
                &runs,
                None,
            );
            if index == 0 {
                x += (px(width) - line.width) / 2.;
            }
            let center = self.center + if index == 0 { -offset } else { offset };
            let baseline = px(center + (height - 6. * s) / 4.);
            crate::transform::line(
                &line,
                point(x, baseline - line.ascent),
                line.ascent + line.descent,
                self.color,
                window,
                cx,
            );
        }
    }
}

pub(super) fn paint(
    node: &BoxNode,
    fragment: &TextLineFragment,
    mark: VisibleMark,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let em = fragment.style.font.size as f32;
    let s = mark.stroke as f32;
    if em <= 0. || s <= 0. || fragment.width <= 0. {
        return;
    }
    let cell = Cell {
        x: (node.x + fragment.x) as f32,
        center: (node.y + fragment.baseline) as f32 - 0.329715 * em - s,
        width: fragment.width as f32,
        em,
        stroke: s,
        color,
    };
    match mark.character {
        '\t' => cell.arrow(false, window),
        '\u{2028}' => cell.arrow(true, window),
        '\u{a0}' | '\u{2003}' => {
            let radius = 1.5 * s;
            let rect = Bounds::new(
                point(
                    px(cell.x + cell.width / 2. - radius),
                    px(cell.center - radius),
                ),
                size(px(2. * radius), px(2. * radius)),
            );
            crate::transform::fill_rect(window, rect, Corners::all(px(radius)), color);
        }
        _ => {
            if let Some(rows) = mark.rows() {
                cell.label(rows, window, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;

    #[test]
    fn mark_support_keeps_control_characters_separate() {
        let mut values = Values::new();
        assert_eq!(support(&values, PROPERTY), Some(Ok(())));
        let mut set = |marks: &str| {
            values.insert(PROPERTY.to_owned(), RValue::Keyword(marks.to_owned()));
            support(&values, PROPERTY)
        };
        for marks in [
            "spaces",
            "spaces tabs separators",
            "line-breaks",
            "ignorables",
        ] {
            assert_eq!(set(marks), Some(Ok(())));
        }
        assert!(matches!(set("spaces controls"), Some(Err(_))));
        assert_eq!(support(&values, "tabStops"), None);
    }
}
