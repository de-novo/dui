//! Paint seen through glyph coverage: `background-clip: text` and `-webkit-text-stroke`.
//!
//! The line is already shaped and placed by dui-layout. Its glyph coverage comes from the
//! platform text system, like text shadows; the paint is composed on the CPU at device
//! resolution and drawn as one image per line.
use crate::raster::{self, Raster};
use crate::{RValue, RenderEnv};
use gpui::{App, Bounds, Pixels, Point, ShapedLine, Window};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

type Values = BTreeMap<String, RValue>;

struct TextBackground {
    bounds: Bounds<Pixels>,
    values: Rc<Values>,
    opacity: f32,
}

thread_local! {
    // Boxes with `background-clip: text` whose subtree is being painted, outermost first.
    static BACKGROUNDS: RefCell<Vec<TextBackground>> = const { RefCell::new(Vec::new()) };
}

/// Ends a box's `background-clip: text` scope when dropped.
pub(crate) struct Scope(bool);

impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            BACKGROUNDS.with(|stack| stack.borrow_mut().pop());
        }
    }
}

/// Opens the scope of a box whose background paints through the glyphs of its subtree.
pub(crate) fn enter(bounds: Bounds<Pixels>, values: &Values, opacity: f32) -> Scope {
    let clipped =
        matches!(values.get("backgroundClip"), Some(RValue::Keyword(clip)) if clip == "text");
    if clipped {
        BACKGROUNDS.with(|stack| {
            stack.borrow_mut().push(TextBackground {
                bounds,
                values: Rc::new(values.clone()),
                opacity,
            });
        });
    }
    Scope(clipped)
}

/// Puts the suspended backgrounds back when dropped.
pub(crate) struct Suspended(Vec<TextBackground>);

impl Drop for Suspended {
    fn drop(&mut self) {
        let outer = std::mem::take(&mut self.0);
        BACKGROUNDS.with(|stack| stack.replace(outer));
    }
}

/// Leaves the backgrounds of the boxes around out of what is painted next. A box inside
/// that clips its own background to text still opens a scope.
pub(crate) fn suspend() -> Suspended {
    Suspended(BACKGROUNDS.with(RefCell::take))
}

fn report(reason: &str) {
    eprintln!("unrenderable glyph paint: {reason}");
}

fn line_key(line: &ShapedLine, origin: Point<Pixels>, device: f32) -> String {
    let fonts: Vec<_> = line
        .runs
        .iter()
        .map(|run| (run.font_id, run.glyphs.len()))
        .collect();
    format!(
        "{}@{:?}/{origin:?}*{device}:{fonts:?}",
        line.text, line.font_size
    )
}

/// A raster over a coverage mask placed at `origin`.
fn over_mask(
    mask: &image::GrayImage,
    (left, top): (i32, i32),
    origin: Point<Pixels>,
    device: f32,
) -> Raster {
    Raster {
        left: (f32::from(origin.x) * device).round() as i32 + left,
        top: (f32::from(origin.y) * device).round() as i32 + top,
        width: mask.width() as i32,
        height: mask.height() as i32,
        scale: device,
        pixels: vec![[0.0; 4]; mask.len()],
    }
}

/// Paints the background of every enclosing `background-clip: text` box through this line.
pub(crate) fn paint_backgrounds(
    line: &ShapedLine,
    origin: Point<Pixels>,
    env: &RenderEnv,
    window: &mut Window,
    cx: &App,
) {
    let backgrounds = BACKGROUNDS.with(|stack| {
        stack
            .borrow()
            .iter()
            .map(|entry| (entry.bounds, entry.values.clone(), entry.opacity))
            .collect::<Vec<_>>()
    });
    if backgrounds.is_empty() {
        return;
    }
    let device = window.scale_factor();
    let base = line_key(line, origin, device);
    for (bounds, values, opacity) in backgrounds {
        let key = format!(
            "clip:{base}|{bounds:?}*{opacity}/{}x{}/{}:{:?}|{:?}|{:?}",
            env.width,
            env.height,
            env.root_font_size,
            values
                .get("backgroundColor")
                .or_else(|| values.get("background")),
            values.get("fillLayers"),
            values.get("borderRadius"),
        );
        let painted = raster::paint_cached(key, window, || {
            let (mask, left, top) = crate::text_shadow::coverage(line, device, cx)?;
            let mut out = over_mask(&mask, (left, top), origin, device);
            if out.pixels.is_empty() {
                return Some(out);
            }
            crate::effects::background(&mut out, bounds, &values, env)?;
            for (pixel, coverage) in out.pixels.iter_mut().zip(mask.pixels()) {
                let coverage = f32::from(coverage.0[0]) / 255.0 * opacity;
                *pixel = pixel.map(|value| value * coverage);
            }
            Some(out)
        });
        if painted.is_none() {
            report("background-clip: text exceeds raster limits or its glyphs are unavailable");
        }
    }
}

/// Draws a line of one color from its plain coverage: without the smoothing the platform adds
/// to its text, or with hard edges. Returns `false` when it cannot.
pub(crate) fn paint_unsmoothed(
    line: &ShapedLine,
    hard: bool,
    origin: Point<Pixels>,
    color: u32,
    window: &mut Window,
    cx: &App,
) -> bool {
    let colored = |run: &gpui::ShapedRun| run.glyphs.iter().any(|glyph| glyph.is_emoji);
    if line.runs.iter().any(colored) {
        return false;
    }
    let device = window.scale_factor();
    let key = format!(
        "plain:{hard}|{color:08x}|{}",
        line_key(line, origin, device)
    );
    raster::paint_cached(key, window, || {
        let left = f32::from(origin.x) * device;
        let baseline = ((f32::from(origin.y) + f32::from(line.ascent)) * device).round();
        // Hard-edged glyphs only start at whole pixels.
        let start = if hard { 0.0 } else { left - left.floor() };
        let (mask, x, y) = crate::text_shadow::coverage_from(line, device, start, cx)?;
        let ink = raster::color_pixel(color);
        let ascent = (f32::from(line.ascent) * device).round();
        Some(Raster {
            left: if hard { left.round() } else { left.floor() } as i32 + x,
            top: (baseline - ascent) as i32 + y,
            width: mask.width() as i32,
            height: mask.height() as i32,
            scale: device,
            pixels: mask
                .pixels()
                .map(|pixel| {
                    let coverage = f32::from(pixel.0[0]) / 255.0;
                    let coverage = if hard { coverage.round() } else { coverage };
                    ink.map(|part| part * coverage)
                })
                .collect(),
        })
    })
    .is_some()
}

const SUPERSAMPLE: i32 = 4;

/// The squared distance to the nearest set cell along one row or column
/// (lower envelope of parabolas).
fn distance_1d(input: &[f32]) -> Vec<f32> {
    let count = input.len();
    let mut out = vec![0.0; count];
    let mut hull = vec![0usize; count];
    let mut bounds = vec![0.0f32; count + 1];
    let mut size = 0usize;
    for q in 0..count {
        if !input[q].is_finite() {
            continue;
        }
        loop {
            if size == 0 {
                hull[0] = q;
                bounds[0] = f32::NEG_INFINITY;
                bounds[1] = f32::INFINITY;
                size = 1;
                break;
            }
            let p = hull[size - 1];
            let s = ((input[q] + (q * q) as f32) - (input[p] + (p * p) as f32))
                / (2.0 * (q as f32 - p as f32));
            if s <= bounds[size - 1] {
                size -= 1;
                continue;
            }
            hull[size] = q;
            bounds[size] = s;
            bounds[size + 1] = f32::INFINITY;
            size += 1;
            break;
        }
    }
    if size == 0 {
        return vec![f32::INFINITY; count];
    }
    let mut k = 0;
    for (q, out) in out.iter_mut().enumerate() {
        while bounds[k + 1] < q as f32 {
            k += 1;
        }
        let p = hull[k];
        let d = q as f32 - p as f32;
        *out = d * d + input[p];
    }
    out
}

/// Euclidean distance from every cell to the nearest cell where `set` holds.
fn distance(width: usize, height: usize, set: impl Fn(usize) -> bool) -> Vec<f32> {
    let mut grid: Vec<f32> = (0..width * height)
        .map(|index| if set(index) { 0.0 } else { f32::INFINITY })
        .collect();
    for column in 0..width {
        let line: Vec<f32> = (0..height).map(|row| grid[row * width + column]).collect();
        for (row, value) in distance_1d(&line).into_iter().enumerate() {
            grid[row * width + column] = value;
        }
    }
    for row in 0..height {
        let line = distance_1d(&grid[row * width..(row + 1) * width]);
        grid[row * width..(row + 1) * width].copy_from_slice(&line);
    }
    grid.into_iter().map(f32::sqrt).collect()
}

/// Coverage of a stroke `half` cells to either side of the outline of `inside`, on the
/// `width` × `height` fine grid, averaged into `SUPERSAMPLE`² blocks.
fn stroke_coverage(inside: &[bool], width: usize, height: usize, half: f32) -> Vec<f32> {
    let to_inside = distance(width, height, |index| inside[index]);
    let to_outside = distance(width, height, |index| !inside[index]);
    let step = SUPERSAMPLE as usize;
    let (columns, rows) = (width / step, height / step);
    let mut out = vec![0.0; columns * rows];
    for row in 0..height {
        for column in 0..width {
            let index = row * width + column;
            // Distance from the cell centre to the outline, half a cell from either side.
            let edge = if inside[index] {
                to_outside[index] - 0.5
            } else {
                to_inside[index] - 0.5
            };
            if edge <= half {
                out[(row / step) * columns + column / step] += 1.0 / (step * step) as f32;
            }
        }
    }
    out
}

/// Strokes the glyph outlines of this line `width` CSS pixels wide, centred on the outline,
/// in `color`. Joins are round: the stroke is every point within half the width of the
/// outline.
pub(crate) fn paint_stroke(
    line: &ShapedLine,
    origin: Point<Pixels>,
    width: f32,
    color: u32,
    window: &mut Window,
    cx: &App,
) {
    if !(width > 0.0 && width.is_finite()) || color & 0xff == 0 {
        return;
    }
    let device = window.scale_factor();
    let key = format!(
        "stroke:{}|{width}|{color:08x}",
        line_key(line, origin, device)
    );
    let painted = raster::paint_cached(key, window, || {
        let fine = device * SUPERSAMPLE as f32;
        let (mask, left, top) = crate::text_shadow::coverage(line, fine, cx)?;
        let half = width * fine / 2.0;
        // Room for the outer half of the stroke, rounded out to whole device pixels.
        let pad = ((half.ceil() as i32 + 1 + SUPERSAMPLE) / SUPERSAMPLE) * SUPERSAMPLE;
        let align = |value: i32| value.div_euclid(SUPERSAMPLE) * SUPERSAMPLE;
        let (fine_left, fine_top) = (align(left) - pad, align(top) - pad);
        let fine_width = (left + mask.width() as i32 + pad - fine_left + SUPERSAMPLE - 1)
            / SUPERSAMPLE
            * SUPERSAMPLE;
        let fine_height = (top + mask.height() as i32 + pad - fine_top + SUPERSAMPLE - 1)
            / SUPERSAMPLE
            * SUPERSAMPLE;
        let cells = fine_width as usize * fine_height as usize;
        if cells > raster::MAX_PIXELS || mask.is_empty() {
            return (mask.is_empty()).then(|| Raster {
                left: 0,
                top: 0,
                width: 0,
                height: 0,
                scale: device,
                pixels: Vec::new(),
            });
        }
        let mut inside = vec![false; cells];
        for (x, y, coverage) in mask.enumerate_pixels() {
            let column = (left + x as i32 - fine_left) as usize;
            let row = (top + y as i32 - fine_top) as usize;
            inside[row * fine_width as usize + column] = coverage.0[0] >= 128;
        }
        let coverage = stroke_coverage(&inside, fine_width as usize, fine_height as usize, half);
        let ink = raster::color_pixel(color);
        Some(Raster {
            left: (f32::from(origin.x) * device).round() as i32 + fine_left / SUPERSAMPLE,
            top: (f32::from(origin.y) * device).round() as i32 + fine_top / SUPERSAMPLE,
            width: fine_width / SUPERSAMPLE,
            height: fine_height / SUPERSAMPLE,
            scale: device,
            pixels: coverage
                .into_iter()
                .map(|coverage| ink.map(|value| value * coverage))
                .collect(),
        })
    });
    if painted.is_none() {
        report("text stroke exceeds raster limits or its glyphs are unavailable");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transformed_descendant_does_not_take_the_background_around_it() {
        // Chrome: in `h1{background-clip:text}` with `AAA <span>MMMM</span>` green shows from
        // x 40 to 380, and only to 195.5 when the span has a transform.
        let bounds = |width: f32| Bounds {
            origin: gpui::point(gpui::px(0.0), gpui::px(0.0)),
            size: gpui::size(gpui::px(width), gpui::px(10.0)),
        };
        let open = || {
            BACKGROUNDS.with(|stack| {
                stack
                    .borrow()
                    .iter()
                    .map(|entry| f32::from(entry.bounds.size.width))
                    .collect::<Vec<_>>()
            })
        };
        let mut values = Values::new();
        values.insert("backgroundClip".into(), RValue::Keyword("text".into()));
        let _heading = enter(bounds(1.0), &values, 1.0);
        {
            let _transformed = suspend();
            assert!(open().is_empty());
            let _own = enter(bounds(2.0), &values, 1.0);
            assert_eq!(open(), [2.0]);
        }
        assert_eq!(open(), [1.0]);
    }

    #[test]
    fn distances_are_euclidean() {
        let set = [false, false, true, false, false, false, false, false, false];
        let out = distance(3, 3, |index| set[index]);
        assert_eq!(out[2], 0.0);
        assert_eq!(out[1], 1.0);
        assert!((out[3] - 5.0f32.sqrt()).abs() < 1.0e-6);
        assert!(distance(2, 1, |_| false).iter().all(|d| d.is_infinite()));
    }

    #[test]
    fn a_stroke_straddles_the_outline() {
        // A 4×4 block of device pixels whose left half is ink, at 4× supersampling.
        let (width, height) = (16, 16);
        let inside: Vec<bool> = (0..width * height).map(|i| i % width < 8).collect();
        // One device pixel wide: half a device pixel to either side of the edge.
        let coverage = stroke_coverage(&inside, width, height, 2.0);
        let row: Vec<f32> = coverage[0..4].to_vec();
        assert_eq!(row, [0.0, 0.5, 0.5, 0.0]);
    }
}
