//! The arrow from one card of the map to another.

use gpui::{Bounds, PathBuilder, Pixels, Point, Window, point, px, rgb};

/// Paints an arrow between two card frames.
pub(super) fn paint(from: Bounds<Pixels>, to: Bounds<Pixels>, ink: u32, window: &mut Window) {
    let route = route(from, to);
    let [.., before, tip] = route[..] else {
        return;
    };
    let mut line = PathBuilder::stroke(px(1.5));
    line.move_to(route[0]);
    for &corner in &route[1..] {
        line.line_to(corner);
    }
    let head = (tip.x - before.x).clamp(px(-5.), px(5.));
    line.move_to(tip - point(head, px(4.)));
    line.line_to(tip);
    line.line_to(tip - point(head, px(-4.)));
    if let Ok(path) = line.build() {
        window.paint_path(path, rgb(ink));
    }
}

/// The corners of the arrow. Neighbours get a straight line. Any other arrow leaves to the right
/// and runs in the gutters above the row and beside the column, so it passes behind no card.
fn route(from: Bounds<Pixels>, to: Bounds<Pixels>) -> Vec<Point<Pixels>> {
    let width = from.size.width;
    let same_row = from.origin.y == to.origin.y;
    if same_row && (from.center().x - to.center().x).abs() < width * 1.9 {
        return if from.origin.x < to.origin.x {
            vec![from.right_center(), to.left_center()]
        } else {
            vec![from.left_center(), to.right_center()]
        };
    }
    let (start, end) = (from.right_center(), to.left_center());
    // Half of the gutter between two frames.
    let turn = (width * 0.09).min(px(20.));
    let lane = from.top() - turn.min(px(5.));
    vec![
        start,
        point(start.x + turn, start.y),
        point(start.x + turn, lane),
        point(end.x - turn, lane),
        point(end.x - turn, end.y),
        end,
    ]
}

#[cfg(test)]
mod tests {
    use super::route;
    use gpui::{Bounds, Pixels, point, px, size};

    /// The frame of a card in a map with a gutter of 22 between columns and 11 between rows.
    fn frame(column: usize, row: usize) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(142. * column as f32), px(277. * row as f32)),
            size: size(px(120.), px(266.)),
        }
    }

    #[test]
    fn neighbours_are_joined_by_a_straight_line() {
        let ahead = route(frame(1, 0), frame(2, 0));
        assert_eq!(
            ahead,
            [frame(1, 0).right_center(), frame(2, 0).left_center()]
        );
        let back = route(frame(2, 0), frame(1, 0));
        assert_eq!(
            back,
            [frame(2, 0).left_center(), frame(1, 0).right_center()]
        );
    }

    #[test]
    fn an_arrow_passes_behind_no_card() {
        for (from, to) in [
            ((1, 1), (5, 1)),
            ((5, 1), (1, 1)),
            ((0, 0), (1, 1)),
            ((3, 2), (3, 0)),
        ] {
            let corners = route(frame(from.0, from.1), frame(to.0, to.1));
            assert_eq!(corners[0], frame(from.0, from.1).right_center());
            assert_eq!(corners[5], frame(to.0, to.1).left_center());
            for pair in corners.windows(2) {
                let line = Bounds::from_corners(pair[0].min(&pair[1]), pair[0].max(&pair[1]));
                for column in 0..6 {
                    for row in 0..3 {
                        let inside = frame(column, row).dilate(px(-1.));
                        assert!(
                            !inside.intersects(&line),
                            "{from:?} {to:?} at {column},{row}"
                        );
                    }
                }
            }
        }
    }
}
