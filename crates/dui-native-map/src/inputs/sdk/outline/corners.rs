//! The path starts halfway along the straight part of the right edge.
//! Changing that start changes the path that a trim operation selects.
//! Control points come from fixtures/native-corners.
use crate::drawing::geometry::QUARTER_HANDLE;
use crate::drawing::shapes::{Radius, Rect};
use dui_core::source_model::DrawSegment as S;

const FULL: f64 = 1.528665;

fn controls(side: f64, own: f64, next: f64) -> [f64; 3] {
    let reach = (side / (own + next)).clamp(1., FULL);
    let room = (reach - 1.) / (FULL - 1.);
    [reach, 0.96 + 0.12849 * room, 0.82 + 0.048407 * room]
}

fn points(rect: Rect, r: [Radius; 4], i: usize, continuous: bool) -> Vec<[f64; 2]> {
    let Radius { x: rx, y: ry } = r[i];
    let (x, y, dx, dy) = rect.corner(i);
    if rx <= 0. || ry <= 0. {
        return vec![[x, y]];
    }
    let mut pts = if continuous {
        let [a, b, c] = controls(rect.right - rect.left, rx, r[i ^ 1].x);
        let [d, e, f] = controls(rect.bottom - rect.top, ry, r[i ^ 3].y);
        vec![
            [0., d],
            [0., e],
            [0., f],
            [0.074911, 0.631494],
            [0.16906, 0.372824],
            [0.372824, 0.16906],
            [0.631494, 0.074911],
            [c, 0.],
            [b, 0.],
            [a, 0.],
        ]
    } else {
        let q = 1. - QUARTER_HANDLE;
        vec![[0., 1.], [0., q], [q, 0.], [1., 0.]]
    };
    if dx != dy {
        pts.reverse();
    }
    pts.into_iter()
        .map(|[a, b]| [x + dx * rx * a, y + dy * ry * b])
        .collect()
}

pub(crate) fn segments(rect: Rect, radii: [Radius; 4], continuous: bool) -> Vec<S> {
    let corners = [2, 3, 0, 1].map(|i| points(rect, radii, i, continuous));
    let y = (corners[3][corners[3].len() - 1][1] + corners[0][0][1]) / 2.;
    let mut path = vec![S::Move { x: rect.right, y }];
    for corner in corners {
        let [x, y] = corner[0];
        path.push(S::Line { x, y });
        for cubic in corner[1..].as_chunks::<3>().0 {
            let [x1, y1] = cubic[0];
            let [x2, y2] = cubic[1];
            let [x, y] = cubic[2];
            path.push(S::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            });
        }
    }
    path.push(S::Close);
    path
}
