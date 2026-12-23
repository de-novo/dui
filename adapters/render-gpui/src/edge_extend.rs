//! The outermost pixels of a box repeated past its edges (source model §6, `edgeExtend`), as
//! Android extends a window that slides away from the edge of the screen.
use crate::raster::Raster;
use gpui::{Bounds, Pixels};

/// For each of the `length` pixels from `first` the pixel that it shows, when the box lies from
/// `start` to `end` and reaches `before` and `after` further. The rest stays as it is.
fn line(
    first: i32,
    length: i32,
    (start, end): (f64, f64),
    [before, after]: [f64; 2],
) -> Vec<Option<i32>> {
    let place = |at: f64| at.round() as i32 - first;
    let (low, high) = (place(start), place(end) - 1);
    let (least, most) = (place(start - before), place(end + after) - 1);
    let shows = |at| (least..=most).contains(&at) && low <= high;
    (0..length)
        .map(|at| shows(at).then(|| at.clamp(low, high).clamp(0, length - 1)))
        .collect()
}

/// Repeats the edges of `frame` outward by `[left, top, right, bottom]` device pixels.
pub(crate) fn apply(raster: &mut Raster, frame: Bounds<Pixels>, sides: [f32; 4]) {
    let (left, top) = raster.device(f32::from(frame.left()), f32::from(frame.top()));
    let (right, bottom) = raster.device(f32::from(frame.right()), f32::from(frame.bottom()));
    let [before, above, after, below] = sides.map(f64::from);
    let columns = line(raster.left, raster.width, (left, right), [before, after]);
    let rows = line(raster.top, raster.height, (top, bottom), [above, below]);
    let from = raster.pixels.clone();
    let width = raster.width as usize;
    for (into, row) in raster.pixels.chunks_exact_mut(width).zip(&rows) {
        let Some(row) = *row else { continue };
        for (into, column) in into.iter_mut().zip(&columns) {
            if let Some(column) = *column {
                *into = from[row as usize * width + column as usize];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    #[test]
    fn the_last_pixels_go_on_past_the_edges_that_are_extended() {
        let bounds = |x: f32, y: f32, width: f32, height: f32| Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        };
        let mut raster = Raster::new(bounds(0.0, 0.0, 10.0, 10.0), 1.0).expect("a raster");
        // The box from 3 to 7 has the colour of its column and row.
        for row in 3..7 {
            for column in 3..7 {
                raster.pixels[row * 10 + column] = [column as f32, row as f32, 0.0, 1.0];
            }
        }
        apply(
            &mut raster,
            bounds(3.0, 3.0, 4.0, 4.0),
            [2.0, 0.0, 3.0, 1.0],
        );
        let shown = |column: usize, row: usize| {
            let [red, green, _, alpha] = raster.pixels[row * 10 + column];
            (alpha > 0.0).then_some((red as usize, green as usize))
        };
        assert_eq!(
            [shown(0, 5), shown(1, 5), shown(4, 5)],
            [None, Some((3, 5)), Some((4, 5))]
        );
        assert_eq!(
            [shown(9, 5), shown(4, 7), shown(4, 8)],
            [Some((6, 5)), Some((4, 6)), None]
        );
        // Between two extended edges the corner pixel goes on.
        assert_eq!([shown(9, 7), shown(4, 2)], [Some((6, 6)), None]);
    }
}
