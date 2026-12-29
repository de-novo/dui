//! The shape that an item of UIKit's physics has for its weight and its contacts:
//! its area, the way from its centre of mass to its middle, the turning mass for a
//! mass of 1, and its corners around the centre of mass or, for a circle, the radius.
use super::super::table::{FINAL, Known, gap, gap_at, gap_of};
use super::super::value::{hypot, truth};
use super::super::{F, Read};
use super::impact::SKIN;
use crate::drawing::geometry::{self, Contour, Point};
use dui_core::source_model::DrawSegment as S;

/// How far the handles of the four curves of an oval reach.
const ROUND: f64 = 0.5522847498;
/// Two places closer than this are the same.
pub(super) const SAME: f64 = 1e-6;
/// The length of the lines that UIKit makes of a curve, and how much the middle of the
/// curve counts for that against its ends. All 26 measured outlines have this number.
const LINE: f64 = 10.;
const MIDDLE: f64 = 0.35;

pub(super) type Pair = [f64; 2];

#[derive(Clone, Debug, Default)]
pub(super) struct Shape {
    pub area: f64,
    pub middle: Pair,
    pub spread: f64,
    pub corners: Option<Vec<Pair>>,
    pub radius: f64,
    pub skin: f64,
    pub is_box: bool,
}
impl Shape {
    pub fn is_round(&self) -> bool {
        self.radius != 0.
    }
}

/// The area, the centre of mass and the turning mass of what the points enclose.
fn outlined(points: Vec<Pair>) -> Shape {
    let (mut area, mut x, mut y, mut turning) = (0., 0., 0., 0.);
    for (&[a, b], &[c, d]) in points.iter().zip(points.iter().cycle().skip(1)) {
        let cross = a * d - c * b;
        area += cross;
        x += (a + c) * cross;
        y += (b + d) * cross;
        turning += cross * (a * a + a * c + c * c + b * b + b * d + d * d);
    }
    area /= 2.;
    x /= 6. * area;
    y /= 6. * area;
    Shape {
        area: area.abs(),
        middle: [0. - x, 0. - y],
        spread: turning / 12. / area - x * x - y * y,
        corners: Some(points.into_iter().map(|[u, v]| [u - x, v - y]).collect()),
        skin: SKIN,
        ..Shape::default()
    }
}

/// How many lines UIKit makes of a part of a path, from how fast its curve goes at the
/// ends and in the middle.
fn lines_of(from: Point, part: &S) -> f64 {
    let points = match *part {
        S::Quad { x1, y1, x, y } => vec![[from.x, from.y], [x1, y1], [x, y]],
        S::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => vec![[from.x, from.y], [x1, y1], [x2, y2], [x, y]],
        S::Move { .. } | S::Line { .. } | S::Arc { .. } | S::Close => return 1.,
    };
    let degree = points.len() - 1;
    let speed = |weights: &[f64]| {
        let along = [0, 1].map(|axis| {
            points
                .windows(2)
                .zip(weights)
                .fold(0., |sum, (ends, weight)| {
                    sum + weight * (ends[1][axis] - ends[0][axis])
                })
        });
        degree as f64 * hypot(&along)
    };
    let end = |place: usize| {
        let mut weights = vec![0.; degree];
        weights[place] = 1.;
        speed(&weights)
    };
    let (first, last) = (end(0), end(degree - 1));
    let middle = if degree == 3 {
        speed(&[0.25, 0.5, 0.25])
    } else {
        speed(&[0.5, 0.5])
    };
    let length = MIDDLE * middle + ((1. - MIDDLE) * (first + last)) / 2.;
    (length / LINE + SAME).floor().max(1.)
}

fn path_points(segments: &[S]) -> Read<Vec<Pair>> {
    let paths = geometry::subpaths(segments);
    let [Contour { start, parts, .. }] = paths.as_slice() else {
        return gap("The outline of the item is not one closed path");
    };
    let mut from = *start;
    let mut points = vec![[start.x, start.y]];
    for part in parts {
        let steps = lines_of(from, part);
        let mut at = from;
        for index in 1..=steps as usize {
            at = geometry::point_at(from, part, index as f64 / steps);
            points.push([at.x, at.y]);
        }
        from = at;
    }
    let first = points[0];
    let mut index = 0;
    points.retain(|[x, y]| {
        index += 1;
        index == 1 || hypot(&[x - first[0], y - first[1]]) > SAME
    });
    Ok(points)
}

/// The shape of an item with a size and maybe a shape or a path.
pub(super) fn shape_of([width, height]: Pair, item: &F) -> Read<Shape> {
    if truth(item.field("path")) {
        let path: Vec<S> = serde_json::from_value(item.at("path").to_json())
            .ok()
            .or_gap("The outline of the item is not one closed path")?;
        return Ok(outlined(path_points(&path)?));
    }
    let (x, y) = (width / 2., height / 2.);
    match item.field("shape").map(F::text) {
        None | Some(Some("rectangle")) => {
            return Ok(Shape {
                is_box: true,
                skin: 0.,
                ..outlined(vec![[-x, -y], [x, -y], [x, y], [-x, y]])
            });
        }
        Some(Some("ellipse")) => {}
        Some(_) => return gap_of("The shape of the item is not known", item.field("shape")),
    }
    if width == height {
        return Ok(Shape {
            area: (std::f64::consts::PI * (width * width)) / 4.,
            spread: width * width / 8.,
            radius: x,
            ..Shape::default()
        });
    }
    let (u, v) = ((ROUND * width) / 2., (ROUND * height) / 2.);
    let curve = |x1, y1, x2, y2, x, y| S::Cubic {
        x1,
        y1,
        x2,
        y2,
        x,
        y,
    };
    Ok(outlined(path_points(&[
        S::Move { x, y: 0. },
        curve(x, v, u, y, 0., y),
        curve(-u, y, -x, v, -x, 0.),
        curve(-x, -v, -u, -y, 0., -y),
        curve(u, -y, x, -v, x, 0.),
        S::Close,
    ])?))
}

pub(super) struct Member {
    pub at: Pair,
    pub size: Pair,
    pub shape: Shape,
}

/// The shape of items that move together, and its middle: that of the box around them.
/// UIKit counts the weight of a box where the box is, and that of any other shape in the
/// middle of the group.
pub(super) fn group_shape(members: &[Member]) -> (Pair, Shape) {
    let middle = [0, 1].map(|axis| {
        let edge = |sign: f64| {
            members.iter().fold(f64::NEG_INFINITY, |most, member| {
                most.max(member.at[axis] * sign + member.size[axis] / 2.)
            })
        };
        (edge(1.) - edge(-1.)) / 2.
    });
    let area = members.iter().fold(0., |sum, m| sum + m.shape.area);
    let placed: Vec<(&Shape, Pair)> = members
        .iter()
        .map(|Member { at, shape, .. }| {
            let at = [0, 1].map(|axis| {
                let box_at = if shape.is_box {
                    at[axis] - middle[axis]
                } else {
                    0.
                };
                box_at - shape.middle[axis]
            });
            (shape, at)
        })
        .collect();
    let mean = [0, 1].map(|axis| {
        placed
            .iter()
            .fold(0., |sum, (shape, at)| sum + shape.area * at[axis])
            / area
    });
    let spread = placed.iter().fold(0., |sum, (shape, at)| {
        let [x, y] = [at[0] - mean[0], at[1] - mean[1]];
        sum + shape.area * (shape.spread + x * x + y * y)
    }) / area;
    let corners = placed.iter().all(|(shape, _)| shape.is_box).then(|| {
        placed
            .iter()
            .flat_map(|(shape, at)| {
                shape
                    .corners
                    .iter()
                    .flatten()
                    .map(|corner| [0, 1].map(|axis| corner[axis] + at[axis] - mean[axis]))
            })
            .collect()
    });
    let shape = Shape {
        area,
        middle: [0. - mean[0], 0. - mean[1]],
        spread,
        corners,
        ..Shape::default()
    };
    (middle, shape)
}

/// How far an item reaches along an axis on one side of its centre of mass, and from
/// where to where it is that wide.
pub(super) struct Side {
    pub reach: f64,
    pub low: f64,
    pub high: f64,
}
pub(super) fn side_of(shape: &Shape, axis: usize, sign: f64) -> Read<Side> {
    let corners = shape.corners.as_ref().or_gap("dynamicShape")?;
    let reach = corners.iter().fold(f64::NEG_INFINITY, |most, corner| {
        most.max(corner[axis] * sign)
    });
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for corner in corners {
        if reach - corner[axis] * sign < SAME {
            low = low.min(corner[1 - axis]);
            high = high.max(corner[1 - axis]);
        }
    }
    Ok(Side { reach, low, high })
}

/// The two numbers of a vector or point of the source.
pub(super) fn pair_of(value: Option<&F>, what: &str) -> Read<Pair> {
    let part = |names: [&str; 2]| {
        let value = value?;
        names
            .into_iter()
            .find_map(|name| super::super::value::given(value, name))
            .and_then(F::number)
            .filter(|n| n.is_finite())
    };
    match [part(["x", "dx"]), part(["y", "dy"])] {
        [Some(x), Some(y)] => Ok([x, y]),
        [_, _] => gap_at(FINAL, what),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center_and_area_do_not_depend_on_the_winding() {
        for corners in [
            vec![[0., 0.], [4., 0.], [4., 2.], [0., 2.]],
            vec![[0., 2.], [4., 2.], [4., 0.], [0., 0.]],
        ] {
            let shape = outlined(corners);
            assert_eq!((shape.area, shape.middle), (8., [-2., -1.]));
            assert!((shape.spread - 5. / 3.).abs() < 1e-12);
        }
    }
}
