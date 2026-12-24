//! A blur whose radius changes across the box (`blurRamp`) and the noise over a blurred
//! surface (`grainTexture`).
//!
//! Both follow Compose's shaders (`BlurShaders.kt` and `ProgressiveBlurEffectV33.android.kt`
//! of `androidx.compose.ui:ui-graphics-android` 1.14.0-alpha03, Apache-2.0,
//! <https://dl.google.com/dl/android/maven2/androidx/compose/ui/ui-graphics-android/>): two
//! passes of a Gaussian of twice its deviation to each side, whose reach every pixel takes
//! from its own place, then a fixed noise by the pixels of the screen.

use super::{Values, clip_into, over_into, sub_raster};
use crate::{
    color_filter::Step,
    raster::{Pixel, Raster},
    shared::{
        radii::elliptical_radii,
        style_values::{Rect, number},
        surface_light::quoted,
    },
};
use gpui::{Pixels, Point};

/// The farthest a pixel of the screen takes color from (`MaxBlurRadiusPx`).
const FARTHEST: f32 = 150.0;

/// A place along an axis: a share of the box, or a distance in pixels of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Share(f32),
    Pixels(f32),
}

impl Place {
    fn read(word: Option<&str>) -> Option<Self> {
        let word = word?;
        let value = |text: &str| text.parse().ok().filter(|value: &f32| value.is_finite());
        match word.strip_suffix("px") {
            Some(length) => value(length).map(Self::Pixels),
            None => value(word).map(Self::Share),
        }
    }

    fn at(self, side: f32) -> f32 {
        match self {
            Self::Share(share) => share * side,
            Self::Pixels(length) => length,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// From one point to another.
    Linear([Place; 4]),
    /// Around a point; without a radius, out to half of the shorter side.
    Radial([Place; 2], Option<Place>),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ramp {
    /// It blurs what lies behind the box, not its content.
    pub(super) backdrop: bool,
    shape: Shape,
    /// The place of each stop and its standard deviation in pixels of the model.
    stops: Vec<(f32, f32)>,
}

impl Ramp {
    /// `Err` when a ramp is set but cannot be read.
    pub(super) fn of(values: &Values) -> Result<Option<Self>, ()> {
        match values.get("blurRamp") {
            None => Ok(None),
            Some(crate::RValue::Keyword(word)) if word == "none" => Ok(None),
            Some(_) => quoted(values, "blurRamp")
                .and_then(Self::read)
                .map(|ramp| (ramp.deviation() > 0.0).then_some(ramp))
                .ok_or(()),
        }
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split(',');
        let mut words = parts.next()?.split_whitespace();
        let mut kind = words.next()?;
        let backdrop = kind == "backdrop";
        if backdrop {
            kind = words.next()?;
        }
        let mut place = || Place::read(words.next());
        let shape = match kind {
            "linear" => Shape::Linear([place()?, place()?, place()?, place()?]),
            "radial" => {
                let center = [place()?, place()?];
                match words.next()? {
                    "auto" => Shape::Radial(center, None),
                    radius => Shape::Radial(center, Some(Place::read(Some(radius))?)),
                }
            }
            _ => return None,
        };
        let stops: Vec<(f32, f32)> = parts
            .map(|part| {
                let mut words = part.split_whitespace();
                let mut number = || words.next()?.parse().ok().filter(|v: &f32| v.is_finite());
                Some((number()?, number()?))
            })
            .collect::<Option<_>>()?;
        (!stops.is_empty()).then_some(Self {
            backdrop,
            shape,
            stops,
        })
    }

    /// The largest standard deviation in pixels of the model.
    pub(super) fn deviation(&self) -> f32 {
        self.stops.iter().fold(0.0, |most, stop| most.max(stop.1))
    }

    /// The standard deviation at a point of a box of `size`, both in pixels of the model.
    fn at(&self, (x, y): (f32, f32), (width, height): (f32, f32)) -> f32 {
        let along = match self.shape {
            Shape::Linear([x0, y0, x1, y1]) => {
                let from = (x0.at(width), y0.at(height));
                let line = (x1.at(width) - from.0, y1.at(height) - from.1);
                let length = line.0 * line.0 + line.1 * line.1;
                if length > 0.0 {
                    ((x - from.0) * line.0 + (y - from.1) * line.1) / length
                } else {
                    0.0
                }
            }
            Shape::Radial([cx, cy], radius) => {
                let short = width.min(height);
                let radius = radius.map_or(short / 2.0, |radius| radius.at(short));
                let distance = (x - cx.at(width)).hypot(y - cy.at(height));
                if radius > 0.0 { distance / radius } else { 0.0 }
            }
        }
        .clamp(0.0, 1.0);
        let mut before = self.stops[0];
        for &stop in &self.stops {
            if along < stop.0 {
                let share = (along - before.0) / (stop.0 - before.0).max(1e-4);
                return before.1 + (stop.1 - before.1) * share.clamp(0.0, 1.0);
            }
            before = stop;
        }
        before.1
    }
}

/// Whether a ramp or its grain is drawn, and why not. `None` for other properties.
pub(in crate::shared) fn support(
    values: &Values,
    property: &str,
) -> Option<Result<(), &'static str>> {
    match property {
        "blurRamp" => Some(
            Ramp::of(values)
                .map(|_| ())
                .map_err(|()| "the ramp of a blur cannot be read"),
        ),
        // Noise lies only over what is blurred.
        "grainTexture" => Some(Ok(())),
        _ => None,
    }
}

/// The box on a raster: its frame, and the painted pixels per pixel of the model.
#[derive(Clone, Copy)]
pub(super) struct Placed {
    pub(super) frame: Rect,
    pub(super) unit: f32,
}

/// The radius of the blur at every pixel of `raster`, in pixels of the screen.
fn reaches(raster: &Raster, ramp: &Ramp, on: Placed) -> Vec<f32> {
    let scale = raster.scale * on.unit;
    // The whole ramp gets flatter when its largest radius is over the limit.
    let most = 2.0 * ramp.deviation() * scale;
    let factor = 2.0 * scale * (FARTHEST / most).min(1.0);
    let size = (
        f32::from(on.frame.size.width) / on.unit,
        f32::from(on.frame.size.height) / on.unit,
    );
    let corner = (f32::from(on.frame.left()), f32::from(on.frame.top()));
    (0..raster.height)
        .flat_map(|row| (0..raster.width).map(move |column| (column, row)))
        .map(|(column, row)| {
            let (x, y) = raster.centre(column, row);
            // Left of the box and above it, the ramp keeps the value of the edge.
            let at = |value: f32, start: f32| ((value - start) / on.unit).max(0.0);
            ramp.at((at(x, corner.0), at(y, corner.1)), size) * factor
        })
        .collect()
}

/// The colors a pixel takes from both sides, by their weights.
struct Sum {
    color: Pixel,
    whole: f32,
}

/// A line of pixels through a raster, with the part of it that lies in the box.
struct Line<'a> {
    pixels: &'a [Pixel],
    first: i32,
    stride: i32,
    length: i32,
    /// Where the box starts and ends, in pixels from the first one.
    within: (f32, f32),
}

impl Line<'_> {
    /// The pixel at a place. Past the ends lies nothing when the blur fades, or else the last
    /// pixel goes on.
    fn pixel(&self, at: i32, fading: bool) -> Option<&Pixel> {
        let last = self.length - 1;
        let at = if fading { at } else { at.clamp(0, last) };
        (0..=last)
            .contains(&at)
            .then(|| self.pixels.get((self.first + at * self.stride) as usize))?
    }

    /// Adds two neighbours, `near` and the one behind it. The GPU reads them as one sample
    /// between them, so both count or neither, by where that sample lies.
    fn add(&self, sum: &mut Sum, at: i32, near: (i32, f32), far: (i32, f32), fading: bool) {
        let weight = near.1 + far.1;
        let between = at as f32 + 0.5 + (near.0 as f32 * near.1 + far.0 as f32 * far.1) / weight;
        let inside = between >= self.within.0 && between < self.within.1;
        if inside {
            for (step, weight) in [near, far] {
                let Some(pixel) = self.pixel(at + step, fading) else {
                    continue;
                };
                for (sum, value) in sum.color.iter_mut().zip(pixel) {
                    *sum += weight * value;
                }
            }
        }
        if inside || fading {
            sum.whole += weight;
        }
    }

    /// The color at `at` with what lies up to `reach` pixels to both sides.
    fn blurred(&self, at: i32, own: Pixel, reach: f32, fading: bool) -> Pixel {
        let deviation = (reach / 2.0).max(1.0);
        let last = reach.floor() as i32;
        let weight = |step: i32| {
            if step > last {
                return 0.0;
            }
            (-((step * step) as f32) / (2.0 * deviation * deviation)).exp()
        };
        let mut sum = Sum {
            color: own,
            whole: 1.0,
        };
        for step in (1..=last).step_by(2) {
            for side in [-1, 1] {
                let near = (side * step, weight(step));
                let far = (side * (step + 1), weight(step + 1));
                self.add(&mut sum, at, near, far, fading);
            }
        }
        sum.color.map(|value| value / sum.whole)
    }
}

/// One pass along rows or columns. `fading` counts what lies outside the box as transparent;
/// else only what lies inside counts.
fn pass(raster: &mut Raster, reaches: &[f32], on: Placed, across: bool, fading: bool) {
    let (width, height) = (raster.width, raster.height);
    let origin = raster.centre(0, 0);
    let place = |edge: Pixels, first: f32| (f32::from(edge) - first) * raster.scale + 0.5;
    let within = if across {
        (
            place(on.frame.left(), origin.0),
            place(on.frame.right(), origin.0),
        )
    } else {
        (
            place(on.frame.top(), origin.1),
            place(on.frame.bottom(), origin.1),
        )
    };
    let mut out = raster.pixels.clone();
    for row in 0..height {
        for column in 0..width {
            let index = (row * width + column) as usize;
            if reaches[index] < 1.0 {
                continue;
            }
            let (at, first, stride, length) = if across {
                (column, row * width, 1, width)
            } else {
                (row, column, width, height)
            };
            let line = Line {
                pixels: &raster.pixels,
                first,
                stride,
                length,
                within,
            };
            out[index] = line.blurred(at, raster.pixels[index], reaches[index], fading);
        }
    }
    raster.pixels = out;
}

/// Blurs `raster` by the ramp of the box `on` it, fading out at its edges or not.
pub(super) fn blur(raster: &mut Raster, ramp: &Ramp, on: Placed, fading: bool) {
    let reaches = reaches(raster, ramp, on);
    pass(raster, &reaches, on, true, fading);
    pass(raster, &reaches, on, false, fading);
}

/// Fills `layer` inside the rounded box with what `out` holds there, blurred by the ramp and
/// under its grain. Nothing beside the box takes part, except that a sample on its very edge
/// lies between a pixel inside and one outside.
pub(super) fn backdrop(layer: &mut Raster, out: &Raster, on: Placed, values: &Values, ramp: &Ramp) {
    let around = on.frame.dilate(gpui::px(1.0 / out.scale));
    let Some(mut inside) = sub_raster(out, around) else {
        return;
    };
    over_into(&mut inside, out, 1.0);
    blur(&mut inside, ramp, on, false);
    Grain::of(values).lay(&mut inside, on, Some(ramp));
    clip_into(layer, &inside, on.frame, elliptical_radii(values, on.frame));
}

/// The most the noise moves a channel at its full amount (`MaxGrainAmplitude`).
const AMPLITUDE: f32 = 0.176_776_7;

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The noise of a cell, from -1 to 1 and most often near 0.
fn noise((column, row): (f32, f32)) -> f32 {
    let fract = |value: f32| value - value.floor();
    let (x, y) = (column + 13.37, row + 29.71);
    let mut p = [fract(x * 0.1031), fract(y * 0.1030), fract(x * 0.0973)];
    let shift = p[0] * (p[1] + 33.33) + p[1] * (p[2] + 33.33) + p[2] * (p[0] + 33.33);
    for part in &mut p {
        *part += shift;
    }
    fract((p[0] + p[1]) * p[2]) + fract((p[0] + p[2]) * p[1]) - 1.0
}

/// How much noise lies over a blurred surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grain(f32);

impl Grain {
    pub(super) fn of(values: &Values) -> Self {
        Self(number(values, "grainTexture").map_or(0.0, |amount| amount.clamp(0.0, 1.0) as f32))
    }

    /// Whether it lies over the blurred content of the box.
    pub(super) fn shows(self, filter: &[Step]) -> bool {
        self.0 > 0.0 && filter.iter().any(|step| matches!(step, Step::Blur(_)))
    }

    /// Lays the noise over the colors of `raster`: less where the ramp blurs less.
    pub(super) fn lay(self, raster: &mut Raster, on: Placed, ramp: Option<&Ramp>) {
        if self.0 <= 0.0 {
            return;
        }
        let reaches = ramp.map(|ramp| (reaches(raster, ramp, on), ramp.deviation()));
        let device = raster.scale * on.unit;
        // A cell is half a pixel of the model wide, in whole pixels of the screen.
        let cell = (0.5 * device).round().max(1.0);
        let corner: Point<Pixels> = on.frame.origin;
        for row in 0..raster.height {
            for column in 0..raster.width {
                let index = (row * raster.width + column) as usize;
                let share = reaches.as_ref().map_or(1.0, |(reaches, most)| {
                    let full = (2.0 * most * device).min(FARTHEST);
                    (reaches[index] / full).clamp(0.0, 1.0) * smooth(1.0, 2.0, reaches[index])
                });
                let (x, y) = raster.centre(column, row);
                let at = |value: f32, start: Pixels| {
                    ((value - f32::from(start)) * raster.scale / cell).floor()
                };
                let delta = noise((at(x, corner.x), at(y, corner.y))) * AMPLITUDE * self.0 * share;
                speckle(&mut raster.pixels[index], delta);
            }
        }
    }
}

/// Moves the color of a pixel by `delta`, less near black and white.
fn speckle(pixel: &mut Pixel, delta: f32) {
    let alpha = pixel[3];
    if alpha <= 0.0 || delta == 0.0 {
        return;
    }
    let [red, green, blue, _] = pixel.map(|value| value / alpha);
    let luma = (0.2126 * red + 0.7152 * green + 0.0722 * blue).clamp(0.0, 1.0);
    let delta = delta * smooth(0.0, 0.12, luma) * (1.0 - smooth(0.88, 1.0, luma));
    for value in &mut pixel[..3] {
        *value = (*value / alpha + delta).clamp(0.0, 1.0) * alpha;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;
    use gpui::{Bounds, point, px};

    fn ramp(text: &str) -> Result<Option<Ramp>, ()> {
        let text = RValue::Keyword(format!("\"{text}\""));
        Ramp::of(&Values::from([("blurRamp".to_owned(), text)]))
    }

    fn sheet(side: f32) -> (Raster, Placed) {
        let frame = Bounds::from_corners(point(px(0.0), px(0.0)), point(px(side), px(side)));
        let raster = Raster::new(frame, 1.0).expect("raster");
        (raster, Placed { frame, unit: 1.0 })
    }

    #[test]
    fn a_ramp_runs_between_its_stops() {
        let down = ramp("linear 0 0 0 1, 0 0, 1 6")
            .expect("read")
            .expect("set");
        assert!(!down.backdrop);
        assert_eq!(down.at((5.0, 25.0), (10.0, 50.0)), 3.0);
        assert_eq!(down.at((5.0, 90.0), (10.0, 50.0)), 6.0);
        let around = ramp("backdrop radial 0.5 0.5 auto, 0.5 4, 1 0")
            .expect("read")
            .expect("set");
        assert!(around.backdrop);
        assert_eq!(around.at((20.0, 10.0), (40.0, 20.0)), 4.0);
        assert_eq!(around.at((27.5, 10.0), (40.0, 20.0)), 2.0);
        let line = ramp("linear 0px 10px 40px 10px, 0 0, 1 6")
            .expect("read")
            .expect("set");
        assert_eq!(line.at((20.0, 0.0), (80.0, 80.0)), 3.0);
        assert_eq!(ramp("linear 0 0 0 1, 0 0, 1 0"), Ok(None));
        assert_eq!(ramp("round 1 2, 0 0"), Err(()));
    }

    #[test]
    fn only_the_blurred_end_spreads_a_line() {
        let (mut raster, on) = sheet(60.0);
        for row in 0..60 {
            raster.pixels[row * 60 + 30] = [1.0; 4];
        }
        let down = ramp("linear 0 0 0 1, 0 0, 1 6")
            .expect("read")
            .expect("set");
        blur(&mut raster, &down, on, true);
        assert_eq!(raster.pixels[30][3], 1.0);
        assert_eq!(raster.pixels[26][3], 0.0);
        assert!(raster.pixels[50 * 60 + 26][3] > 0.02);
        assert!(raster.pixels[50 * 60 + 30][3] < 0.2);
    }

    #[test]
    fn a_blur_that_does_not_fade_keeps_an_even_surface() {
        let (mut raster, on) = sheet(20.0);
        raster.pixels.fill([0.4, 0.2, 0.1, 1.0]);
        let even = ramp("linear 0 0 0 1, 0 3, 1 3")
            .expect("read")
            .expect("set");
        let mut fading = Raster {
            pixels: raster.pixels.clone(),
            ..raster.empty_like()
        };
        blur(&mut raster, &even, on, false);
        assert!(
            raster
                .pixels
                .iter()
                .all(|p| (p[0] - 0.4).abs() < 1e-4 && p[3] > 0.999)
        );
        blur(&mut fading, &even, on, true);
        assert!(fading.pixels[0][3] < 0.5);
    }

    #[test]
    fn a_pair_of_pixels_across_the_edge_counts_by_where_it_is_read() {
        // Reach 2: the pair of 1 and 2 pixels away is read nearer to the first.
        let line = |within| Line {
            pixels: &[[1.0; 4]; 5],
            first: 0,
            stride: 1,
            length: 5,
            within,
        };
        let own = [0.0; 4];
        let both = line((0.0, 5.0)).blurred(2, own, 2.0, true)[3];
        let left = line((0.0, 3.6)).blurred(2, own, 2.0, true)[3];
        assert!((left - both / 2.0).abs() < 1e-6);
        assert_eq!(line((0.0, 4.0)).blurred(2, own, 2.0, true)[3], both);
        // Without fading, what is left out does not make the color thinner.
        let even = line((0.0, 3.6)).blurred(2, [1.0; 4], 2.0, false);
        assert!((even[3] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn grain_moves_middle_colors_and_neither_black_nor_white() {
        let (mut raster, on) = sheet(40.0);
        let spread = |raster: &Raster| {
            let values = raster.pixels.iter().map(|pixel| pixel[0]);
            values.clone().fold(0.0f32, f32::max) - values.fold(1.0f32, f32::min)
        };
        for (color, moves) in [(0.5, true), (0.0, false), (1.0, false)] {
            raster.pixels.fill([color, color, color, 1.0]);
            Grain(1.0).lay(&mut raster, on, None);
            let mean = raster.pixels.iter().map(|p| p[0]).sum::<f32>() / 1600.0;
            assert!((mean - color).abs() < 0.01);
            assert_eq!(spread(&raster) > 0.15, moves, "{color}");
            assert!(spread(&raster) <= 2.0 * AMPLITUDE + 1e-4);
        }
        // The noise ends where the ramp does not blur.
        raster.pixels.fill([0.5, 0.5, 0.5, 1.0]);
        let down = ramp("linear 0 0 0 1, 0 0, 1 6")
            .expect("read")
            .expect("set");
        Grain(1.0).lay(&mut raster, on, Some(&down));
        assert_eq!(raster.pixels[3][0], 0.5);
    }
}
