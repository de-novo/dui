//! The arrow from one card of the map to another.

use super::links::Evidence;
use gpui::{Bounds, PathBuilder, Pixels, Point, Window, point, px, rgb};

/// Paints an arrow between two card frames: dashed for a link that nobody followed. `anchor` is a
/// point that moves with the map, and `view` the part of it that shows.
pub(super) fn paint(
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    evidence: Evidence,
    (anchor, view): (Point<Pixels>, Bounds<Pixels>),
    ink: u32,
    window: &mut Window,
) {
    let route = route(from, to);
    let [.., before, tip] = route[..] else {
        return;
    };
    let mut line = PathBuilder::stroke(px(1.5));
    match evidence {
        Evidence::Observed => {
            line.move_to(route[0]);
            for &corner in &route[1..] {
                line.line_to(corner);
            }
        }
        Evidence::Discovered => {
            for (start, end) in dashes(&route, (5., 4.), anchor, view) {
                line.move_to(start);
                line.line_to(end);
            }
        }
    }
    let head = (tip.x - before.x).clamp(px(-5.), px(5.));
    line.move_to(tip - point(head, px(4.)));
    line.line_to(tip);
    line.line_to(tip - point(head, px(-4.)));
    if let Ok(path) = line.build() {
        window.paint_path(path, rgb(ink));
    }
}

/// The dashes of a line that runs along the axes, as far as `view` shows it. They lie at the same
/// distances from `anchor` on every line, so lines on each other do not fill each other's gaps.
pub fn dashes(
    corners: &[Point<Pixels>],
    (dash, gap): (f32, f32),
    anchor: Point<Pixels>,
    view: Bounds<Pixels>,
) -> Vec<(Point<Pixels>, Point<Pixels>)> {
    let step = dash + gap;
    let mut dashes = Vec::new();
    for pair in corners.windows(2) {
        let (low, high) = (pair[0].min(&pair[1]), pair[0].max(&pair[1]));
        let across = high.x - low.x >= high.y - low.y;
        let along = |at: Point<Pixels>| f32::from(if across { at.x } else { at.y });
        let zero = along(anchor);
        let start = along(low).max(along(view.origin)) - zero;
        let end = along(high).min(along(view.bottom_right())) - zero;
        let at = |along: f32| {
            let along = px(zero + along);
            if across {
                point(along, low.y)
            } else {
                point(low.x, along)
            }
        };
        let mut dash_start = (start / step).floor() * step;
        while dash_start < end {
            let (from, to) = (dash_start.max(start), (dash_start + dash).min(end));
            if from < to {
                dashes.push((at(from), at(to)));
            }
            dash_start += step;
        }
    }
    dashes
}

/// The corners of the arrow. Neighbours in a row get a straight line. Any other arrow leaves to the
/// right and arrives from the left, and between them it stays in the gutters, so it passes behind no
/// card. It turns on its way to the row of its end; only an end in the same row needs a detour.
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
    let gutter = end.x - start.x;
    if gutter > px(0.) && gutter < turn * 3. {
        let down = start.x + gutter / 2.;
        return vec![start, point(down, start.y), point(down, end.y), end];
    }
    let gap = turn.min(px(5.));
    let lane = if to.top() < from.top() {
        to.bottom() + gap
    } else {
        to.top() - gap
    };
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
    use super::{dashes, route};
    use gpui::{Bounds, Pixels, point, px, size};

    /// The frame of a card in a map with a gutter of 22 between columns and 11 between rows.
    fn frame(column: usize, row: usize) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(142. * column as f32), px(277. * row as f32)),
            size: size(px(120.), px(266.)),
        }
    }

    #[test]
    fn lines_on_each_other_have_their_dashes_at_the_same_places() {
        let at = |x: f32, y: f32| point(px(x), px(y));
        let view = Bounds::from_corners(at(0., 0.), at(100., 60.));
        let long = [at(-500., 20.), at(70., 20.), at(70., 900.)];
        let long = dashes(&long, (5., 4.), at(2., 3.), view);
        let short = [at(70., 20.), at(31., 20.)];
        let short = dashes(&short, (5., 4.), at(2., 3.), view);
        let whole = |(a, b): &&(_, _)| *b - *a == at(5., 0.);
        assert!(short.iter().filter(whole).count() > 2);
        assert!(short.iter().filter(whole).all(|dash| long.contains(dash)));
        for (start, end) in long {
            assert!(view.contains(&start) && end.x <= px(100.) && end.y <= px(60.));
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
            ((0, 0), (1, 2)),
            ((0, 2), (1, 0)),
            ((0, 0), (4, 2)),
            ((4, 0), (0, 2)),
            ((3, 2), (3, 0)),
        ] {
            let corners = route(frame(from.0, from.1), frame(to.0, to.1));
            let end = corners.last().copied();
            assert_eq!(corners[0], frame(from.0, from.1).right_center());
            assert_eq!(end, Some(frame(to.0, to.1).left_center()));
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

    #[test]
    fn an_arrow_to_another_row_never_goes_back() {
        for (from, to) in [((0, 0), (1, 1)), ((0, 0), (1, 2)), ((4, 0), (0, 2))] {
            let (from, to) = (frame(from.0, from.1), frame(to.0, to.1));
            assert!(
                route(from, to)
                    .windows(2)
                    .all(|pair| pair[0].y <= pair[1].y)
            );
            assert!(
                route(to, from)
                    .windows(2)
                    .all(|pair| pair[0].y >= pair[1].y)
            );
        }
        let to_the_next_column = route(frame(0, 0), frame(1, 1));
        assert_eq!(to_the_next_column.len(), 4);
    }
}
