//! Marks observed in the native text hosts. Spaces use the font's open box glyph
//! in the ordinary run. Other marks occupy their own layout fragment and keep the
//! source scalar, including tabs whose advance is decided by the paragraph.
use super::{
    borders::fill_polygons,
    style_values::{Values, keyword},
    text_runs::styled_runs,
};
use dui_layout::{BoxNode, TextLineFragment, invisible_marks::VisibleMark};
use gpui::{App, Hsla, Window, point, px};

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
    fn ink_height(&self) -> f32 {
        0.65943 * self.em + 6. * self.stroke
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, window: &mut Window) {
        if w > 0. && h > 0. {
            // Quad edges snap to device pixels. These strokes are often less than
            // a pixel wide, so keep the fractional coverage of the whole contour.
            let points =
                [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|(x, y)| point(px(x), px(y)));
            fill_polygons(&[points.to_vec()], self.color, window);
        }
    }

    // Both arrows span the middle three fifths of the cell. At all five sizes
    // the U+2028 shaft sits 0.157 em below the center. Its upright reaches
    // 17% of the ink height above the center, also in the other two faces.
    fn arrow(&self, returns: bool, window: &mut Window) {
        let s = self.stroke;
        let left = self.x + self.width * 0.2;
        let right = self.x + self.width * 0.8;
        let (tip, tail, y, direction) = if returns {
            (left, right, self.center + 0.157 * self.em, 1.)
        } else {
            (right, left, self.center, -1.)
        };
        let base = tip + direction * (8. * s).min((right - left) * 2. / 3.);
        self.rect(base.min(tail), y - s / 2., (base - tail).abs(), s, window);
        if returns {
            let top = self.center - 0.17 * self.ink_height();
            self.rect(tail - s / 2., top, s, y + s / 2. - top, window);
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
        let height = self.ink_height();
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
        // Each letter occupies one column with one stroke between adjacent
        // columns. The label's advance must never change the surrounding text.
        let column = (width - 3. * s) / rows.0.len() as f32;
        for (index, text) in [rows.0, rows.1].into_iter().enumerate() {
            let center = self.center + if index == 0 { -offset } else { offset };
            let baseline = px(center + (height - 4. * s) / 4.);
            for (i, ch) in text.char_indices() {
                let letter = ch.to_string();
                let mut runs = styled_runs(window.text_system(), &letter, &style, false);
                for run in &mut runs {
                    run.color = self.color;
                }
                let line = window.text_system().shape_line(
                    letter.into(),
                    px(style.font.size as f32),
                    &runs,
                    None,
                );
                let middle = left + 1.5 * s + (i as f32 + 0.5) * column;
                crate::transform::line(
                    &line,
                    point(px(middle) - line.width / 2., baseline - line.ascent),
                    line.ascent + line.descent,
                    self.color,
                    window,
                    cx,
                );
            }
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
            // A single contour avoids overlapping the two arc ends at small sizes.
            let center = point(px(cell.x + cell.width / 2.), px(cell.center));
            fill_polygons(
                &[super::line_pattern::round_dot(center, 1.5 * s)],
                color,
                window,
            );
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
