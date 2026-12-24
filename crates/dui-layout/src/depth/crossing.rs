//! Planes of one 3D rendering context that cross inside their overlap (CSS Transforms 2 §6).
//!
//! Two planes in 3D meet along a line, and the projection of that line is a line on the
//! screen: on one side of it the first plane is nearer, on the other side the second. Chrome
//! draws each side in its own depth order. Here the later of two crossing planes is cut
//! along that line into two convex pieces, and the pieces are ordered like planes. Cutting
//! repeats until no two pieces cross.

use super::{Point, Projected, area, clip};

/// The most pieces a context is cut into before it is reported instead.
const MOST_PIECES: usize = 64;

/// A line on the screen through two points.
type Line = (Point, Point);

/// A convex part of one plane, as seen on the screen.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    /// The index of its plane.
    pub plane: usize,
    /// Its outline in the coordinates of the context; empty for a plane that paints nothing.
    pub polygon: Vec<Point>,
    /// The piece is the whole plane.
    pub whole: bool,
}

/// The planes cut where they cross, in the given order; the pieces of a plane follow one
/// another.
pub(crate) fn split(projected: &[Option<Projected>]) -> Result<Vec<Piece>, String> {
    let mut pieces: Vec<Piece> = projected
        .iter()
        .enumerate()
        .map(|(plane, shown)| Piece {
            plane,
            polygon: shown
                .as_ref()
                .map_or_else(Vec::new, |shown| shown.quad.to_vec()),
            whole: true,
        })
        .collect();
    while let Some((index, line)) = crossing(&pieces, projected)? {
        if pieces.len() >= MOST_PIECES {
            return Err("planes cross too often to be cut".into());
        }
        let piece = pieces.remove(index);
        let halves = [true, false].map(|left| Piece {
            plane: piece.plane,
            polygon: half(&piece.polygon, line, left),
            whole: false,
        });
        for (offset, half) in halves.into_iter().enumerate() {
            pieces.insert(index + offset, half);
        }
    }
    Ok(pieces)
}

/// The first piece that another piece crosses, and the screen line where they meet.
fn crossing(
    pieces: &[Piece],
    projected: &[Option<Projected>],
) -> Result<Option<(usize, Line)>, String> {
    for (i, a) in pieces.iter().enumerate() {
        for (j, b) in pieces.iter().enumerate().skip(i + 1) {
            let (Some(pa), Some(pb)) = (&projected[a.plane], &projected[b.plane]) else {
                continue;
            };
            if a.plane == b.plane || pa.empty || pb.empty {
                continue;
            }
            let overlap = clip(&a.polygon, &b.polygon);
            if area(&overlap).abs() <= 1e-6 {
                continue;
            }
            let (front, behind) = super::sides(pa, pb, &overlap)?;
            if front && behind {
                let line = meeting_line(pa, pb, &overlap).ok_or("two planes intersect")?;
                return Ok(Some((j, line)));
            }
        }
    }
    Ok(None)
}

/// Whether `a` is nearer the viewer than `b` at the screen point `point`; `None` where they
/// are at one depth.
pub(super) fn depth_sign(
    a: &Projected,
    b: &Projected,
    point: Point,
) -> Result<Option<bool>, String> {
    let (Some(da), Some(db)) = (a.depth(point), b.depth(point)) else {
        return Err("a plane is seen edge-on".into());
    };
    let tolerance = 1e-6 * (1.0 + da.abs().max(db.abs()));
    Ok(if da - db > tolerance {
        Some(true)
    } else if db - da > tolerance {
        Some(false)
    } else {
        None
    })
}

/// Two points of the screen line where `a` and `b` are at one depth, found on the edges of
/// `overlap` whose ends lie on either side of it.
fn meeting_line(a: &Projected, b: &Projected, overlap: &[Point]) -> Option<Line> {
    let difference = |point: Point| Some(a.depth(point)? - b.depth(point)?);
    let mut points: Vec<Point> = Vec::new();
    for (index, &p) in overlap.iter().enumerate() {
        let q = overlap[(index + 1) % overlap.len()];
        let (dp, dq) = (difference(p)?, difference(q)?);
        if dp == 0.0 {
            points.push(p);
        } else if dp.signum() != dq.signum() && dq != 0.0 {
            points.push(root(p, q, dp, &difference)?);
        }
    }
    let first = *points.first()?;
    let far = points
        .iter()
        .copied()
        .max_by(|x, y| distance(first, *x).total_cmp(&distance(first, *y)))?;
    (distance(first, far) > 1e-9).then_some((first, far))
}

/// The point between `p` and `q` where `difference` changes sign. Under perspective the
/// difference is not linear along the edge, so it is bisected.
fn root(p: Point, q: Point, at_p: f64, difference: &dyn Fn(Point) -> Option<f64>) -> Option<Point> {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        let at = (p.0 + (q.0 - p.0) * middle, p.1 + (q.1 - p.1) * middle);
        if difference(at)?.signum() == at_p.signum() {
            low = middle;
        } else {
            high = middle;
        }
    }
    let t = (low + high) / 2.0;
    Some((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t))
}

fn distance(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The part of a convex polygon on the left of the line from `line.0` to `line.1`, or on its
/// right (Sutherland–Hodgman with one edge).
fn half(polygon: &[Point], (a, b): Line, left: bool) -> Vec<Point> {
    let side = |p: Point| {
        let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        if left { cross } else { -cross }
    };
    let mut out = Vec::new();
    for (index, &p) in polygon.iter().enumerate() {
        let q = polygon[(index + 1) % polygon.len()];
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            let t = sp / (sp - sq);
            out.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_is_halved_along_a_line() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let line = ((4.0, -1.0), (4.0, 11.0));
        let left = half(&square, line, true);
        let right = half(&square, line, false);
        // With y down, the left of a line going down is the side of smaller x.
        assert!((area(&left).abs() - 40.0).abs() < 1e-9, "{left:?}");
        assert!((area(&right).abs() - 60.0).abs() < 1e-9, "{right:?}");
    }
}
