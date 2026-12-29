//! Paint sources of a drawing as a color at each point: gradients past what SVG says,
//! pictures as paint, two paints mixed into one, and the backdrop.

use super::{
    light,
    mesh::Mesh,
    operators,
    paths::{invert, transformed},
    picture::{Picture, Reader},
};
use crate::{
    gradient,
    raster::{Pixel, Raster, premultiply},
};
use dui_core::source_model as sm;
use std::f64::consts::TAU;

/// A paint source made ready to be asked for its color at a point of the drawing.
pub(super) enum Shade {
    Flat(Pixel),
    Gradient {
        /// From the drawing's space to the paint's.
        inverse: [f64; 6],
        shape: Shape,
        ramp: Ramp,
    },
    Picture {
        /// From the drawing's space to the picture's pixels.
        inverse: [f64; 6],
        picture: Picture,
        reader: Reader,
        grows: bool,
    },
    Mixed {
        destination: Box<Shade>,
        source: Box<Shade>,
        blend: sm::DrawBlend,
    },
    Mesh {
        /// From the drawing's space to the mesh's.
        inverse: [f64; 6],
        mesh: Mesh,
    },
    Grid {
        /// From the drawing's space to the one where the grid's area starts at zero.
        inverse: [f64; 6],
        mesh: gradient::mesh::Mesh,
        /// The space of the drawing.
        space: sm::DrawColorSpace,
    },
    /// The pixels the drawing holds.
    Held(Raster),
}

/// Where a gradient's offset comes from.
pub(super) enum Shape {
    Linear {
        from: (f64, f64),
        along: (f64, f64),
    },
    /// The start circle and what the end circle adds to it.
    Radial {
        start: [f64; 3],
        change: [f64; 3],
    },
    Conic {
        center: (f64, f64),
        angle: f64,
    },
}

/// The colors of a gradient by offset.
pub(super) struct Ramp {
    /// Straight colors in the space the gradient mixes them in.
    stops: Vec<(f64, Pixel)>,
    spread: sm::DrawSpread,
    mixed_in: sm::DrawColorSpace,
    /// The space of the drawing.
    space: sm::DrawColorSpace,
}

impl Ramp {
    pub(super) fn new(
        stops: &[sm::DrawStop],
        spread: sm::DrawSpread,
        mixed_in: sm::DrawColorSpace,
        space: sm::DrawColorSpace,
    ) -> Self {
        Self {
            stops: stops
                .iter()
                .map(|stop| (stop.offset, light::color(&stop.color, mixed_in)))
                .collect(),
            spread,
            mixed_in,
            space,
        }
    }

    fn at(&self, offset: f64) -> Pixel {
        let offset = match self.spread {
            sm::DrawSpread::Pad => offset,
            sm::DrawSpread::Repeat => offset.rem_euclid(1.0),
            sm::DrawSpread::Reflect => {
                let turn = offset.rem_euclid(2.0);
                if turn > 1.0 { 2.0 - turn } else { turn }
            }
            sm::DrawSpread::Decal if (0.0..=1.0).contains(&offset) => offset,
            sm::DrawSpread::Decal => return [0.0; 4],
        };
        // The first stop past the offset; at a jump the later color starts.
        let next = self.stops.partition_point(|(at, _)| *at <= offset);
        let before = next.checked_sub(1).and_then(|index| self.stops.get(index));
        let color = match (before, self.stops.get(next)) {
            (Some((from, one)), Some((to, other))) => {
                let share = ((offset - from) / (to - from)) as f32;
                std::array::from_fn(|channel| {
                    one[channel] + (other[channel] - one[channel]) * share
                })
            }
            (Some((_, only)), None) | (None, Some((_, only))) => *only,
            (None, None) => return [0.0; 4],
        };
        premultiply(light::straight(color, self.mixed_in, self.space))
    }
}

impl Shape {
    /// The gradient's offset at a point, or `None` where it paints nothing.
    fn offset(&self, (x, y): (f64, f64)) -> Option<f64> {
        match *self {
            Self::Linear { from, along } => {
                let length = along.0 * along.0 + along.1 * along.1;
                (length > 0.0).then_some(((x - from.0) * along.0 + (y - from.1) * along.1) / length)
            }
            Self::Radial { start, change } => cone(start, change, (x, y)),
            Self::Conic { center, angle } => {
                let turned = (y - center.1).atan2(x - center.0) - angle;
                Some((turned / TAU).rem_euclid(1.0))
            }
        }
    }
}

/// The largest offset whose circle, of a radius that is not negative, passes through the
/// point, as the HTML Standard paints the circles of `createRadialGradient` in order.
fn cone([x0, y0, r0]: [f64; 3], [dx, dy, dr]: [f64; 3], (x, y): (f64, f64)) -> Option<f64> {
    let (px, py) = (x - x0, y - y0);
    let a = dx * dx + dy * dy - dr * dr;
    let b = px * dx + py * dy + r0 * dr;
    let c = px * px + py * py - r0 * r0;
    let shown = |offset: &f64| r0 + offset * dr >= 0.0;
    if a.abs() < 1e-12 {
        return (b != 0.0).then_some(c / (2.0 * b)).filter(shown);
    }
    let root = (b * b - a * c).max(-1e-9);
    if root < 0.0 {
        return None;
    }
    let root = root.max(0.0).sqrt();
    let (one, other) = ((b + root) / a, (b - root) / a);
    [one.max(other), one.min(other)].into_iter().find(shown)
}

impl Shade {
    /// The premultiplied color at `point` of the drawing, which is the center of the device
    /// pixel in `column` and `row`.
    pub(super) fn at(&self, point: (f64, f64), (column, row): (i32, i32)) -> Pixel {
        match self {
            Self::Flat(pixel) => *pixel,
            Self::Gradient {
                inverse,
                shape,
                ramp,
            } => shape
                .offset(transformed(*inverse, point))
                .map_or([0.0; 4], |offset| ramp.at(offset)),
            Self::Picture {
                inverse,
                picture,
                reader,
                grows,
            } => reader.read(picture, transformed(*inverse, point), *grows),
            Self::Mixed {
                destination,
                source,
                blend,
            } => operators::composite(
                *blend,
                destination.at(point, (column, row)),
                source.at(point, (column, row)),
            ),
            Self::Mesh { inverse, mesh } => mesh.at(transformed(*inverse, point)),
            Self::Grid {
                inverse,
                mesh,
                space,
            } => {
                let (x, y) = transformed(*inverse, point);
                let color = mesh.color(x as f32, y as f32);
                let color = color.map(|channel| channel.clamp(0.0, 1.0));
                premultiply(light::straight(color, sm::DrawColorSpace::Srgb, *space))
            }
            Self::Held(raster) => {
                let (x, y) = (column - raster.left, row - raster.top);
                if x < 0 || y < 0 || x >= raster.width || y >= raster.height {
                    return [0.0; 4];
                }
                raster.pixels[(y * raster.width + x) as usize]
            }
        }
    }
}

/// A gradient source under `matrix`, or `None` for another source or a matrix without an
/// inverse.
pub(super) fn gradient(
    source: &sm::DrawPaintSource,
    matrix: [f64; 6],
    space: sm::DrawColorSpace,
) -> Option<Shade> {
    use sm::DrawPaintSource as P;
    let inverse = invert(matrix)?;
    let (shape, ramp) = match source {
        P::LinearGradient {
            x0,
            y0,
            x1,
            y1,
            stops,
            spread,
            color_space,
        } => (
            Shape::Linear {
                from: (*x0, *y0),
                along: (x1 - x0, y1 - y0),
            },
            Ramp::new(stops, *spread, *color_space, space),
        ),
        P::RadialGradient {
            x0,
            y0,
            r0,
            x1,
            y1,
            r1,
            stops,
            spread,
            color_space,
        } => (
            Shape::Radial {
                start: [*x0, *y0, *r0],
                change: [x1 - x0, y1 - y0, r1 - r0],
            },
            Ramp::new(stops, *spread, *color_space, space),
        ),
        P::ConicGradient {
            angle,
            x,
            y,
            stops,
            color_space,
        } => (
            Shape::Conic {
                center: (*x, *y),
                angle: *angle,
            },
            Ramp::new(stops, sm::DrawSpread::Pad, *color_space, space),
        ),
        P::Color { .. }
        | P::Mesh(_)
        | P::MeshGradient(_)
        | P::Image(_)
        | P::Composite { .. }
        | P::Backdrop => {
            return None;
        }
    };
    Some(Shade::Gradient {
        inverse,
        shape,
        ramp,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops() -> Vec<sm::DrawStop> {
        [(0.0, "#000000ff"), (1.0, "#ffffffff")]
            .map(|(offset, color)| sm::DrawStop {
                offset,
                color: color.to_owned(),
            })
            .to_vec()
    }

    fn red(ramp: &Ramp, offset: f64) -> f32 {
        (ramp.at(offset)[0] * 255.0).round()
    }

    #[test]
    fn a_ramp_continues_as_its_spread_says_and_mixes_in_its_space() {
        let srgb = sm::DrawColorSpace::Srgb;
        let with = |spread| Ramp::new(&stops(), spread, srgb, srgb);
        assert_eq!(red(&with(sm::DrawSpread::Pad), 1.2), 255.0);
        assert_eq!(red(&with(sm::DrawSpread::Repeat), 1.2), 51.0);
        assert_eq!(red(&with(sm::DrawSpread::Reflect), 1.2), 204.0);
        assert_eq!(with(sm::DrawSpread::Decal).at(1.2), [0.0; 4]);
        let light = Ramp::new(
            &stops(),
            sm::DrawSpread::Pad,
            sm::DrawColorSpace::SrgbLinear,
            srgb,
        );
        assert_eq!(red(&light, 0.5), 188.0);
    }

    #[test]
    fn a_point_takes_the_last_circle_that_passes_through_it() {
        // One circle inside the other around the same center.
        let ring = Shape::Radial {
            start: [0.0, 0.0, 10.0],
            change: [0.0, 0.0, 40.0],
        };
        assert_eq!(ring.offset((30.0, 0.0)), Some(0.5));
        // Two circles of one size side by side sweep a band and leave the rest empty.
        let band = Shape::Radial {
            start: [0.0, 0.0, 10.0],
            change: [40.0, 0.0, 0.0],
        };
        assert_eq!(band.offset((30.0, 0.0)), Some(1.0));
        assert_eq!(band.offset((30.0, 11.0)), None);
    }

    #[test]
    fn a_conic_gradient_turns_from_its_angle() {
        let turn = Shape::Conic {
            center: (5.0, 5.0),
            angle: TAU / 4.0,
        };
        assert_eq!(turn.offset((5.0, 9.0)), Some(0.0));
        assert_eq!(turn.offset((1.0, 5.0)), Some(0.25));
        assert_eq!(turn.offset((5.0, 1.0)), Some(0.5));
    }
}
