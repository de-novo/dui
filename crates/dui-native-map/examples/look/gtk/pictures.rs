//! Reads numbers from the pictures of the GTK reference host where GTK's API answers none: the
//! colors a control paints, its corners, and where its marks lie. The 2x pictures are read, in
//! points from the control's top left. A control drawn over black and over white gives the
//! opacity of each color as well.
use crate::nearest;
use dui_native_map::foundation::fact::FactValue as F;
use std::{f64::consts::PI, fs::File, io::BufReader, path::Path};

pub(crate) const MARGIN: f64 = 8.;
const SCALE: f64 = 2.;
type Rgb = [f64; 3];

pub(crate) fn round(value: f64, places: i32) -> f64 {
    let tens = 10f64.powi(places);
    nearest(value * tens) / tens
}
pub(crate) fn hex(values: &[f64]) -> String {
    let byte = |value: &f64| format!("{:02x}", nearest(*value).clamp(0., 255.) as u8);
    format!("#{}", values.iter().map(byte).collect::<String>())
}
/// The pixel of a 2x picture at a place in points.
fn device(value: f64) -> i64 {
    ((value + MARGIN) * SCALE + 1e-6).floor() as i64
}
/// How far apart two pixels are in the channel where they differ most.
fn away(one: Rgb, other: Rgb) -> f64 {
    let gaps = one
        .into_iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs());
    gaps.fold(0., f64::max)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl Rect {
    pub fn centre(self) -> (f64, f64) {
        (self.x + self.width / 2., self.y + self.height / 2.)
    }
    /// The box within a margin.
    pub fn inside(self, by: f64) -> Self {
        Self {
            x: self.x + by,
            y: self.y + by,
            width: self.width - 2. * by,
            height: self.height - 2. * by,
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Picture {
    pub width: i64,
    pub height: i64,
    pub channels: usize,
    pub pixels: Vec<u8>,
}
impl Picture {
    pub fn read(file: &Path) -> Result<Self, String> {
        let read = || -> Result<Self, String> {
            let file = File::open(file).map_err(|error| error.to_string())?;
            let picture = png::Decoder::new(BufReader::new(file)).read_info();
            let mut picture = picture.map_err(|error| error.to_string())?;
            let size = picture
                .output_buffer_size()
                .ok_or("the picture is too large")?;
            let mut pixels = vec![0; size];
            let frame = picture
                .next_frame(&mut pixels)
                .map_err(|error| error.to_string())?;
            let channels = match (frame.color_type, frame.bit_depth) {
                (png::ColorType::Rgb, png::BitDepth::Eight) => 3,
                (png::ColorType::Rgba, png::BitDepth::Eight) => 4,
                (color, depth) => {
                    return Err(format!("no colors of eight bits: {color:?}, {depth:?}"));
                }
            };
            Ok(Self {
                width: frame.width.into(),
                height: frame.height.into(),
                channels,
                pixels,
            })
        };
        read().map_err(|error| format!("{}: {error}", file.display()))
    }
    /// The pixel at a device place, or the nearest one of the edge.
    pub fn pixel(&self, x: i64, y: i64) -> Rgb {
        let row = y.min(self.height - 1).max(0) * self.width;
        let at = (row + x.min(self.width - 1).max(0)) as usize * self.channels;
        [0, 1, 2].map(|channel| self.pixels[at + channel].into())
    }
}

/// Pixels of one color in a line: the place of the first and their length, in points.
pub(crate) struct Run {
    pub start: f64,
    pub length: f64,
    pub color: String,
}
impl Run {
    pub fn fact(&self) -> F {
        F::List(vec![
            F::numeric(self.start),
            F::numeric(self.length),
            F::Text(self.color.clone()),
        ])
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Along {
    X,
    Y,
}

/// One control in one scheme: on the window, and on black and white when the host drew them.
pub(crate) struct Shot {
    pub seen: Picture,
    pub pair: Option<[Picture; 2]>,
}
impl Shot {
    pub fn read(base: &str) -> Result<Self, String> {
        let on = |ground| Picture::read(Path::new(&format!("{base}-on-{ground}@2x.png")));
        let pair = Path::new(&format!("{base}-on-black@2x.png")).exists();
        Ok(Self {
            seen: Picture::read(Path::new(&format!("{base}@2x.png")))?,
            pair: pair
                .then(|| Ok::<_, String>([on("black")?, on("white")?]))
                .transpose()?,
        })
    }
    pub fn color(&self, x: f64, y: f64) -> String {
        hex(&self.seen.pixel(device(x), device(y)))
    }
    /// The paint at a device pixel as red, green, blue and an opacity of 0 to 1: over black it
    /// shows `alpha * color`, and over white that and `(1 - alpha) * 255`.
    /// Without those pictures the paint is taken as opaque.
    fn ink(&self, x: i64, y: i64) -> [f64; 4] {
        let Some(pair) = &self.pair else {
            let [r, g, b] = self.seen.pixel(x, y);
            return [r, g, b, 1.];
        };
        let [black, white] = [0, 1].map(|at: usize| pair[at].pixel(x, y));
        let passed = white[0] - black[0] + white[1] - black[1] + white[2] - black[2];
        let alpha = 1. - passed / 765.;
        let [r, g, b] = black.map(|value| if alpha > 0.004 { value / alpha } else { 0. });
        [r, g, b, alpha]
    }
    pub fn opacity(&self, x: f64, y: f64) -> f64 {
        self.ink(device(x), device(y))[3]
    }
    /// The highest opacity in a box: that of its text or icon where a pixel is all ink.
    pub fn strongest(&self, area: Rect) -> f64 {
        let inks = places(area).map(|(x, y)| self.ink(x, y)[3]);
        round(inks.fold(0., f64::max), 3)
    }
    /// The paint at a point as #rrggbb, or #rrggbbaa when what is below shows through.
    pub fn paint(&self, (x, y): (f64, f64)) -> String {
        let [r, g, b, alpha] = self.ink(device(x), device(y));
        let byte = nearest(alpha * 255.);
        if byte <= 1. {
            "#00000000".to_owned()
        } else if byte >= 254. {
            hex(&[r, g, b])
        } else {
            hex(&[r, g, b, byte])
        }
    }
    /// The radius of the top left corner of a box: a circle leaves out (1 - pi / 4) r^2 of its
    /// square. In each row the pixels before the first one of the edge's full paint count.
    pub fn radius(&self, area: Rect) -> f64 {
        let (left, top, side) = corner(area);
        let share = self.shares(left, top, left + side - 1);
        let mut missing = 0.;
        for y in top..top + side {
            for x in left..left + side {
                let part = share(x, y);
                if part > 0.97 {
                    break;
                }
                missing += 1. - part;
            }
        }
        radius_of(missing)
    }
    /// How much of a pixel the box with this corner covers, as a share of the paint in the
    /// middle of its top edge: by opacity, or by color on a ground that is opaque.
    fn shares(&self, left: i64, top: i64, middle: i64) -> Box<dyn Fn(i64, i64) -> f64 + '_> {
        if self.pair.is_some() && self.ink(left, top)[3] < 0.5 {
            let full = self.ink(middle, top)[3];
            return Box::new(move |x, y| self.ink(x, y)[3] / full);
        }
        let ground = self.seen.pixel(left, top);
        let full = away(self.seen.pixel(middle, top), ground);
        if full == 0. {
            return Box::new(|_, _| 1.);
        }
        Box::new(move |x, y| away(self.seen.pixel(x, y), ground) / full)
    }
    /// The radius of a box that stands on its own shadow: a pixel of the corner lies outside
    /// when it is nearer to the white behind the shadow than to the box.
    pub fn shadowed_radius(&self, area: Rect) -> f64 {
        let (left, top, side) = corner(area);
        let own = self.ink(left + side - 1, top + 1)[3];
        let outside = |y| (left..left + side).take_while(move |x| self.ink(*x, y)[3] < own / 2.);
        radius_of((top..top + side).map(|y| outside(y).count()).sum::<usize>() as f64)
    }
    /// The runs of one color along a row or a column, between two points.
    pub fn runs(&self, along: Along, across: f64, from: f64, to: f64) -> Vec<Run> {
        let mut found: Vec<(i64, f64, [f64; 4])> = Vec::new();
        for at in device(from)..device(to) {
            let paint = match along {
                Along::X => self.ink(at, device(across)),
                Along::Y => self.ink(device(across), at),
            };
            let like = |last: &[f64; 4]| {
                let near = |channel: usize| {
                    let noise = if channel == 3 { 0.012 } else { 6. };
                    (last[channel] - paint[channel]).abs() <= noise
                };
                (0..4).all(near)
            };
            match found.last_mut() {
                Some((_, length, last)) if like(last) => *length += 1.,
                Some(_) | None => found.push((at, 1., paint)),
            }
        }
        let run = |(start, length, [r, g, b, alpha]): (i64, f64, [f64; 4])| Run {
            start: round(start as f64 / SCALE - MARGIN, 2),
            length: length / SCALE,
            color: if alpha >= 0.996 {
                hex(&[r, g, b])
            } else {
                hex(&[r, g, b, alpha * 255.])
            },
        };
        found.into_iter().map(run).collect()
    }
    /// The box around what the control draws in a box whose own color is at its first pixel.
    pub fn mark(&self, area: Rect) -> F {
        let ground = self.seen.pixel(device(area.x), device(area.y));
        let [mut left, mut top, mut right, mut bottom] = [i64::MAX, i64::MAX, -1, -1];
        let (mut ink, mut strongest, mut color) = (0., 0., ground);
        for (x, y) in places(area) {
            let pixel = self.seen.pixel(x, y);
            let away = away(pixel, ground);
            if away > strongest {
                (strongest, color) = (away, pixel);
            }
            if away > 12. {
                (left, top) = (left.min(x), top.min(y));
                (right, bottom) = (right.max(x), bottom.max(y));
                ink += away;
            }
        }
        if right < 0 {
            return F::Null;
        }
        let place = |at: i64| F::numeric(round(at as f64 / SCALE - MARGIN, 2));
        let length = |from: i64, to: i64| F::numeric((to - from + 1) as f64 / SCALE);
        F::object([
            ("x", place(left)),
            ("y", place(top)),
            ("width", length(left, right)),
            ("height", length(top, bottom)),
            (
                "area",
                F::numeric(round(ink / strongest / (SCALE * SCALE), 1)),
            ),
            ("color", F::Text(hex(&color))),
        ])
    }
}
/// The device pixels of a box, row by row.
fn places(area: Rect) -> impl Iterator<Item = (i64, i64)> {
    let columns = device(area.x)..device(area.x + area.width);
    let rows = device(area.y)..device(area.y + area.height);
    rows.flat_map(move |y| columns.clone().map(move |x| (x, y)))
}
/// The first pixel of a box and half of its shorter side.
fn corner(area: Rect) -> (i64, i64, i64) {
    let side = (area.width.min(area.height) / 2. * SCALE).floor();
    (device(area.x), device(area.y), side as i64)
}
fn radius_of(missing: f64) -> f64 {
    round((missing / (1. - PI / 4.)).sqrt() / SCALE, 2)
}
