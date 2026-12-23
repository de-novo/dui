//! `textExclusion`: an area inside a box that its text flows around (AppKit and UIKit
//! `NSTextContainer.exclusionPaths`).
//!
//! The rules are those of TextKit on macOS 26. A line is divided into the pieces that the
//! area leaves free over the whole height of the line, and the text fills them one after
//! the other. A piece in which the next word does not fit stays empty, and a forced break
//! goes on in the next piece. The pieces of a line share their top, and the next line starts
//! below the highest one. A line without a free piece starts where the area ends.

use crate::{engine::style_values::keyword, style::ComputedStyle};
use dui_core::source_model as sm;

type Point = (f64, f64);

/// The area, in pixels from the content box.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::engine) struct Exclusion {
    edges: Vec<(Point, Point)>,
    even_odd: bool,
    /// The text runs from the right, so the pieces are filled from the right too.
    from_right: bool,
}

/// A free part of a line: where it starts and how wide it is.
pub(in crate::engine) type Piece = (f64, f64);

impl Exclusion {
    pub(in crate::engine) fn of(style: &ComputedStyle) -> Option<Self> {
        let value = style.values.get(&sm::StyleProperty::TextExclusion)?;
        let sm::StyleValue::ClipShape { clips } = value else {
            return None;
        };
        let [sm::ClipShapeClip { shape, .. }] = clips.as_slice() else {
            return None;
        };
        let sm::ClipShape::Path(path) = shape else {
            return None;
        };
        let edges = crate::motion::path_outline(&path.path.segments, (0.0, 0.0));
        (!edges.is_empty()).then(|| Self {
            edges,
            even_odd: path.path.fill_rule == Some(sm::ClipShapeFillRule::Evenodd),
            from_right: keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl"),
        })
    }

    /// The heights at which the outline has a corner, from the top.
    fn corners(&self) -> Vec<f64> {
        let mut corners: Vec<f64> = self.edges.iter().map(|edge| edge.0.1).collect();
        corners.sort_by(f64::total_cmp);
        corners.dedup();
        corners
    }

    /// The parts of the band from `top` to `bottom` that the area covers, from the left.
    fn covered(&self, top: f64, bottom: f64) -> Vec<(f64, f64)> {
        // Between two of these heights every edge runs straight.
        let mut heights = vec![top];
        heights.extend(
            self.corners()
                .into_iter()
                .filter(|y| *y > top && *y < bottom),
        );
        heights.push(bottom);
        let mut covered: Vec<(f64, f64)> = heights
            .windows(2)
            .filter(|pair| pair[1] > pair[0])
            .flat_map(|pair| self.between(pair[0], pair[1]))
            .collect();
        covered.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f64, f64)> = Vec::new();
        for (low, high) in covered {
            match merged.last_mut() {
                Some(last) if low <= last.1 => last.1 = last.1.max(high),
                _ => merged.push((low, high)),
            }
        }
        merged
    }

    /// The covered parts of a band without a corner inside it.
    fn between(&self, top: f64, bottom: f64) -> Vec<(f64, f64)> {
        let middle = f64::midpoint(top, bottom);
        let mut crossings: Vec<(f64, i32, f64, f64)> = self
            .edges
            .iter()
            .filter(|(a, b)| a.1.min(b.1) < middle && a.1.max(b.1) > middle)
            .map(|(a, b)| {
                let at = |y: f64| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1);
                let (over, under) = (at(top), at(bottom));
                let turn = if b.1 > a.1 { 1 } else { -1 };
                (at(middle), turn, over.min(under), over.max(under))
            })
            .collect();
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut parts = Vec::new();
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            let inside = if self.even_odd {
                winding % 2 != 0
            } else {
                winding != 0
            };
            if inside {
                parts.push((pair[0].2.min(pair[1].2), pair[0].3.max(pair[1].3)));
            }
        }
        parts
    }

    /// The free pieces of the line from `top` to `bottom`, in the order the text fills them.
    pub(in crate::engine) fn pieces(&self, width: f64, top: f64, bottom: f64) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut from = 0.0;
        for (low, high) in self.covered(top, bottom) {
            if low.min(width) > from {
                pieces.push((from, low.min(width) - from));
            }
            from = high.max(from);
        }
        if width > from || pieces.is_empty() && from <= 0.0 {
            pieces.push((from, width - from));
        }
        if self.from_right {
            pieces.reverse();
        }
        pieces
    }

    /// The next height below `top` at which more of a line may be free.
    pub(in crate::engine) fn below(&self, top: f64) -> Option<f64> {
        self.corners().into_iter().find(|y| *y > top + 1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Vec<(Point, Point)> {
        let (right, bottom) = (x + width, y + height);
        let corners = [(x, y), (right, y), (right, bottom), (x, bottom)];
        let next = corners.into_iter().cycle().skip(1);
        corners.into_iter().zip(next).collect()
    }

    fn area(edges: Vec<(Point, Point)>, even_odd: bool) -> Exclusion {
        Exclusion {
            edges,
            even_odd,
            from_right: false,
        }
    }

    #[test]
    fn a_line_is_free_beside_and_inside_the_area() {
        let ring = [
            rect(30.0, 20.0, 140.0, 120.0),
            rect(50.0, 50.0, 100.0, 60.0),
        ]
        .concat();
        let ring = |even_odd| area(ring.clone(), even_odd);
        let sides = [(0.0, 30.0), (170.0, 30.0)];
        assert_eq!(ring(true).pieces(200.0, 48.0, 72.0), sides);
        assert_eq!(
            ring(true).pieces(200.0, 72.0, 96.0),
            [(0.0, 30.0), (50.0, 100.0), (170.0, 30.0)]
        );
        assert_eq!(ring(false).pieces(200.0, 72.0, 96.0), sides);
        assert_eq!(ring(true).pieces(200.0, 144.0, 168.0), [(0.0, 200.0)]);
        // A line that only touches the area is not divided.
        assert_eq!(ring(true).pieces(200.0, 0.0, 20.0), [(0.0, 200.0)]);
    }

    #[test]
    fn a_covered_line_has_no_piece_and_a_slope_counts_where_it_is_widest() {
        let full = area(rect(0.0, 30.0, 200.0, 37.0), false);
        assert!(full.pieces(200.0, 24.0, 48.0).is_empty());
        assert_eq!(full.below(24.0), Some(30.0));
        assert_eq!(full.below(30.0), Some(67.0));
        assert_eq!(full.below(67.0), None);
        let corners = [(100.0, 0.0), (140.0, 40.0), (60.0, 40.0)];
        let next = corners.into_iter().cycle().skip(1);
        let triangle = area(corners.into_iter().zip(next).collect(), false);
        assert_eq!(
            triangle.pieces(200.0, 0.0, 20.0),
            [(0.0, 80.0), (120.0, 80.0)]
        );
    }
}
