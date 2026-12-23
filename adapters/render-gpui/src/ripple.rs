//! The soft circle of light that spreads from a press, with glitter in its rim (source model
//! §7, paint `ripple`): the color at one point of its tile.
//!
//! The noise is that of Android's patterned ripple and Flutter's sparkling ink, whose formulas
//! are public (`RippleShader.java`, Apache-2.0, and `ink_sparkle.frag`, BSD). It is a hash, so
//! which pixel lights up hangs on the last bits of single precision. The order of the steps
//! below, with one rounding for a product and a sum, is that of Flutter's software renderer.

use crate::{RenderEnv, fill_length_px, gradient::center, parse_fill_color};
use serde_json::Value;
use std::f64::consts::PI;

pub(crate) fn is_ripple(paint: &Value) -> bool {
    paint.get("kind").and_then(Value::as_str) == Some("ripple")
}

/// `3 t² - 2 t³` between two edges.
fn smooth(from: f64, to: f64, value: f64) -> f64 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a circle shows at a distance from its middle.
fn circle(distance: f64, radius: f64, softness: f64) -> f64 {
    if radius <= 0.0 {
        return 0.0;
    }
    let (from, to) = (1.0 - softness / 2.0, 1.0 + softness / 2.0);
    if softness <= 0.0 {
        return f64::from(u8::from(distance < radius));
    }
    1.0 - smooth(from, to, distance / radius)
}

/// A round dot in each cell of a turned grid, which fades far into its neighbors.
struct Dots {
    middle: (f64, f64),
    turn: (f64, f64),
    cell: f64,
}

/// The dots lie on the tile as a square with this side.
const DOTS_TILE: f64 = 0.8;

impl Dots {
    /// `way` is where the middle stands and how far it goes along its angle with the phase.
    fn at(phase: f64, start: f64, way: (f64, f64), turned: (f64, f64), cell: f64) -> Self {
        let (speed, angle) = way;
        let middle = |along: f64| start + phase * speed * along;
        let (step, from) = turned;
        let turn = phase * step + from;
        Self {
            middle: (middle(angle.cos()), middle(angle.sin())),
            turn: (turn.cos(), turn.sin()),
            cell,
        }
    }

    fn light(&self, (x, y): (f64, f64)) -> f64 {
        let (cos, sin) = self.turn;
        let (across, down) = (self.middle.0 - x, self.middle.1 - y);
        let place = |turned: f64, middle: f64| (turned + middle).rem_euclid(self.cell) / DOTS_TILE;
        let half = self.cell / DOTS_TILE / 2.0;
        let radius = 0.65 * half;
        let left = place(cos * across + sin * down, self.middle.0) - half;
        let top = place(cos * down - sin * across, self.middle.1) - half;
        circle(left.hypot(top), radius, radius * 50.0)
    }
}

/// Patches of more and less light that drift over the tile.
struct Drift([Dots; 3]);

impl Drift {
    fn at(phase: f64) -> Self {
        const SIDE: f64 = 1.5;
        const STEP: f64 = PI / 128.0;
        let dots = |start, speed, angle, turned, cell| {
            Dots::at(phase, SIDE * start, (speed, SIDE * angle), turned, cell)
        };
        Self([
            dots(0.5, 0.01, 0.55, (STEP, 1.7 * PI), 0.17),
            dots(0.2, -0.0066, 0.45, (-STEP, 2.0 * PI), 0.2),
            dots(1.0, -0.0066, 0.35, (STEP, 2.75 * PI), 0.275),
        ])
    }

    /// `x` and `y` are shares of the tile.
    fn light(&self, x: f64, y: f64) -> f64 {
        let place = (x * DOTS_TILE, y * DOTS_TILE);
        let [first, second, third] = [0, 1, 2].map(|index| self.0[index].light(place));
        (0.45 + 0.4 * (first * first + second - third)).clamp(0.0, 1.0)
    }
}

fn fraction(value: f32) -> f32 {
    value - value.floor()
}

/// What is left of `value` after whole steps.
fn rest(value: f32, step: f32) -> f32 {
    (-step).mul_add((value / step).floor(), value)
}

/// Triangular noise from -1 to 1.
fn noise(x: f32, y: f32) -> f32 {
    let (x, y) = (fraction(x * 5.3987), fraction(y * 5.4421));
    let shift = y.mul_add(x + 21.5351, x * (y + 14.3137));
    let product = (x + shift) * (y + shift);
    fraction(product * 95.4307) + fraction(product * 75.049_61) - 1.0
}

struct Glitter {
    color: [f64; 4],
    strength: f64,
    thickness: f64,
    grain: f32,
    scattered: bool,
    density: f64,
    phase: f64,
    drift: Drift,
}

impl Glitter {
    fn read(paint: &Value, reach: f32, env: &RenderEnv) -> Option<Self> {
        let number = |name: &str| paint.get(name).and_then(Value::as_f64);
        let phase = number("phase")?;
        Some(Self {
            color: color(paint)?,
            strength: number("strength")?,
            thickness: f64::from(fill_length_px(paint.get("thickness"), reach, env)),
            grain: fill_length_px(paint.get("grain"), reach, env),
            scattered: paint.get("scattered") == Some(&Value::Bool(true)),
            density: number("density")?,
            phase,
            drift: Drift::at(phase),
        })
    }

    /// Whether one of the four layers of the noise is lit in the grain around a point.
    fn lit(&self, (x, y): (f32, f32), (width, height): (f32, f32)) -> bool {
        let place = |at: f32, side: f32| {
            let share = at * (1.0 / side);
            if self.grain <= 0.0 {
                return share;
            }
            let counted = if self.scattered { at } else { share };
            share - rest(counted, self.grain / side)
        };
        let noise = f64::from(noise(place(x, width), place(y, height)));
        let phase = f64::from((self.phase / 1000.0) as f32);
        (0..4).any(|layer| {
            let layer = f64::from(layer);
            let wave = if layer == 0.0 {
                0.0
            } else {
                (PI * (phase + 0.35 * layer)).sin()
            };
            let above = noise + wave - 0.1 * layer;
            (0.0..self.density).contains(&above)
        })
    }
}

fn color(paint: &Value) -> Option<[f64; 4]> {
    let (red, green, blue, alpha) = paint
        .get("color")
        .and_then(Value::as_str)
        .and_then(parse_fill_color)?;
    Some([red, green, blue, alpha].map(|channel| f64::from(channel) / 255.0))
}

fn premultiplied([red, green, blue, alpha]: [f64; 4], share: f64) -> [f64; 4] {
    [red * alpha, green * alpha, blue * alpha, alpha].map(|channel| channel * share)
}

/// The straight-alpha color at a point of a `width` × `height` tile.
pub(crate) fn sampler(
    paint: &Value,
    width: f32,
    height: f32,
    env: &RenderEnv,
) -> Option<impl Fn(f32, f32) -> [f32; 4] + use<>> {
    let reach = width.hypot(height) * std::f32::consts::FRAC_1_SQRT_2;
    let (left, top) = center(paint, width, height, env);
    let radius = f64::from(fill_length_px(paint.get("radius"), reach, env));
    let softness = paint.get("softness").and_then(Value::as_f64)?;
    let circle_color = match paint.get("color") {
        Some(_) => color(paint)?,
        None => [0.0; 4],
    };
    let glitter = match paint.get("glitter") {
        Some(glitter) => Some(Glitter::read(glitter, reach, env)?),
        None => None,
    };
    Some(move |x: f32, y: f32| {
        let distance = f64::from(x - left).hypot(f64::from(y - top));
        let mut out = premultiplied(circle_color, circle(distance, radius, softness));
        if let Some(glitter) = &glitter {
            let reach = |sign: f64| {
                let radius = (radius + sign * glitter.thickness).max(0.0);
                circle(distance, radius, softness)
            };
            let rim = (reach(1.0) - reach(-1.0)).clamp(0.0, 1.0);
            if rim > 0.0 && glitter.lit((x, y), (width, height)) {
                let drift = &glitter.drift;
                let share = drift.light(f64::from(x / width), f64::from(y / height));
                let share = glitter.strength * rim * share;
                let grain = premultiplied(glitter.color, share);
                out = [0, 1, 2, 3].map(|index| out[index] * (1.0 - share) + grain[index]);
            }
        }
        let [red, green, blue, alpha] = out;
        let straight = |channel: f64| if alpha > 0.0 { channel / alpha } else { 0.0 };
        [straight(red), straight(green), straight(blue), alpha].map(|channel| channel as f32)
    })
}

/// Why a ripple cannot be drawn.
pub(crate) fn unsupported_reason(paint: &Value, env: &RenderEnv) -> Option<&'static str> {
    let readable = sampler(paint, 1.0, 1.0, env).is_some();
    (!readable).then_some("the ripple has a value the painter cannot read")
}

#[cfg(test)]
#[path = "ripple/tests.rs"]
mod tests;
