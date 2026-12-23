//! Triangles with a color at each corner as the color at a point.

use super::light;
use crate::raster::{Pixel, premultiply};
use dui_core::source_model as sm;

type Point = (f64, f64);

struct Triangle {
    corners: [Point; 3],
    /// Twice the area, with the sign of the way around.
    area: f64,
    /// Premultiplied, in sRGB.
    colors: [Pixel; 3],
}

/// A mesh ready to be asked for its color at a point.
pub(super) struct Mesh {
    triangles: Vec<Triangle>,
    /// The triangles that reach into each of the equally high bands from the top down.
    bands: Vec<Vec<usize>>,
    top: f64,
    band: f64,
    /// The space of the drawing.
    space: sm::DrawColorSpace,
}

/// Twice the area of the triangle `a`, `b`, `c`.
fn area(a: Point, b: Point, c: Point) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

impl Triangle {
    /// How much each corner counts at the point, or `None` outside of the triangle.
    fn shares(&self, point: Point) -> Option<[f64; 3]> {
        let [a, b, c] = self.corners;
        let shares =
            [area(point, b, c), area(a, point, c), area(a, b, point)].map(|part| part / self.area);
        // A point on an edge that two triangles share belongs to one of them at least.
        shares.iter().all(|share| *share >= -1e-9).then_some(shares)
    }

    fn edge(&self, choose: fn(f64, f64) -> f64) -> f64 {
        let [a, b, c] = self.corners;
        choose(choose(a.1, b.1), c.1)
    }
}

impl Mesh {
    pub(super) fn new(mesh: &sm::DrawMesh, space: sm::DrawColorSpace) -> Self {
        let color = |text| premultiply(light::color(text, sm::DrawColorSpace::Srgb));
        let corner = |index: u32| {
            let [x, y] = *mesh.points.get(index as usize)?;
            Some(((x, y), color(mesh.colors.get(index as usize)?)))
        };
        let triangles: Vec<Triangle> = mesh
            .triangles
            .iter()
            .filter_map(|&[a, b, c]| {
                let [a, b, c] = [corner(a)?, corner(b)?, corner(c)?];
                let area = area(a.0, b.0, c.0);
                (area.abs() > 1e-12).then_some(Triangle {
                    corners: [a.0, b.0, c.0],
                    area,
                    colors: [a.1, b.1, c.1],
                })
            })
            .collect();
        let edges = |choose: fn(f64, f64) -> f64, from| {
            let edges = triangles.iter().map(|triangle| triangle.edge(choose));
            edges.fold(from, choose)
        };
        let (top, bottom) = (
            edges(f64::min, f64::INFINITY),
            edges(f64::max, f64::NEG_INFINITY),
        );
        let count = triangles.len().isqrt().max(1);
        let band = (bottom - top) / count as f64;
        let mut bands = vec![Vec::new(); count];
        for (index, triangle) in triangles.iter().enumerate() {
            let place = |y: f64| (((y - top) / band) as usize).min(count - 1);
            let (first, last) = (triangle.edge(f64::min), triangle.edge(f64::max));
            for held in &mut bands[place(first)..=place(last)] {
                held.push(index);
            }
        }
        Self {
            triangles,
            bands,
            top,
            band,
            space,
        }
    }

    /// The premultiplied color at a point, clear outside of all triangles.
    pub(super) fn at(&self, point: Point) -> Pixel {
        let row = (point.1 - self.top) / self.band;
        if !(0.0..=self.bands.len() as f64).contains(&row) {
            return [0.0; 4];
        }
        let band = &self.bands[(row as usize).min(self.bands.len() - 1)];
        let found = band.iter().rev().find_map(|index| {
            let triangle = &self.triangles[*index];
            Some((triangle, triangle.shares(point)?))
        });
        let Some((triangle, shares)) = found else {
            return [0.0; 4];
        };
        let mixed = std::array::from_fn(|channel| {
            let parts = triangle.colors.iter().zip(shares);
            parts
                .map(|(color, share)| color[channel] * share as f32)
                .sum()
        });
        light::premultiplied(mixed, sm::DrawColorSpace::Srgb, self.space)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_weighted_and_the_later_triangle_shows() {
        let mesh = sm::DrawMesh {
            points: vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [4.0, 0.0]],
            colors: ["#ff0000ff", "#00ff00ff", "#0000ff00", "#ffffffff"]
                .map(str::to_owned)
                .to_vec(),
            triangles: vec![[0, 1, 2], [0, 3, 2], [0, 0, 1]],
        };
        let mesh = Mesh::new(&mesh, sm::DrawColorSpace::Srgb);
        assert_eq!(mesh.at((10.0, 0.0)), [0.0, 1.0, 0.0, 1.0]);
        // Half way to a clear corner the color is half there, without the clear one's blue.
        assert_eq!(mesh.at((5.0, 5.0)), [0.0, 0.5, 0.0, 0.5]);
        assert_eq!(mesh.at((2.0, 0.0)), [1.0, 0.5, 0.5, 1.0]);
        assert_eq!(mesh.at((8.0, 8.0)), [0.0; 4]);
        assert_eq!(mesh.at((0.0, -1.0)), [0.0; 4]);
    }
}
