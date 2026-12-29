//! The settled frame as a drawing, for particles with pictures, light that adds up or depth.

use super::super::drawing::{
    DrawBlend, DrawColorSpace, DrawCommand, DrawFillRule, DrawImagePaint, DrawInterpolation,
    DrawPaint, DrawPaintSource, DrawPath, DrawSegment, DrawTile, Drawing, DrawingSource,
};
use super::{Particle, ParticlePicture, Particles};

/// How the box is seen while its particles are drawn into its plane.
#[derive(Clone, Copy, Debug)]
pub struct ParticleView {
    /// The map from the box's `x`, `y` and `z` to the page, by rows and acting on columns.
    pub page: [[f64; 4]; 4],
    /// The part of the plane that can be seen: left, top, right and bottom.
    pub area: [f64; 4],
    /// Device pixels in one unit.
    pub density: f64,
}

/// Rows of a map of the plane, acting on `[x y 1]`.
type Plane = [[f64; 3]; 3];

const FLAT: Plane = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn multiply(a: &Plane, b: &Plane) -> Plane {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| (0..3).map(|k| a[row][k] * b[k][column]).sum())
    })
}

fn inverse(m: &Plane) -> Option<Plane> {
    let minor = |row: usize, column: usize| {
        let (r1, r2) = ((row + 1) % 3, (row + 2) % 3);
        let (c1, c2) = ((column + 1) % 3, (column + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let whole: f64 = (0..3).map(|column| m[0][column] * minor(0, column)).sum();
    (whole.abs() > 1e-12).then(|| {
        std::array::from_fn(|row| std::array::from_fn(|column| minor(column, row) / whole))
    })
}

fn at(m: &Plane, x: f64, y: f64) -> Option<[f64; 2]> {
    let [u, v, w] = m.map(|row| row[0] * x + row[1] * y + row[2]);
    if w > 1e-9 { Some([u / w, v / w]) } else { None }
}

impl Particles {
    /// Whether the settled frame needs the drawing: a box of one color in the plane does not.
    pub fn needs_drawing(&self) -> bool {
        fn pictured(cells: &[super::ParticleCell]) -> bool {
            cells
                .iter()
                .any(|cell| cell.picture.is_some() || pictured(&cell.cells))
        }
        self.additive || self.has_depth() || pictured(&self.cells)
    }

    /// Whether where the viewer stands changes the particles.
    pub fn has_depth(&self) -> bool {
        fn deep(cell: &super::ParticleCell) -> bool {
            cell.elevation != 0.0
                || cell.cone != 0.0
                || cell.acceleration_z != 0.0
                || cell.cells.iter().any(deep)
        }
        self.faces_viewer || self.z != 0.0 || self.depth != 0.0 || self.cells.iter().any(deep)
    }

    /// The settled frame in the plane of the box, and where the drawing's top left corner lies.
    /// `None` when nothing of it can be seen.
    pub fn drawn(&self, view: &ParticleView) -> Option<([f64; 2], Drawing)> {
        let page = |x: f64, y: f64, z: f64| -> [f64; 3] {
            [0, 1, 3].map(|row| {
                let line = view.page[row];
                line[0] * x + line[1] * y + line[2] * z + line[3]
            })
        };
        let rows = [0, 1, 3].map(|row| view.page[row]);
        let plane: Plane = rows.map(|row| [row[0], row[1], row[3]]);
        let back = inverse(&plane)?;
        let mut shown = Vec::new();
        for particle in self.settled() {
            let (sin, cos) = particle.angle.to_radians().sin_cos();
            let middle = page(particle.x, particle.y, particle.z);
            let onto: Plane = if self.faces_viewer {
                [
                    [cos, -sin, middle[0]],
                    [sin, cos, middle[1]],
                    [0.0, 0.0, middle[2]],
                ]
            } else {
                std::array::from_fn(|row| {
                    let [a, b, ..] = rows[row];
                    [a * cos + b * sin, b * cos - a * sin, middle[row]]
                })
            };
            let map = multiply(&back, &onto);
            if let Some(bounds) = bounds(&map, &particle) {
                shown.push((map, particle, bounds));
            }
        }
        self.sheet(&shown, view)
    }

    fn sheet(
        &self,
        shown: &[(Plane, Particle<'_>, [f64; 4])],
        view: &ParticleView,
    ) -> Option<([f64; 2], Drawing)> {
        let [mut left, mut top, mut right, mut bottom] = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for (.., [x0, y0, x1, y1]) in shown {
            (left, top) = (left.min(*x0), top.min(*y0));
            (right, bottom) = (right.max(*x1), bottom.max(*y1));
        }
        let [x0, y0, x1, y1] = view.area;
        (left, top) = (left.max(x0).floor(), top.max(y0).floor());
        (right, bottom) = (right.min(x1).ceil(), bottom.min(y1).ceil());
        if left >= right || top >= bottom {
            return None;
        }
        let size = [right - left, bottom - top];
        let mut commands = Vec::new();
        for (map, particle, [x0, y0, x1, y1]) in shown {
            if *x1 <= left || *x0 >= right || *y1 <= top || *y0 >= bottom {
                continue;
            }
            let moved = multiply(&[[1.0, 0.0, -left], [0.0, 1.0, -top], [0.0, 0.0, 1.0]], map);
            self.command(&moved, particle, (size, view.density), &mut commands);
        }
        let drawing = Drawing {
            source: DrawingSource::CoreGraphics,
            width: size[0],
            height: size[1],
            commands,
            color_space: DrawColorSpace::Srgb,
            replaces_element: None,
        };
        Some(([left, top], drawing))
    }

    /// One particle, whose middle and axes `map` places.
    fn command(
        &self,
        map: &Plane,
        particle: &Particle<'_>,
        (size, density): ([f64; 2], f64),
        out: &mut Vec<DrawCommand>,
    ) {
        let blend = if self.additive {
            DrawBlend::Lighter
        } else {
            DrawBlend::SourceOver
        };
        let whole = map[2][2];
        let affine = map[2][..2].iter().all(|part| (part / whole).abs() < 1e-9);
        let [a, b, c] = [map[0], map[1], map[2]].map(|row| row.map(|part| part / whole));
        let stretch = a[0].hypot(b[0]).max(a[1].hypot(b[1])) * density;
        let fill = |blend| DrawCommand::Fill {
            path: outline(particle),
            paint: DrawPaint {
                source: ink(particle, stretch),
                opacity: particle.color[3],
                blend,
                shadow: None,
                antialias: true,
                dither: false,
            },
            fill_rule: DrawFillRule::Nonzero,
        };
        if affine {
            let matrix = [a[0], b[0], a[1], b[1], a[2], b[2]];
            out.extend([
                DrawCommand::Save,
                DrawCommand::Transform { matrix },
                fill(blend),
                DrawCommand::Restore,
            ]);
            return;
        }
        // The layer has its picture in the middle of the drawing, where all of it has room.
        let [x, y] = size.map(|side| side / 2.0);
        let centered = [[1.0, 0.0, -x], [0.0, 1.0, -y], FLAT[2]];
        let projection = multiply(&[a, b, c], &centered);
        out.extend([
            DrawCommand::BeginLayer {
                opacity: 1.0,
                blend,
                filters: Vec::new(),
                filter_color_space: DrawColorSpace::Srgb,
                projection: Some(std::array::from_fn(|at| projection[at / 3][at % 3])),
            },
            DrawCommand::Transform {
                matrix: [1.0, 0.0, 0.0, 1.0, x, y],
            },
            fill(DrawBlend::SourceOver),
            DrawCommand::EndLayer,
        ]);
    }
}

/// The sides of what a particle draws, which a part of a picture makes smaller.
fn sides(particle: &Particle<'_>) -> [f64; 2] {
    let [_, _, width, height] = particle.picture.map_or(super::whole(), |own| own.part);
    [particle.width * width, particle.height * height]
}

/// The box around a particle in the plane, or `None` when a corner lies behind the viewer or it
/// has no size.
fn bounds(map: &Plane, particle: &Particle<'_>) -> Option<[f64; 4]> {
    let [width, height] = sides(particle);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        let [x, y] = at(map, x * width, y * height)?;
        out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
    }
    Some(out)
}

/// The box or ellipse of a particle around the origin.
fn outline(particle: &Particle<'_>) -> DrawPath {
    let [x, y] = sides(particle).map(|side| side / 2.0);
    let segments = if particle.round && particle.picture.is_none() {
        // The cubic that meets a quarter of a circle at its ends and in its middle.
        let near = 4.0 / 3.0 * (std::f64::consts::SQRT_2 - 1.0);
        let (u, v) = (x * near, y * near);
        let quarter = |x1, y1, x2, y2, x, y| DrawSegment::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        };
        vec![
            DrawSegment::Move { x, y: 0.0 },
            quarter(x, v, u, y, 0.0, y),
            quarter(-u, y, -x, v, -x, 0.0),
            quarter(-x, -v, -u, -y, 0.0, -y),
            quarter(u, -y, x, -v, x, 0.0),
            DrawSegment::Close,
        ]
    } else {
        vec![
            DrawSegment::Move { x: -x, y: -y },
            DrawSegment::Line { x, y: -y },
            DrawSegment::Line { x, y },
            DrawSegment::Line { x: -x, y },
            DrawSegment::Close,
        ]
    };
    DrawPath { segments }
}

fn ink(particle: &Particle<'_>, stretch: f64) -> DrawPaintSource {
    let [red, green, blue, _] = particle
        .color
        .map(|part| (part * 255.0).round().clamp(0.0, 255.0) as u8);
    let color = DrawPaintSource::Color {
        color: format!("#{red:02x}{green:02x}{blue:02x}ff"),
    };
    let Some(picture) = particle.picture else {
        return color;
    };
    let image = DrawPaintSource::Image(Box::new(paint(particle, picture, stretch)));
    if [red, green, blue] == [255; 3] {
        return image;
    }
    DrawPaintSource::Composite {
        destination: Box::new(image),
        source: Box::new(color),
        blend: DrawBlend::Modulate,
    }
}

/// The whole picture, placed so that its part fills the particle.
fn paint(particle: &Particle<'_>, picture: &ParticlePicture, stretch: f64) -> DrawImagePaint {
    let [x, y, width, height] = picture.part;
    DrawImagePaint {
        image: picture.image.clone(),
        x: -(x + width / 2.0) * particle.width,
        y: -(y + height / 2.0) * particle.height,
        width: Some(particle.width),
        height: Some(particle.height),
        pixels_per_unit: 1.0,
        source_rect: None,
        matrix: None,
        tile_x: DrawTile::Pad,
        tile_y: DrawTile::Pad,
        interpolation: interpolation(particle, picture, stretch),
    }
}

/// The way the picture is read at its size on the screen, `stretch` device pixels to a unit.
fn interpolation(
    particle: &Particle<'_>,
    picture: &ParticlePicture,
    stretch: f64,
) -> DrawInterpolation {
    let grows = picture.pixels.is_none_or(|[width, height]| {
        (particle.width * stretch / width).max(particle.height * stretch / height) >= 1.0
    });
    if grows {
        picture.enlarged
    } else {
        picture.reduced
    }
}
