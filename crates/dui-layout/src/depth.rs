//! Back-to-front order of the planes of one 3D rendering context (CSS Transforms 2 §6).
//!
//! Planes that share a 3D rendering context are painted by depth, not in tree order.
//! Where two planes overlap on screen, the one nearer the viewer at the overlap is
//! painted later. The difference of their depths changes sign only across the projected
//! line where the planes meet, so the overlap, a convex polygon, is on one side of that
//! line exactly when every corner of it is: the corners decide. Planes that meet inside
//! their overlap are cut along that line, as Chrome draws them (see [`crossing`]); the
//! parts are ordered like planes. Overlaps that form a cycle have no back-to-front order;
//! they are reported and keep the usual paint order. A plane seen edge-on, or one that
//! hides the back face it shows, paints nothing and orders nothing.

mod crossing;
pub(crate) mod empty;

use crate::transform::{Matrix4, plane};

/// One plane: a box and the content flattened into it.
#[derive(Clone, Debug)]
pub(crate) struct Plane {
    pub id: String,
    /// The box's matrix inside the 3D rendering context.
    pub context: Matrix4,
    /// The painted extent in layout page coordinates: left, top, right, bottom.
    pub extent: (f64, f64, f64, f64),
    /// The plane faces away and hides its back; planes inside it can still face the viewer.
    pub hidden: bool,
    /// The box draws nothing, so it cuts no plane that it crosses.
    pub empty: bool,
    /// The plane this one is directly inside, as an index in its scene. The root names itself.
    pub parent: usize,
    /// The place among the planes of the same parent, before tree order.
    pub z: f64,
}

impl Plane {
    /// Whether anything of the plane itself can be seen: it shows a face and is not edge-on.
    pub(crate) fn paints(&self) -> bool {
        !self.hidden && invert(&plane(&self.context)).is_some()
    }
}

/// The planes of one 3D rendering context, in tree order. The first is its root.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scene {
    pub planes: Vec<Plane>,
    /// The map from the coordinates of the context onto the painted page: the page plane of
    /// the root's parent. `None` is the identity.
    pub page: Option<crate::transform::Homography>,
}

impl Scene {
    /// The planes in the order they are painted without depth. Every box in a 3D rendering
    /// context is a stacking context, so a plane comes before the planes inside it, and
    /// siblings follow `zIndex`, then tree order (CSS 2.2 Appendix E).
    pub(crate) fn in_paint_order(&self) -> Vec<&Plane> {
        fn visit<'a>(planes: &'a [Plane], index: usize, out: &mut Vec<&'a Plane>) {
            out.push(&planes[index]);
            let mut inside: Vec<usize> = (index + 1..planes.len())
                .filter(|&other| planes[other].parent == index)
                .collect();
            inside.sort_by(|&a, &b| planes[a].z.total_cmp(&planes[b].z));
            for other in inside {
                visit(planes, other, out);
            }
        }
        let mut out = Vec::with_capacity(self.planes.len());
        if !self.planes.is_empty() {
            visit(&self.planes, 0, &mut out);
        }
        out
    }
}

pub(crate) type Point = (f64, f64);

/// One pass of a plane in back-to-front order: the plane, and the part of the screen it
/// paints in when it was cut where it crosses another plane.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    pub plane: usize,
    /// A convex polygon in the coordinates of the context, or `None` for the whole plane.
    pub clip: Option<Vec<Point>>,
}

/// The passes of the planes in back-to-front paint order. Planes that depth does not order
/// keep the order they are given in. A plane that paints nothing has a place too, which
/// nothing depends on.
pub(crate) fn order(planes: &[&Plane]) -> Result<Vec<Part>, String> {
    let projected: Vec<Option<Projected>> = planes
        .iter()
        .map(|plane| match plane.paints() {
            true => Projected::of(plane).map(Some),
            false => Some(None),
        })
        .collect::<Option<_>>()
        .ok_or("a plane reaches behind the viewer")?;
    let pieces = crossing::split(&projected)?;
    let order = back_to_front(&pieces, &projected)?;
    Ok(order
        .into_iter()
        .map(|index| {
            let piece = &pieces[index];
            Part {
                plane: piece.plane,
                clip: (!piece.whole).then(|| piece.polygon.clone()),
            }
        })
        .collect())
}

/// The order of the pieces, back to front, from which of every two overlapping pieces is
/// nearer.
fn back_to_front(
    pieces: &[crossing::Piece],
    projected: &[Option<Projected>],
) -> Result<Vec<usize>, String> {
    let count = pieces.len();
    // `before[i]` lists the pieces that are painted before piece `i`.
    let mut before = vec![Vec::new(); count];
    for i in 0..count {
        for j in i + 1..count {
            let (a, b) = (&pieces[i], &pieces[j]);
            let (Some(pa), Some(pb)) = (&projected[a.plane], &projected[b.plane]) else {
                continue;
            };
            if a.plane == b.plane {
                continue;
            }
            match nearer(pa, &a.polygon, pb, &b.polygon)? {
                Some(true) => before[i].push(j),
                Some(false) => before[j].push(i),
                None => {}
            }
        }
    }
    // Kahn's order, taking the earliest given plane whenever several are free.
    let mut waiting: Vec<usize> = before.iter().map(Vec::len).collect();
    let mut after = vec![Vec::new(); count];
    for (plane, earlier) in before.iter().enumerate() {
        for &other in earlier {
            after[other].push(plane);
        }
    }
    let mut done = vec![false; count];
    let mut out = Vec::with_capacity(count);
    while out.len() < count {
        let next = (0..count)
            .find(|&plane| !done[plane] && waiting[plane] == 0)
            .ok_or("planes overlap in a cycle")?;
        done[next] = true;
        out.push(next);
        for &later in &after[next] {
            waiting[later] -= 1;
        }
    }
    Ok(out)
}

struct Projected {
    quad: [Point; 4],
    /// Screen to layout page coordinates on the plane.
    inverse: [[f64; 3]; 3],
    context: Matrix4,
    empty: bool,
}

impl Projected {
    fn of(plane_: &Plane) -> Option<Self> {
        let (l, t, r, b) = plane_.extent;
        let m = &plane_.context;
        let mut quad = [(0.0, 0.0); 4];
        for (slot, (x, y)) in quad.iter_mut().zip([(l, t), (r, t), (r, b), (l, b)]) {
            let w = m[3][0] * x + m[3][1] * y + m[3][3];
            if w <= 1e-9 {
                return None;
            }
            *slot = (
                (m[0][0] * x + m[0][1] * y + m[0][3]) / w,
                (m[1][0] * x + m[1][1] * y + m[1][3]) / w,
            );
        }
        Some(Self {
            quad,
            inverse: invert(&plane(m))?,
            context: *m,
            empty: plane_.empty,
        })
    }

    /// The depth toward the viewer of the plane point seen at `point`.
    fn depth(&self, point: Point) -> Option<f64> {
        let h = &self.inverse;
        let w = h[2][0] * point.0 + h[2][1] * point.1 + h[2][2];
        if w.abs() <= 1e-12 {
            return None;
        }
        let x = (h[0][0] * point.0 + h[0][1] * point.1 + h[0][2]) / w;
        let y = (h[1][0] * point.0 + h[1][1] * point.1 + h[1][2]) / w;
        let m = &self.context;
        let depth_w = m[3][0] * x + m[3][1] * y + m[3][3];
        (depth_w > 1e-12).then(|| (m[2][0] * x + m[2][1] * y + m[2][3]) / depth_w)
    }
}

/// Whether the part `a_shown` of `a` is nearer the viewer than the part `b_shown` of `b`
/// where they overlap; `None` when they do not overlap or lie in one plane there.
fn nearer(
    a: &Projected,
    a_shown: &[Point],
    b: &Projected,
    b_shown: &[Point],
) -> Result<Option<bool>, String> {
    let overlap = clip(a_shown, b_shown);
    if area(&overlap).abs() <= 1e-6 {
        return Ok(None);
    }
    let (front, behind) = sides(a, b, &overlap)?;
    match (front, behind) {
        (true, true) if a.empty || b.empty => Ok(None),
        (true, true) => Err("two planes intersect".into()),
        (true, false) => Ok(Some(true)),
        (false, true) => Ok(Some(false)),
        (false, false) => Ok(None),
    }
}

/// Whether `a` is in front of `b` at some corner of `overlap`, and whether behind it at
/// some corner.
fn sides(a: &Projected, b: &Projected, overlap: &[Point]) -> Result<(bool, bool), String> {
    let (mut front, mut behind) = (false, false);
    for point in overlap {
        match crossing::depth_sign(a, b, *point)? {
            Some(true) => front = true,
            Some(false) => behind = true,
            None => {}
        }
    }
    Ok((front, behind))
}

fn area(polygon: &[Point]) -> f64 {
    let mut sum = 0.0;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        sum += a.0 * b.1 - b.0 * a.1;
    }
    sum / 2.0
}

/// The intersection of two convex polygons (Sutherland–Hodgman).
fn clip(subject: &[Point], window: &[Point]) -> Vec<Point> {
    let orientation = area(window).signum();
    if orientation == 0.0 {
        return Vec::new();
    }
    let inside = |a: Point, b: Point, p: Point| {
        orientation * ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) >= 0.0
    };
    let mut output = subject.to_vec();
    for (index, &a) in window.iter().enumerate() {
        let b = window[(index + 1) % window.len()];
        let input = std::mem::take(&mut output);
        for (k, &p) in input.iter().enumerate() {
            let q = input[(k + 1) % input.len()];
            let (p_in, q_in) = (inside(a, b, p), inside(a, b, q));
            if p_in {
                output.push(p);
            }
            if p_in != q_in {
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                let denominator = dx * ey - dy * ex;
                if denominator.abs() > 1e-12 {
                    let t = ((a.0 - p.0) * ey - (a.1 - p.1) * ex) / denominator;
                    output.push((p.0 + t * dx, p.1 + t * dy));
                }
            }
        }
        if output.is_empty() {
            break;
        }
    }
    output
}

fn invert(m: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let cofactor =
        |r0: usize, r1: usize, c0: usize, c1: usize| m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0];
    let adjugate = [
        [
            cofactor(1, 2, 1, 2),
            -cofactor(0, 2, 1, 2),
            cofactor(0, 1, 1, 2),
        ],
        [
            -cofactor(1, 2, 0, 2),
            cofactor(0, 2, 0, 2),
            -cofactor(0, 1, 0, 2),
        ],
        [
            cofactor(1, 2, 0, 1),
            -cofactor(0, 2, 0, 1),
            cofactor(0, 1, 0, 1),
        ],
    ];
    let determinant =
        m[0][0] * adjugate[0][0] + m[0][1] * adjugate[1][0] + m[0][2] * adjugate[2][0];
    if determinant.abs() <= 1e-12 || !determinant.is_finite() {
        return None;
    }
    Some(adjugate.map(|row| row.map(|value| value / determinant)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::{IDENTITY, multiply, translation};

    fn plane_at(id: &str, depth: f64, extent: (f64, f64, f64, f64)) -> Plane {
        Plane {
            id: id.into(),
            context: translation(0.0, 0.0, depth),
            extent,
            hidden: false,
            empty: false,
            parent: 0,
            z: 0.0,
        }
    }

    fn turned_about_y(degrees: f64, x: f64) -> Matrix4 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut m = IDENTITY;
        m[0][0] = cos;
        m[0][2] = sin;
        m[2][0] = -sin;
        m[2][2] = cos;
        multiply(
            &multiply(&translation(x, 0.0, 0.0), &m),
            &translation(-x, 0.0, 0.0),
        )
    }

    #[test]
    fn nearer_planes_paint_later_whatever_the_tree_order() {
        let planes = [
            plane_at("front", 20.0, (0.0, 0.0, 100.0, 100.0)),
            plane_at("back", -20.0, (50.0, 50.0, 150.0, 150.0)),
            plane_at("apart", 50.0, (300.0, 0.0, 400.0, 100.0)),
        ];
        assert_eq!(planes_of(&planes), Ok(vec![1, 0, 2]));
    }

    #[test]
    fn planes_in_one_plane_keep_tree_order() {
        let planes = [
            plane_at("a", 0.0, (0.0, 0.0, 100.0, 100.0)),
            plane_at("b", 0.0, (50.0, 50.0, 150.0, 150.0)),
        ];
        assert_eq!(planes_of(&planes), Ok(vec![0, 1]));
    }

    /// The planes of the passes, for scenes without crossings.
    fn planes_of(planes: &[Plane]) -> Result<Vec<usize>, String> {
        let parts = order(&planes.iter().collect::<Vec<_>>())?;
        assert!(parts.iter().all(|part| part.clip.is_none()));
        Ok(parts.into_iter().map(|part| part.plane).collect())
    }

    #[test]
    fn intersecting_planes_are_cut_where_they_cross() {
        // A flat plane and one turned about a vertical line through its middle cross there:
        // the turned plane's left half is in front (its left edge comes toward the viewer).
        let planes = [
            plane_at("flat", 0.0, (0.0, 0.0, 100.0, 100.0)),
            Plane {
                id: "turned".into(),
                context: turned_about_y(40.0, 50.0),
                extent: (0.0, 0.0, 100.0, 100.0),
                hidden: false,
                empty: false,
                parent: 0,
                z: 0.0,
            },
        ];
        let parts = order(&planes.iter().collect::<Vec<_>>()).expect("order");
        let passes: Vec<(usize, Option<f64>)> = parts
            .iter()
            .map(|part| {
                let left = part
                    .clip
                    .as_ref()
                    .map(|clip| clip.iter().map(|p| p.0).fold(f64::INFINITY, f64::min));
                (part.plane, left)
            })
            .collect();
        // Back to front: the turned plane's right half, the flat plane, then its left half.
        assert_eq!(passes.len(), 3, "{passes:?}");
        assert_eq!(passes[1], (0, None));
        assert_eq!(passes[0].0, 1);
        assert_eq!(passes[2].0, 1);
        let (Some(back), Some(front)) = (passes[0].1, passes[2].1) else {
            panic!("both halves are clipped: {passes:?}");
        };
        assert!((back - 50.0).abs() < 1e-6 && front < 50.0, "{passes:?}");
        // A box that draws nothing cuts nothing.
        let mut planes = planes;
        planes[0].empty = true;
        assert_eq!(planes_of(&planes), Ok(vec![0, 1]));
        // Turned about its own edge, the plane stays behind the flat one on one side.
        let planes = [
            plane_at("flat", 0.0, (0.0, 0.0, 100.0, 100.0)),
            Plane {
                id: "hinged".into(),
                context: multiply(&translation(0.0, 0.0, -1.0), &turned_about_y(40.0, 0.0)),
                extent: (0.0, 0.0, 100.0, 100.0),
                hidden: false,
                empty: false,
                parent: 0,
                z: 0.0,
            },
        ];
        assert_eq!(planes_of(&planes), Ok(vec![1, 0]));
    }

    #[test]
    fn convex_clip_finds_the_overlap() {
        let a = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let b = [(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)];
        assert!((area(&clip(&a, &b)) - 25.0).abs() < 1e-9);
        let far = [(20.0, 20.0), (30.0, 20.0), (30.0, 30.0), (20.0, 30.0)];
        assert!(area(&clip(&a, &far)).abs() < 1e-9);
    }
}
