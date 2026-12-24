//! Filter Effects 1 colour-matrix filters applied to each painted colour.
//!
//! `brightness()`, `contrast()`, `grayscale()`, `hue-rotate()`, `invert()`, `saturate()` and
//! `sepia()` are affine maps of the straight sRGB colour that leave alpha alone. Such a map
//! is linear on premultiplied colour, so it commutes with source-over compositing: filtering
//! every colour a subtree paints gives the same pixels as filtering the composited group,
//! as long as no step clamps. A map that sends every corner of the unit colour cube back
//! into the cube never clamps, so only lists made of such steps are painted this way. Every
//! other list needs a real group (see `effect_group`).
use gpui::RenderImage;
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

/// `out = m · [r, g, b, 1]` on straight sRGB components in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Matrix(pub(crate) [[f32; 4]; 3]);

const IDENTITY: Matrix = Matrix([
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
]);

/// Rec. 709 luma weights the specification's matrices are built from.
fn rotation(degrees: f32) -> Matrix {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Matrix([
        [
            0.213 + cos * 0.787 - sin * 0.213,
            0.715 - cos * 0.715 - sin * 0.715,
            0.072 - cos * 0.072 + sin * 0.928,
            0.0,
        ],
        [
            0.213 - cos * 0.213 + sin * 0.143,
            0.715 + cos * 0.285 + sin * 0.140,
            0.072 - cos * 0.072 - sin * 0.283,
            0.0,
        ],
        [
            0.213 - cos * 0.213 - sin * 0.787,
            0.715 - cos * 0.715 + sin * 0.715,
            0.072 + cos * 0.928 + sin * 0.072,
            0.0,
        ],
    ])
}

fn saturation(amount: f32) -> Matrix {
    let s = amount;
    Matrix([
        [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s, 0.0],
        [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s, 0.0],
        [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s, 0.0],
    ])
}

fn transfer(slope: f32, intercept: f32) -> Matrix {
    Matrix([
        [slope, 0.0, 0.0, intercept],
        [0.0, slope, 0.0, intercept],
        [0.0, 0.0, slope, intercept],
    ])
}

/// The amount of a function that takes one, clamped where the specification clamps it.
fn amount(operation: &Value, limit: Option<f32>) -> Option<f32> {
    let value = operation.get("amount")?.as_f64()? as f32;
    (value.is_finite() && value >= 0.0).then(|| limit.map_or(value, |limit| value.min(limit)))
}

/// A matrix of 20 numbers that leaves alpha alone and never reads it, or `None` for one that
/// needs the pixels of the group.
fn color_only(values: &Value) -> Option<Matrix> {
    let values: Vec<f32> = values
        .as_array()?
        .iter()
        .map(|value| value.as_f64().map(|value| value as f32))
        .collect::<Option<_>>()?;
    let [red, green, blue, alpha] = [0, 5, 10, 15].map(|at| values.get(at..at + 5));
    if alpha? != [0.0, 0.0, 0.0, 1.0, 0.0] {
        return None;
    }
    let row = |row: Option<&[f32]>| match row {
        Some(&[r, g, b, 0.0, offset]) => Some([r, g, b, offset]),
        Some(_) | None => None,
    };
    Some(Matrix([row(red)?, row(green)?, row(blue)?]))
}

/// One step of a filter list: an affine colour map, an alpha scale, or a step that needs
/// the pixels around it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Color(Matrix),
    Opacity(f32),
    /// Standard deviation in CSS pixels.
    Blur(f32),
    /// A blur of what is in the box alone: beside an edge the pixels inside count for more, and
    /// the edge stays as opaque as it was. Standard deviation in CSS pixels.
    BlurInside(f32),
    DropShadow {
        x: f32,
        y: f32,
        /// Standard deviation in CSS pixels: the function's third length.
        deviation: f32,
        /// `None` takes the element's `color`.
        color: Option<u32>,
    },
    /// The color where alpha lies between two shares, and nothing elsewhere.
    AlphaThreshold {
        least: f32,
        most: f32,
        color: u32,
    },
    /// How much the picture of the box is pulled away from an edge along each axis.
    EdgeStretch([f64; 2]),
    /// How far the last pixels of the box go on: left, top, right, bottom, in CSS pixels.
    EdgeExtend([f32; 4]),
    /// A system material over what is behind it.
    Tinted(Tinted),
    /// A brightness by a curve, for the materials of an iPhone.
    Toned(Toned),
}

/// Another brightness for each brightness, with a part of the color around it, in sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Toned {
    /// What becomes of 0, 1/4, 1/2, 3/4 and 1; straight lines join them.
    pub brightness: [f32; 5],
    /// The part that stays of how far a channel is from the brightness.
    pub color: f32,
    /// The grey behind what lets light through.
    pub ground: f32,
}

impl Toned {
    /// What it makes of a color, not premultiplied, that covers the share `alpha`. The result
    /// covers everything.
    pub(crate) fn over(self, color: [f32; 3], alpha: f32) -> [f32; 3] {
        let color = color.map(|part| part * alpha + self.ground * (1.0 - alpha));
        let luminance = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
        let place = luminance.clamp(0.0, 1.0) * 4.0;
        let from = (place as usize).min(3);
        let (low, high) = (self.brightness[from], self.brightness[from + 1]);
        let brightness = low + (high - low) * (place - from as f32);
        color.map(|part| brightness + self.color * (part - luminance))
    }
}

/// More saturation, a grey over it and a limit, all mixed in Display P3.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tinted {
    pub saturation: f32,
    pub grey: f32,
    /// The opacity of the grey.
    pub opacity: f32,
    pub limit: Option<Limit>,
}

/// The opaque grey that is mixed in last, by the blend mode `darken` or `lighten`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Limit {
    /// No channel is lighter.
    Most(f32),
    /// No channel is darker.
    Least(f32),
}

impl Tinted {
    /// What it makes of a color, not premultiplied, that covers the share `alpha`.
    pub(crate) fn over(self, color: [f32; 3], alpha: f32) -> ([f32; 3], f32) {
        let wide = crate::gradient::to_display_p3(color);
        let luminance = 0.2126 * wide[0] + 0.7152 * wide[1] + 0.0722 * wide[2];
        let covered = self.opacity + alpha * (1.0 - self.opacity);
        let mixed = wide.map(|part| {
            let vivid = luminance + self.saturation * (part - luminance);
            let sum = self.grey * self.opacity + vivid * alpha * (1.0 - self.opacity);
            if covered > 0.0 { sum / covered } else { 0.0 }
        });
        let (mixed, covered) = match self.limit {
            None => (mixed, covered),
            Some(limit) => {
                let (grey, held) = match limit {
                    Limit::Most(grey) => (grey, mixed.map(|part| part.min(grey))),
                    Limit::Least(grey) => (grey, mixed.map(|part| part.max(grey))),
                };
                let part = |held: f32| held * covered + grey * (1.0 - covered);
                (held.map(part), 1.0)
            }
        };
        (crate::gradient::from_display_p3(mixed), covered)
    }
}

/// The steps of a `filter` value, or `None` when one cannot be read. Lengths are already
/// resolved to pixels by the style reader.
pub(crate) fn steps(value: &Value, length: impl Fn(&Value) -> Option<f32>) -> Option<Vec<Step>> {
    let operations = value.get("operations")?.as_array()?;
    operations
        .iter()
        .map(|operation| {
            Some(match operation.get("kind")?.as_str()? {
                "brightness" => Step::Color(transfer(amount(operation, None)?, 0.0)),
                "contrast" => {
                    let c = amount(operation, None)?;
                    Step::Color(transfer(c, 0.5 - 0.5 * c))
                }
                "grayscale" => Step::Color(saturation(1.0 - amount(operation, Some(1.0))?)),
                "saturate" => Step::Color(saturation(amount(operation, None)?)),
                "sepia" => {
                    let a = 1.0 - amount(operation, Some(1.0))?;
                    Step::Color(Matrix([
                        [0.393 + 0.607 * a, 0.769 - 0.769 * a, 0.189 - 0.189 * a, 0.0],
                        [0.349 - 0.349 * a, 0.686 + 0.314 * a, 0.168 - 0.168 * a, 0.0],
                        [0.272 - 0.272 * a, 0.534 - 0.534 * a, 0.131 + 0.869 * a, 0.0],
                    ]))
                }
                "invert" => {
                    let a = amount(operation, Some(1.0))?;
                    Step::Color(transfer(1.0 - 2.0 * a, a))
                }
                "hueRotate" => {
                    let degrees = operation.get("degrees")?.as_f64()? as f32;
                    if !degrees.is_finite() {
                        return None;
                    }
                    Step::Color(rotation(degrees))
                }
                "colorMatrix" => Step::Color(color_only(operation.get("values")?)?),
                "alphaThreshold" => {
                    let share = |name: &str| {
                        let share = operation.get(name)?.as_f64()? as f32;
                        (0.0..=1.0).contains(&share).then_some(share)
                    };
                    Step::AlphaThreshold {
                        least: share("min")?,
                        most: share("max")?,
                        color: crate::parse_color(operation.get("color")?.as_str()?)?,
                    }
                }
                "opacity" => Step::Opacity(amount(operation, Some(1.0))?),
                "blur" => Step::Blur(length(operation.get("radius")?).filter(|r| *r >= 0.0)?),
                "dropShadow" => Step::DropShadow {
                    x: length(operation.get("x")?)?,
                    y: length(operation.get("y")?)?,
                    // Filter Effects 1 §drop-shadow(): the third length is the standard
                    // deviation itself, not a box-shadow blur radius.
                    deviation: operation
                        .get("blur")
                        .map_or(Some(0.0), &length)
                        .filter(|blur| *blur >= 0.0)?,
                    color: match operation.get("color") {
                        Some(color) => Some(crate::parse_color(color.as_str()?)?),
                        None => None,
                    },
                },
                "edgeStretch" => {
                    let amount = |axis: &str| {
                        let amount = operation.get(axis)?.as_f64()?;
                        (-1.0..=1.0).contains(&amount).then_some(amount)
                    };
                    match [amount("x")?, amount("y")?] {
                        [0.0, 0.0] => Step::Color(IDENTITY),
                        amounts => Step::EdgeStretch(amounts),
                    }
                }
                "edgeExtend" => {
                    let side = |side| length(operation.get(side)?).filter(|side| *side >= 0.0);
                    match [side("left")?, side("top")?, side("right")?, side("bottom")?] {
                        [0.0, 0.0, 0.0, 0.0] => Step::Color(IDENTITY),
                        sides => Step::EdgeExtend(sides),
                    }
                }
                _ => return None,
            })
        })
        .collect()
}

impl Matrix {
    /// `self ∘ inner`: apply `inner` first.
    pub(crate) fn after(&self, inner: &Matrix) -> Matrix {
        let mut out = [[0.0; 4]; 3];
        for (row, out) in out.iter_mut().enumerate() {
            for column in 0..4 {
                out[column] = (0..3)
                    .map(|k| self.0[row][k] * inner.0[k][column])
                    .sum::<f32>()
                    + if column == 3 { self.0[row][3] } else { 0.0 };
            }
        }
        Matrix(out)
    }

    pub(crate) fn map(&self, [red, green, blue]: [f32; 3]) -> [f32; 3] {
        self.0
            .map(|[r, g, b, offset]| r * red + g * green + b * blue + offset)
    }

    /// Whether every colour stays inside the unit cube, so no step ever clamps.
    pub(crate) fn keeps_cube(&self) -> bool {
        const SLACK: f32 = 1.0e-4;
        (0..8).all(|corner| {
            let point = [0, 1, 2].map(|bit| ((corner >> bit) & 1) as f32);
            self.map(point)
                .iter()
                .all(|&value| (-SLACK..=1.0 + SLACK).contains(&value))
        })
    }

    fn key(&self) -> [u32; 12] {
        let mut out = [0; 12];
        for (slot, value) in out.iter_mut().zip(self.0.iter().flatten()) {
            *slot = value.to_bits();
        }
        out
    }
}

/// The one matrix a list of steps paints per colour, or `None` when the list needs a group.
pub(crate) fn exact(steps: &[Step]) -> Option<Matrix> {
    steps.iter().try_fold(IDENTITY, |total, step| match step {
        Step::Color(matrix) if matrix.keeps_cube() => Some(matrix.after(&total)),
        Step::Color(_)
        | Step::Opacity(_)
        | Step::Blur(_)
        | Step::BlurInside(_)
        | Step::DropShadow { .. }
        | Step::AlphaThreshold { .. }
        | Step::EdgeStretch(_)
        | Step::EdgeExtend(_)
        | Step::Tinted(_)
        | Step::Toned(_) => None,
    })
}

thread_local! {
    static ACTIVE: RefCell<Option<Matrix>> = const { RefCell::new(None) };
}

/// Paints `paint` with `matrix` applied to every colour, after any filter already active
/// for an ancestor.
pub(crate) fn with<R>(matrix: Matrix, paint: impl FnOnce() -> R) -> R {
    let previous = ACTIVE.with(|active| {
        let previous = *active.borrow();
        let total = previous.map_or(matrix, |outer| outer.after(&matrix));
        *active.borrow_mut() = Some(total);
        previous
    });
    let out = paint();
    ACTIVE.with(|active| *active.borrow_mut() = previous);
    out
}

/// Paints an image whose colours have already been through the active filter, which would
/// otherwise apply to the image again.
pub(crate) fn once<R>(paint: impl FnOnce() -> R) -> R {
    let previous = ACTIVE.with(|active| active.borrow_mut().take());
    let out = paint();
    ACTIVE.with(|active| *active.borrow_mut() = previous);
    out
}

fn active() -> Option<Matrix> {
    ACTIVE.with(|active| *active.borrow())
}

/// Whether a colour filter applies to what is painted now.
pub(crate) fn filtering() -> bool {
    active().is_some()
}

fn channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// An `0xRRGGBBAA` colour through the active filter.
pub(crate) fn apply_u32(color: u32) -> u32 {
    let Some(matrix) = active() else {
        return color;
    };
    let [red, green, blue, alpha] = color.to_be_bytes();
    let [red, green, blue] = matrix.map([red, green, blue].map(|byte| f32::from(byte) / 255.0));
    u32::from_be_bytes([channel(red), channel(green), channel(blue), alpha])
}

const IMAGE_CACHE: usize = 64;
/// Filtered copies kept at most, in pixels.
const IMAGE_CACHE_PIXELS: usize = crate::raster::MAX_PIXELS;

/// A source image id and the filter matrix.
type ImageKey = (usize, [u32; 12]);

#[derive(Default)]
struct Images {
    pixels: usize,
    tick: u64,
    // Image ids are never reused, so an id names its source without keeping it alive.
    entries: BTreeMap<ImageKey, (u64, Arc<RenderImage>, usize)>,
}

thread_local! {
    static IMAGES: RefCell<Images> = RefCell::default();
}

/// Straight BGRA bytes through `matrix`.
pub(crate) fn filter_bgra(bytes: &mut [u8], matrix: &Matrix) {
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let [red, green, blue] =
            matrix.map([pixel[2], pixel[1], pixel[0]].map(|byte| f32::from(byte) / 255.0));
        pixel[0] = channel(blue);
        pixel[1] = channel(green);
        pixel[2] = channel(red);
    }
}

/// An image through the active filter. Results are cached per source image and filter,
/// within a count and pixel budget; the least recently used copy leaves first.
pub(crate) fn image(source: Arc<RenderImage>) -> Arc<RenderImage> {
    let Some(matrix) = active() else {
        return source;
    };
    let key = (source.id.0, matrix.key());
    if let Some(image) = IMAGES.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.tick += 1;
        let tick = cache.tick;
        cache.entries.get_mut(&key).map(|entry| {
            entry.0 = tick;
            entry.1.clone()
        })
    }) {
        return image;
    }
    let size = source.size(0);
    let (Ok(width), Ok(height)) = (u32::try_from(size.width.0), u32::try_from(size.height.0))
    else {
        return source;
    };
    let pixels = width as usize * height as usize;
    let Some(mut bytes) = source.as_bytes(0).map(<[u8]>::to_vec) else {
        return source;
    };
    filter_bgra(&mut bytes, &matrix);
    let Some(buffer) = image::RgbaImage::from_raw(width, height, bytes) else {
        return source;
    };
    let image = Arc::new(RenderImage::new(smallvec::SmallVec::from_elem(
        image::Frame::new(buffer),
        1,
    )));
    IMAGES.with(|cache| {
        let mut cache = cache.borrow_mut();
        while !cache.entries.is_empty()
            && (cache.entries.len() >= IMAGE_CACHE || cache.pixels + pixels > IMAGE_CACHE_PIXELS)
        {
            let Some(oldest) = cache
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.0)
                .map(|(key, _)| *key)
            else {
                break;
            };
            if let Some((_, old, old_pixels)) = cache.entries.remove(&oldest) {
                cache.pixels = cache.pixels.saturating_sub(old_pixels);
                crate::raster::discard(old);
            }
        }
        if pixels <= IMAGE_CACHE_PIXELS {
            cache.pixels += pixels;
            let tick = cache.tick;
            cache.entries.insert(key, (tick, image.clone(), pixels));
        } else {
            // Too large to keep: drawn this frame only.
            crate::raster::discard(image.clone());
        }
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(operations: Value) -> Vec<Step> {
        steps(&json!({ "operations": operations }), |length| {
            length.get("value")?.as_f64().map(|value| value as f32)
        })
        .expect("filter list")
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-3)
    }

    #[test]
    fn colour_functions_follow_the_filter_effects_matrices() {
        let one = |operation: Value| match &list(json!([operation]))[0] {
            Step::Color(matrix) => *matrix,
            other => panic!("not a colour step: {other:?}"),
        };
        let grey = one(json!({"kind":"grayscale","amount":1}));
        assert!(near(grey.map([1.0, 0.0, 0.0]), [0.2126, 0.2126, 0.2126]));
        assert!(near(
            one(json!({"kind":"invert","amount":1})).map([0.25, 0.5, 1.0]),
            [0.75, 0.5, 0.0]
        ));
        assert!(near(
            one(json!({"kind":"contrast","amount":0.5})).map([1.0, 0.0, 0.5]),
            [0.75, 0.25, 0.5]
        ));
        assert!(near(
            one(json!({"kind":"brightness","amount":0.5})).map([1.0, 0.5, 0.0]),
            [0.5, 0.25, 0.0]
        ));
        // A full turn and a zero amount are the identity.
        assert!(near(
            one(json!({"kind":"hueRotate","degrees":360})).map([0.2, 0.4, 0.6]),
            [0.2, 0.4, 0.6]
        ));
        assert!(near(
            one(json!({"kind":"sepia","amount":0})).map([0.2, 0.4, 0.6]),
            [0.2, 0.4, 0.6]
        ));
        // Amounts above 100% clamp for the functions the specification clamps.
        assert_eq!(
            one(json!({"kind":"grayscale","amount":3})),
            one(json!({"kind":"grayscale","amount":1}))
        );
    }

    #[test]
    fn a_matrix_that_leaves_alpha_alone_is_a_colour_map() {
        let mut values = vec![0.0; 20];
        (values[0], values[6], values[12], values[18]) = (0.5, 1.0, 0.25, 1.0);
        let list = list(json!([{"kind":"colorMatrix","values":values}]));
        let map = exact(&list).expect("a colour map");
        assert!(near(map.map([1.0, 0.5, 1.0]), [0.5, 0.5, 0.25]));
        // Alpha from the red channel needs the pixels of the group.
        values[15] = 0.2;
        let list = json!({"operations":[{"kind":"colorMatrix","values":values}]});
        assert_eq!(steps(&list, |_| None), None);
    }

    #[test]
    fn only_lists_that_never_clamp_paint_per_colour() {
        let exact_list = |operations: Value| exact(&list(operations));
        assert!(
            exact_list(json!([{"kind":"grayscale","amount":1},{"kind":"invert","amount":0.3}]))
                .is_some()
        );
        assert!(
            exact_list(
                json!([{"kind":"brightness","amount":0.8},{"kind":"contrast","amount":0.9}])
            )
            .is_some()
        );
        assert!(exact_list(json!([{"kind":"saturate","amount":0.5}])).is_some());
        for unsafe_step in [
            json!({"kind":"brightness","amount":1.5}),
            json!({"kind":"contrast","amount":2}),
            json!({"kind":"saturate","amount":2}),
            json!({"kind":"sepia","amount":1}),
            json!({"kind":"hueRotate","degrees":90}),
            json!({"kind":"opacity","amount":0.5}),
            json!({"kind":"blur","radius":{"value":2,"unit":"px"}}),
        ] {
            assert!(
                exact_list(json!([unsafe_step.clone()])).is_none(),
                "{unsafe_step}"
            );
        }
    }

    #[test]
    fn steps_apply_in_list_order_and_nest_inside_ancestors() {
        let total = exact(&list(json!([
            {"kind":"grayscale","amount":1},
            {"kind":"invert","amount":1}
        ])))
        .expect("exact");
        // Grey first, then inverted: pure red becomes 1 - 0.2126 on every channel.
        assert!(near(total.map([1.0, 0.0, 0.0]), [0.7874, 0.7874, 0.7874]));
        let invert = transfer(-1.0, 1.0);
        let half = transfer(0.5, 0.0);
        let color = with(invert, || with(half, || apply_u32(0xff0000ff)));
        // The inner element halves first, the ancestor inverts after.
        assert_eq!(color, 0x80ffffff);
        assert_eq!(apply_u32(0xff0000ff), 0xff0000ff);
    }

    #[test]
    fn an_image_of_filtered_colours_is_not_filtered_again() {
        with(transfer(0.5, 0.0), || {
            assert_eq!(apply_u32(0xff0000ff), 0x800000ff);
            assert_eq!(once(|| apply_u32(0x800000ff)), 0x800000ff);
            assert_eq!(apply_u32(0xff0000ff), 0x800000ff);
        });
    }

    #[test]
    fn drop_shadow_takes_its_third_length_as_the_deviation() {
        assert_eq!(
            list(
                json!([{"kind":"dropShadow","x":{"value":2,"unit":"px"},"y":{"value":-3,"unit":"px"},"blur":{"value":4,"unit":"px"}}])
            ),
            [Step::DropShadow {
                x: 2.0,
                y: -3.0,
                deviation: 4.0,
                color: None
            }]
        );
        assert!(
            steps(
                &json!({"operations":[{"kind":"blur","radius":{"value":-1,"unit":"px"}}]}),
                |l| l.get("value")?.as_f64().map(|v| v as f32)
            )
            .is_none()
        );
    }
}
