//! The arrow from one card of the map to another.

use gpui::{Bounds, PathBuilder, Pixels, Point, Window, point, px, rgb};
use std::collections::BTreeMap;

/// Paints the arrow of a link that was followed.
pub(super) fn paint(from: Bounds<Pixels>, to: Bounds<Pixels>, ink: u32, window: &mut Window) {
    let route = route(from, to);
    let mut line = PathBuilder::stroke(px(1.5));
    line.move_to(route[0]);
    for &corner in &route[1..] {
        line.line_to(corner);
    }
    if let [.., before, tip] = route[..] {
        add_head(&mut line, before, tip);
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, rgb(ink));
    }
}

fn add_head(line: &mut PathBuilder, before: Point<Pixels>, tip: Point<Pixels>) {
    let head = (tip.x - before.x).clamp(px(-5.), px(5.));
    line.move_to(tip - point(head, px(4.)));
    line.line_to(tip);
    line.line_to(tip - point(head, px(-4.)));
}

/// The two ends of a straight line.
type Stretch = (Point<Pixels>, Point<Pixels>);

/// The dashed arrows of all links that nobody followed. A map of 40 screens can have a thousand of
/// them, and most lie on each other in the gutters. Each stretch is painted once: painting every
/// arrow by itself took seconds for one frame without a graphics card.
#[derive(Default)]
pub(super) struct Unfollowed {
    /// The stretches on each line along an axis, by its direction and its place across.
    lines: BTreeMap<(bool, i64), Vec<Stretch>>,
    /// The last two corners of each arrow, by the place of its tip and its direction.
    heads: BTreeMap<(i64, i64, bool), Stretch>,
}

impl Unfollowed {
    pub fn add(&mut self, from: Bounds<Pixels>, to: Bounds<Pixels>) {
        let route = route(from, to);
        for pair in route.windows(2) {
            let (low, high) = (pair[0].min(&pair[1]), pair[0].max(&pair[1]));
            let across = high.x - low.x >= high.y - low.y;
            let line = place(if across { low.y } else { low.x });
            let stretches = self.lines.entry((across, line)).or_default();
            stretches.push((low, high));
        }
        if let [.., before, tip] = route[..] {
            let key = (place(tip.x), place(tip.y), before.x < tip.x);
            self.heads.insert(key, (before, tip));
        }
    }

    /// The stretches without what lies on each other, as far as their lines cross `view`.
    fn joined(mut self, view: Bounds<Pixels>) -> Vec<Stretch> {
        let view = view.dilate(px(1.));
        let mut joined: Vec<Stretch> = Vec::new();
        for (&(across, _), stretches) in &mut self.lines {
            let along = |at: Point<Pixels>| if across { at.x } else { at.y };
            stretches.sort_by(|a, b| f32::from(along(a.0)).total_cmp(&f32::from(along(b.0))));
            let first = joined.len();
            for &(low, high) in &*stretches {
                match joined[first..].last_mut() {
                    Some((_, end)) if along(low) <= along(*end) => {
                        if along(high) > along(*end) {
                            *end = high;
                        }
                    }
                    _ => joined.push((low, high)),
                }
            }
        }
        joined.retain(|&(low, high)| view.intersects(&Bounds::from_corners(low, high)));
        joined
    }

    /// `anchor` is a point that moves with the map, and `view` the part of it that shows.
    pub fn paint(
        mut self,
        anchor: Point<Pixels>,
        view: Bounds<Pixels>,
        ink: u32,
        window: &mut Window,
    ) {
        let mut line = PathBuilder::stroke(px(1.5));
        let heads = std::mem::take(&mut self.heads);
        for (low, high) in self.joined(view) {
            for (start, end) in dashes(&[low, high], (5., 4.), anchor, view) {
                line.move_to(start);
                line.line_to(end);
            }
        }
        let near = view.dilate(px(6.));
        for (before, tip) in heads.into_values().filter(|(_, tip)| near.contains(tip)) {
            add_head(&mut line, before, tip);
        }
        if let Ok(path) = line.build() {
            window.paint_path(path, rgb(ink));
        }
    }
}

/// Lines closer than this are one line. The same gutter can differ by a rounding.
fn place(at: Pixels) -> i64 {
    (f32::from(at) * 16.).round() as i64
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
    use super::{Unfollowed, dashes, route};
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
    fn links_on_each_other_are_painted_once_in_the_same_places() {
        let at = |x: f32, y: f32| point(px(x), px(y));
        let view = Bounds::from_corners(at(0., 0.), at(900., 800.));
        let frames = || (0..24).map(|i| frame(i % 6, i / 6));
        let mut links = Unfollowed::default();
        let mut each = Vec::new();
        for from in frames() {
            for to in frames().filter(|to| *to != from) {
                links.add(from, to);
                each.extend(dashes(&route(from, to), (5., 4.), at(2., 3.), view));
            }
        }
        let mut once = Vec::new();
        for (low, high) in links.joined(view) {
            once.extend(dashes(&[low, high], (5., 4.), at(2., 3.), view));
        }
        assert!(
            once.len() * 10 < each.len(),
            "{} {}",
            once.len(),
            each.len()
        );
        // The points in the view that have ink, a quarter of a pixel apart. A line beside the view
        // is not painted any more.
        let ink = |dashes: &[(_, _)]| {
            let mut ink = std::collections::BTreeSet::new();
            for &(start, end) in dashes {
                let (start, end): (gpui::Point<Pixels>, gpui::Point<Pixels>) = (start, end);
                let steps = (f32::from(end.x - start.x) + f32::from(end.y - start.y)) * 4.;
                for step in 0..=steps.round() as i32 {
                    let part = step as f32 / steps.round().max(1.);
                    let spot = start + (end - start) * part;
                    if !view.contains(&spot) {
                        continue;
                    }
                    let round = |at: Pixels| (f32::from(at) * 4.).round() as i32;
                    ink.insert((round(spot.x), round(spot.y)));
                }
            }
            ink
        };
        let seen = |ink: &std::collections::BTreeSet<(i32, i32)>, &(x, y): &(i32, i32)| {
            (-1..=1).any(|dx| (-1..=1).any(|dy| ink.contains(&(x + dx, y + dy))))
        };
        let (each, once) = (ink(&each), ink(&once));
        assert!(each.iter().all(|spot| seen(&once, spot)));
        assert!(once.iter().all(|spot| seen(&each, spot)));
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
