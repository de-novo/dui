//! The edges of a plane that crosses another one. Chrome draws such a plane in parts, and
//! antialiases no edge of a part: a pixel is inside when its middle is (measured in Chrome 161
//! with two boxes turned by 45 and -45 degrees). The plane that cuts it keeps soft edges.

use super::clip_polygons::area;

type Point = (f64, f64);

/// The pixels with their middle inside a convex polygon, as rectangles over whole pixels.
/// `scale` is the number of device pixels in one unit.
pub(super) fn whole_pixels(polygon: &[Point], scale: f64) -> Vec<Vec<Point>> {
    if area(polygon).abs() < 1e-9 {
        return Vec::new();
    }
    let ys = polygon.iter().map(|point| point.1 * scale);
    let (top, bottom) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(top, bottom), y| {
        (top.min(y), bottom.max(y))
    });
    let mut parts: Vec<(f64, f64, f64, f64)> = Vec::new();
    for row in first_middle(top)..first_middle(bottom) {
        let row = f64::from(row);
        let Some((left, right)) = across(polygon, (row + 0.5) / scale) else {
            continue;
        };
        let edge = |x: f64| f64::from(first_middle(x * scale));
        let (left, right) = (edge(left), edge(right));
        match parts.last_mut() {
            _ if left >= right => {}
            Some(part) if part.0 == left && part.2 == right && part.3 == row => part.3 += 1.0,
            _ => parts.push((left, row, right, row + 1.0)),
        }
    }
    (parts.into_iter())
        .map(|(left, top, right, bottom)| {
            [(left, top), (right, top), (right, bottom), (left, bottom)]
                .map(|(x, y)| (x / scale, y / scale))
                .to_vec()
        })
        .collect()
}

/// The first pixel whose middle is at `edge` or after it.
fn first_middle(edge: f64) -> i32 {
    (edge - 0.5).ceil() as i32
}

/// Where a line at `y` enters and leaves the polygon.
fn across(polygon: &[Point], y: f64) -> Option<(f64, f64)> {
    let ends = polygon.iter().zip(polygon.iter().cycle().skip(1));
    let crossed = ends.filter(|(a, b)| (a.1 <= y) != (b.1 <= y));
    crossed
        .map(|(a, b)| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
        .fold(None, |range, x| {
            let (left, right) = range.unwrap_or((x, x));
            Some((x.min(left), x.max(right)))
        })
}

#[cfg(test)]
mod tests {
    use super::whole_pixels;

    fn rectangle(left: f64, top: f64, right: f64, bottom: f64) -> Vec<(f64, f64)> {
        vec![(left, top), (right, top), (right, bottom), (left, bottom)]
    }

    #[test]
    fn a_part_covers_the_pixels_with_their_middle_inside() {
        // The left edge of the crossing planes at 24.645 leaves its pixel white in Chrome.
        let shown = whole_pixels(&rectangle(24.645, 5.2, 60.4, 9.6), 1.0);
        assert_eq!(shown, [rectangle(25.0, 5.0, 60.0, 10.0)]);
        // At two device pixels a unit the pixel from 24.5 to 25 has its middle inside.
        let shown = whole_pixels(&rectangle(24.645, 5.2, 60.4, 9.6), 2.0);
        assert_eq!(shown, [rectangle(24.5, 5.0, 60.5, 9.5)]);
    }

    #[test]
    fn a_slanted_edge_goes_in_steps_and_nothing_has_no_pixels() {
        let shown = whole_pixels(&[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)], 1.0);
        let widths = shown.iter().map(|part| part[1].0).collect::<Vec<_>>();
        assert_eq!(widths, [3.0, 2.0, 1.0]);
        assert!(whole_pixels(&[(1.0, 1.0), (9.0, 1.0)], 1.0).is_empty());
        assert!(whole_pixels(&rectangle(1.6, 0.0, 2.4, 9.0), 1.0).is_empty());
    }
}
