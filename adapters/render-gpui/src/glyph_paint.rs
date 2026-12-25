//! Paint seen through glyph coverage: `background-clip: text` and `-webkit-text-stroke`.
//!
//! The line is already shaped and placed by dui-layout. Its glyph coverage comes from the
//! platform text system, like text shadows; the paint is composed on the CPU at device
//! resolution and drawn as one image per line.
use crate::glyph_tone::Tone;
use crate::raster::{self, Raster};
use crate::{RValue, RenderEnv};
use gpui::{App, Bounds, Pixels, Point, ShapedLine, Window, point, px};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

type Values = BTreeMap<String, RValue>;

/// A box whose background paints through the glyphs of its subtree.
pub(crate) struct TextBackground {
    /// The box's background area, or one per fragment of a box split over columns: the
    /// fragment, and the whole box laid end to end that its background is drawn as there.
    pub(crate) parts: Vec<(Bounds<Pixels>, Bounds<Pixels>)>,
    pub(crate) values: Rc<Values>,
    pub(crate) opacity: f32,
}

impl TextBackground {
    /// The background area for a line at `origin`: that of the fragment nearest to it. A
    /// line's origin may lie just outside its fragment, above it by the line's leading.
    fn bounds_at(&self, origin: Point<Pixels>) -> Option<Bounds<Pixels>> {
        let distance = |fragment: &Bounds<Pixels>| {
            let outside = |at: Pixels, low: Pixels, high: Pixels| {
                f32::from((low - at).max(at - high).max(Pixels::ZERO))
            };
            outside(origin.x, fragment.left(), fragment.right())
                + outside(origin.y, fragment.top(), fragment.bottom())
        };
        self.parts
            .iter()
            .min_by(|a, b| distance(&a.0).total_cmp(&distance(&b.0)))
            .map(|(_, area)| *area)
    }
}

thread_local! {
    // Boxes with `background-clip: text` whose subtree is being painted, outermost first.
    static BACKGROUNDS: RefCell<Vec<TextBackground>> = const { RefCell::new(Vec::new()) };
    // The ids of the boxes being painted, outermost first.
    static OPEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Ends a box's scope when dropped.
pub(crate) struct Scope(bool);

impl Drop for Scope {
    fn drop(&mut self) {
        OPEN.with(|open| open.borrow_mut().pop());
        if self.0 {
            BACKGROUNDS.with(|stack| stack.borrow_mut().pop());
        }
    }
}

/// Opens the scope of the box `id`. When its background paints through the glyphs of its
/// subtree, the lines painted inside the scope show it. `parts` are its fragments and the
/// background area of each, or its frame twice.
pub(crate) fn enter(
    id: &str,
    parts: Vec<(Bounds<Pixels>, Bounds<Pixels>)>,
    values: &Values,
    opacity: f32,
) -> Scope {
    OPEN.with(|open| open.borrow_mut().push(id.to_owned()));
    let clipped = clips_text(values);
    if clipped {
        BACKGROUNDS.with(|stack| {
            stack.borrow_mut().push(TextBackground {
                parts,
                values: Rc::new(values.clone()),
                opacity,
            });
        });
    }
    Scope(clipped)
}

/// Marks the box `id` as painting its own effect over its subtree, so the lines inside do
/// not take it a second time.
pub(crate) fn applied(id: &str) -> Scope {
    OPEN.with(|open| open.borrow_mut().push(id.to_owned()));
    Scope(false)
}

/// Whether the box's background paints through the glyphs of its subtree.
pub(crate) fn clips_text(values: &Values) -> bool {
    matches!(values.get("backgroundClip"), Some(RValue::Keyword(clip)) if clip == "text")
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

/// Whether the box `id` is being painted. Text of an inline element is painted by its
/// block, outside the scope of the inline element's own box.
pub(crate) fn is_open(id: &str) -> bool {
    OPEN.with(|open| open.borrow().iter().any(|open| open == id))
}

/// Everything about a shaped line that changes its coverage, without where it is painted:
/// each glyph's font, id and position.
fn line_key(text: &str, line: &gpui::LineLayout, device: f32) -> String {
    let glyphs: Vec<_> = line
        .runs
        .iter()
        .flat_map(|run| {
            run.glyphs.iter().map(move |glyph| {
                (
                    run.font_id,
                    glyph.id,
                    f32::from(glyph.position.x).to_bits(),
                    f32::from(glyph.position.y).to_bits(),
                )
            })
        })
        .collect();
    format!(
        "{text}@{:?}/{:?}*{device}:{glyphs:?}",
        line.font_size, line.ascent
    )
}

/// Where the pixels of a line at `origin` go: the device pixel its coverage is built from, in
/// points, and how far inside of that pixel the line starts. Glyphs stand at parts of a pixel
/// along the line and on whole ones across it, so the baseline is what is rounded. The coverage
/// is moved by the offset, so the cache survives scrolling and panning by whole pixels.
fn line_place(origin: Point<Pixels>, ascent: Pixels, device: f32) -> (Point<Pixels>, f32) {
    let left = f32::from(origin.x) * device;
    let column = left.floor();
    let baseline = (f32::from(origin.y + ascent) * device).round();
    let above = (f32::from(ascent) * device).round();
    let offset = point(px(column / device), px((baseline - above) / device));
    (offset, left - column)
}

/// Paints the background of every enclosing `background-clip: text` box through this line.
/// `inline` are the enclosing inline elements whose scope is not open, outermost first.
pub(crate) fn paint_backgrounds(
    line: &ShapedLine,
    origin: Point<Pixels>,
    inline: &[TextBackground],
    env: &RenderEnv,
    window: &mut Window,
    cx: &App,
) {
    let mut backgrounds = BACKGROUNDS.with(|stack| {
        stack
            .borrow()
            .iter()
            .filter_map(|entry| {
                let bounds = entry.bounds_at(origin)?;
                Some((bounds, entry.values.clone(), entry.opacity))
            })
            .collect::<Vec<_>>()
    });
    backgrounds.extend(inline.iter().filter_map(|entry| {
        let bounds = entry.bounds_at(origin)?;
        Some((bounds, entry.values.clone(), entry.opacity))
    }));
    if backgrounds.is_empty() {
        return;
    }
    let device = window.scale_factor();
    let (offset, start) = line_place(origin, line.ascent, device);
    let base = format!("{start}/{}", line_key(&line.text, line, device));
    for (bounds, values, opacity) in backgrounds {
        // The box in the coordinates the raster is built in.
        let bounds = Bounds {
            origin: bounds.origin - offset,
            size: bounds.size,
        };
        let key = format!(
            "clip:{base}|{bounds:?}*{opacity}/{}x{}/{}:{:?}|{:?}|{:?}|{}",
            env.width,
            env.height,
            env.root_font_size,
            values
                .get("backgroundColor")
                .or_else(|| values.get("background")),
            values.get("fillLayers"),
            crate::shared::elliptical_radii(&values, bounds),
            crate::effects::insets(&values),
        );
        let painted = raster::paint_cached(key, offset, window, || {
            let (mask, left, top) = crate::text_shadow::coverage_from(line, device, start, cx)?;
            let mut out = Raster::over_mask(&mask, (left, top), device);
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
            raster::report(
                "fillLayers",
                "background-clip: text exceeds raster limits or its glyphs are unavailable",
            );
        }
    }
}

/// How the edges of glyphs are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edges {
    /// Every pixel is ink or not.
    Hard,
    /// A pixel is as dark as it is covered.
    Plain,
    /// As Chrome draws the glyphs of text: coverage goes through the tone curve of the color.
    Toned,
}

/// Whether GPUI would misplace a glyph of the line. It cuts the fraction off a position left
/// of the window, which draws the glyph up to a pixel too far to the right.
pub(crate) fn starts_outside(line: &gpui::LineLayout, origin: Point<Pixels>, device: f32) -> bool {
    if origin.x >= px(0.0) || origin.x + line.width <= px(0.0) {
        return false;
    }
    line.runs.iter().flat_map(|run| &run.glyphs).any(|glyph| {
        let at = f32::from(origin.x + glyph.position.x) * device;
        at < 0.0 && (at * 4.0).round() % 4.0 != 0.0
    })
}

/// Draws a line of one color from the coverage of its glyphs. Returns `false` when it cannot.
pub(crate) fn paint_glyphs(
    line: &ShapedLine,
    edges: Edges,
    origin: Point<Pixels>,
    color: u32,
    window: &mut Window,
    cx: &App,
) -> bool {
    let colored = |run: &gpui::ShapedRun| run.glyphs.iter().any(|glyph| glyph.is_emoji);
    if line.runs.iter().any(colored) {
        return false;
    }
    let hard = edges == Edges::Hard;
    let device = window.scale_factor();
    let (mut offset, mut start) = line_place(origin, line.ascent, device);
    if hard {
        // Hard-edged glyphs only start at whole pixels.
        offset.x = px((f32::from(origin.x) * device).round() / device);
        start = 0.0;
    }
    let key = format!(
        "plain:{edges:?}|{start}|{color:08x}|{}",
        line_key(&line.text, line, device)
    );
    raster::paint_cached(key, offset, window, || {
        let (mask, x, y) = crate::text_shadow::coverage_from(line, device, start, cx)?;
        let (ink, tone) = (raster::color_pixel(color), Tone::of_color(color));
        Some(Raster {
            left: x,
            top: y,
            width: mask.width() as i32,
            height: mask.height() as i32,
            scale: device,
            place: crate::raster::Place::default(),
            pixels: mask
                .pixels()
                .map(|pixel| {
                    let coverage = f32::from(pixel.0[0]) / 255.0;
                    let coverage = match edges {
                        Edges::Hard => coverage.round(),
                        Edges::Plain => coverage,
                        Edges::Toned => tone.at(coverage),
                    };
                    ink.map(|part| part * coverage)
                })
                .collect(),
        })
    })
    .is_some()
}

/// The finest supersampling of a stroke; coarser ones are used when a line is too large.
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
/// `width` × `height` fine grid, averaged into `step`² blocks.
fn stroke_coverage(
    inside: &[bool],
    width: usize,
    height: usize,
    half: f32,
    step: usize,
) -> Vec<f32> {
    let to_inside = distance(width, height, |index| inside[index]);
    let to_outside = distance(width, height, |index| !inside[index]);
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

/// The stroke coverage of the glyphs `range` at `sample`× supersampling: device pixel
/// coverage values and the device rectangle (left, top, width, height) they fill.
type Piece = (Vec<f32>, (i32, i32, i32, i32));

fn stroke_piece(
    line: &ShapedLine,
    range: std::ops::Range<usize>,
    width: f32,
    (device, start): (f32, f32),
    sample: i32,
    cx: &App,
) -> Option<Piece> {
    let fine = device * sample as f32;
    let place = (fine, start * sample as f32);
    let (mask, left, top) = crate::text_shadow::coverage_of(line, place, cx, range)?;
    if mask.is_empty() {
        return Some((Vec::new(), (0, 0, 0, 0)));
    }
    let half = width * fine / 2.0;
    // Room for the outer half of the stroke, rounded out to whole device pixels.
    let pad = ((half.ceil() as i32 + 1 + sample) / sample) * sample;
    let align = |value: i32| value.div_euclid(sample) * sample;
    let (fine_left, fine_top) = (align(left) - pad, align(top) - pad);
    let fine_width = (left + mask.width() as i32 + pad - fine_left + sample - 1) / sample * sample;
    let fine_height = (top + mask.height() as i32 + pad - fine_top + sample - 1) / sample * sample;
    let cells = fine_width as usize * fine_height as usize;
    if cells > raster::MAX_PIXELS {
        return None;
    }
    let mut inside = vec![false; cells];
    for (x, y, coverage) in mask.enumerate_pixels() {
        let column = (left + x as i32 - fine_left) as usize;
        let row = (top + y as i32 - fine_top) as usize;
        inside[row * fine_width as usize + column] = coverage.0[0] >= 128;
    }
    let coverage = stroke_coverage(
        &inside,
        fine_width as usize,
        fine_height as usize,
        half,
        sample as usize,
    );
    Some((
        coverage,
        (
            fine_left / sample,
            fine_top / sample,
            fine_width / sample,
            fine_height / sample,
        ),
    ))
}

/// The stroke of the glyphs `range` in pieces that fit the limits: the finest
/// supersampling that fits, and halves of the range when none does.
fn stroke_pieces(
    line: &ShapedLine,
    range: std::ops::Range<usize>,
    width: f32,
    place: (f32, f32), // the device scale and where the line starts inside a pixel
    cx: &App,
    out: &mut Vec<Piece>,
) -> Option<()> {
    for sample in [SUPERSAMPLE, 2, 1] {
        if let Some(piece) = stroke_piece(line, range.clone(), width, place, sample, cx) {
            out.push(piece);
            return Some(());
        }
    }
    if range.len() < 2 {
        return None;
    }
    let middle = range.start + range.len() / 2;
    stroke_pieces(line, range.start..middle, width, place, cx, out)?;
    stroke_pieces(line, middle..range.end, width, place, cx, out)
}

/// Joins stroke pieces into one raster. Where pieces overlap the stroke is their union,
/// as one stroke of all the outlines is.
fn join_pieces(pieces: &[Piece], ink: raster::Pixel, device: f32) -> Option<Raster> {
    let drawn = pieces.iter().filter(|(coverage, _)| !coverage.is_empty());
    let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (_, (x, y, w, h)) in drawn.clone() {
        left = left.min(*x);
        top = top.min(*y);
        right = right.max(x + w);
        bottom = bottom.max(y + h);
    }
    if right <= left || bottom <= top {
        return Some(Raster {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            scale: device,
            place: crate::raster::Place::default(),
            pixels: Vec::new(),
        });
    }
    let (width, height) = (right - left, bottom - top);
    let count = (width as usize).checked_mul(height as usize)?;
    if count > raster::MAX_PIXELS {
        return None;
    }
    let mut total = vec![0.0f32; count];
    for (coverage, (x, y, w, _)) in drawn {
        for (index, &value) in coverage.iter().enumerate() {
            let (column, row) = (x - left + index as i32 % w, y - top + index as i32 / w);
            let slot = &mut total[(row * width + column) as usize];
            *slot = slot.max(value);
        }
    }
    Some(Raster {
        left,
        top,
        width,
        height,
        scale: device,
        place: crate::raster::Place::default(),
        pixels: total
            .into_iter()
            .map(|coverage| ink.map(|value| value * coverage))
            .collect(),
    })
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
    let (offset, start) = line_place(origin, line.ascent, device);
    let key = format!(
        "stroke:{start}/{}|{width}|{color:08x}",
        line_key(&line.text, line, device)
    );
    let painted = raster::paint_cached(key, offset, window, || {
        let glyphs = line.runs.iter().map(|run| run.glyphs.len()).sum::<usize>();
        let mut pieces = Vec::new();
        stroke_pieces(line, 0..glyphs, width, (device, start), cx, &mut pieces)?;
        join_pieces(&pieces, raster::color_pixel(color), device)
    });
    if painted.is_none() {
        raster::report(
            "textStrokeWidth",
            "text stroke exceeds raster limits or its glyphs are unavailable",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_keeps_its_part_of_a_pixel_along_it_and_none_across_it() {
        let at = |x: f32, y: f32, device: f32| {
            let (offset, start) = line_place(point(px(x), px(y)), px(11.6), device);
            (f32::from(offset.x), f32::from(offset.y), start)
        };
        assert_eq!(at(20.25, 30.0, 1.0), (20.0, 30.0, 0.25));
        // The baseline is at 42.0, the top of 12 rows above it at 30, not at the rounded 30.4.
        assert_eq!(at(20.75, 30.4, 1.0), (20.0, 30.0, 0.75));
        // 30.6 + 11.6 is 42.2: the line does not go down with its top.
        assert_eq!(at(20.0, 30.6, 1.0), (20.0, 30.0, 0.0));
        assert_eq!(at(20.75, 30.0, 2.0), (20.5, 30.0, 0.5));
    }

    #[test]
    fn a_box_that_applies_its_filter_is_open_for_its_text() {
        // A block with `filter: invert(1)` and black text: Chrome paints the text white, so
        // the line must not invert it a second time (it came out black).
        assert!(!is_open("filtered"));
        {
            let _applied = applied("filtered");
            assert!(is_open("filtered"));
            BACKGROUNDS.with(|stack| assert!(stack.borrow().is_empty()));
        }
        assert!(!is_open("filtered"));
    }

    #[test]
    fn a_transformed_descendant_does_not_take_the_background_around_it() {
        // Chrome: in `h1{background-clip:text}` with `AAA <span>MMMM</span>` green shows from
        // x 40 to 380, and only to 195.5 when the span has a transform.
        let bounds = |width: f32| {
            let area = Bounds {
                origin: gpui::point(gpui::px(0.0), gpui::px(0.0)),
                size: gpui::size(gpui::px(width), gpui::px(10.0)),
            };
            vec![(area, area)]
        };
        let open = || {
            BACKGROUNDS.with(|stack| {
                stack
                    .borrow()
                    .iter()
                    .filter_map(|entry| entry.bounds_at(gpui::point(gpui::px(0.5), gpui::px(0.5))))
                    .map(|area| f32::from(area.size.width))
                    .collect::<Vec<_>>()
            })
        };
        let mut values = Values::new();
        values.insert("backgroundClip".into(), RValue::Keyword("text".into()));
        let _heading = enter("heading", bounds(1.0), &values, 1.0);
        {
            let _transformed = suspend();
            assert!(open().is_empty());
            let _own = enter("own", bounds(2.0), &values, 1.0);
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

    fn layout(x: f32) -> gpui::LineLayout {
        let glyph = |id: u32, x: f32| gpui::ShapedGlyph {
            id: gpui::GlyphId(id),
            position: point(px(x), px(0.0)),
            index: 0,
            is_emoji: false,
        };
        gpui::LineLayout {
            font_size: px(16.0),
            runs: vec![gpui::ShapedRun {
                font_id: gpui::FontId(0),
                glyphs: [glyph(1, 0.0), glyph(2, x)].into_iter().collect(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn line_keys_follow_glyph_positions() {
        // Letter spacing moves glyphs without changing the text, fonts or glyph count.
        assert_ne!(
            line_key("ab", &layout(8.0), 2.0),
            line_key("ab", &layout(12.0), 2.0)
        );
        assert_eq!(
            line_key("ab", &layout(8.0), 2.0),
            line_key("ab", &layout(8.0), 2.0)
        );
    }

    #[test]
    fn only_a_glyph_inside_a_pixel_left_of_the_window_is_misplaced() {
        let mut line = layout(8.0);
        line.width = px(16.0);
        let outside = |x: f32| starts_outside(&line, point(px(x), px(0.0)), 1.0);
        assert!(outside(-6.65));
        assert!(!outside(-6.0), "whole pixels need no fraction");
        assert!(!outside(0.25), "inside the window");
        assert!(!outside(-40.5), "nothing of it shows");
    }

    #[test]
    fn stroke_pieces_join_as_one_stroke() {
        let ink = [1.0, 0.0, 0.0, 1.0];
        // Two pieces that overlap on one column: the union, not the sum, of their coverage.
        let left = (vec![0.5, 1.0], (0, 0, 2, 1));
        let right = (vec![1.0, 0.5], (1, 0, 2, 1));
        let empty = (Vec::new(), (0, 0, 0, 0));
        let joined = join_pieces(&[left, empty, right], ink, 1.0).expect("joined");
        assert_eq!((joined.left, joined.width, joined.height), (0, 3, 1));
        let alpha: Vec<f32> = joined.pixels.iter().map(|pixel| pixel[3]).collect();
        assert_eq!(alpha, [0.5, 1.0, 0.5]);
        // A piece beyond the limits fails instead of painting nothing.
        let wide = (vec![1.0], (0, 0, 1, 1));
        let far = (vec![1.0], (5000, 5000, 1, 1));
        assert!(join_pieces(&[wide, far], ink, 1.0).is_none());
    }

    #[test]
    fn a_stroke_straddles_the_outline() {
        // A 4×4 block of device pixels whose left half is ink, at 4× supersampling.
        let (width, height) = (16, 16);
        let inside: Vec<bool> = (0..width * height).map(|i| i % width < 8).collect();
        // One device pixel wide: half a device pixel to either side of the edge.
        let coverage = stroke_coverage(&inside, width, height, 2.0, 4);
        let row: Vec<f32> = coverage[0..4].to_vec();
        assert_eq!(row, [0.0, 0.5, 0.5, 0.0]);
    }
}
