//! GPUI painting of [`CardPaint`]: every shadow, box, border, outline, clip, text
//! fragment and replaced surface is painted at its `dui-layout` viewport coordinate,
//! uniformly scaled into the card frame. Nothing is laid out again here, and no
//! captured PNG is consulted.
//!
//! The primitives follow the shared GPUI painter (`adapters/render-gpui`): per-side
//! border rings split at the corner diagonals, dashed and dotted strokes along the
//! ring's centre line, outer drop shadows, outlines grown by `outline-offset`, rounded
//! `overflow` clips coalesced into device-pixel bands, decorated text at the exact
//! fragment baseline, and replaced content painted into its fitted rectangle.

use crate::model_card::{CardPaint, PaintOp, Radii, Rect, Stroke, StrokeStyle};
use gpui_kit::{
    App, BorderStyle, Bounds, BoxShadow, ContentMask, Corners, Edges, Font, FontFallbacks,
    FontStyle, FontWeight, Hsla, PathBuilder, Pixels, Point, SharedString, StrikethroughStyle,
    TextAlign, TextRun, UnderlineStyle, Window, canvas, fill, outline, point, prelude::*, px, quad,
    size, transparent_black,
};
use std::sync::Arc;

#[cfg(target_os = "macos")]
const SANS: &str = ".SystemUIFont";
#[cfg(not(target_os = "macos"))]
const SANS: &str = "Arial";
#[cfg(target_os = "macos")]
const MONO: &str = "Menlo";
#[cfg(not(target_os = "macos"))]
const MONO: &str = "DejaVu Sans Mono";
const SERIF: &str = "Times New Roman";
/// Glyph fallbacks for scripts the first family may lack (Korean, CJK, emoji).
const FALLBACKS: &[&str] = &[
    "Helvetica",
    "Arial",
    "Apple SD Gothic Neo",
    "Hiragino Sans",
    "PingFang SC",
    "Noto Sans CJK KR",
    "Apple Color Emoji",
];

fn hsla(rgba: u32) -> Hsla {
    gpui_kit::rgba(rgba).into()
}

/// First family of a CSS `font-family` stack, with generic families mapped to the
/// platform faces GPUI can resolve.
fn first_family(stack: &str) -> String {
    let first = stack
        .split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .find(|name| !name.is_empty())
        .unwrap_or("sans-serif");
    match first.to_ascii_lowercase().as_str() {
        "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif" | "sans-serif" => {
            SANS.to_owned()
        }
        "ui-monospace" | "monospace" => MONO.to_owned(),
        "serif" | "ui-serif" => SERIF.to_owned(),
        _ => first.to_owned(),
    }
}

fn font(stack: &str, weight: f32, italic: bool) -> Font {
    let family = first_family(stack);
    let mut fallbacks: Vec<String> = vec![SANS.to_owned()];
    fallbacks.extend(FALLBACKS.iter().map(|name| (*name).to_owned()));
    fallbacks.retain(|name| *name != family);
    Font {
        family: family.into(),
        features: Default::default(),
        fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
        weight: FontWeight(weight),
        style: if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
    }
}

/// Viewport-to-window mapping of one card.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    origin: (f32, f32),
    scale: f32,
}

impl Frame {
    fn bounds(self, rect: Rect) -> Bounds<Pixels> {
        Bounds {
            origin: point(
                px(self.origin.0 + rect.x * self.scale),
                px(self.origin.1 + rect.y * self.scale),
            ),
            size: size(px(rect.width * self.scale), px(rect.height * self.scale)),
        }
    }

    fn radii(self, radii: Radii) -> Radii {
        radii.map(|r| r * self.scale)
    }

    fn len(self, value: f32) -> f32 {
        value * self.scale
    }
}

fn corners(radii: Radii) -> Corners<Pixels> {
    Corners {
        top_left: px(radii[0]),
        top_right: px(radii[1]),
        bottom_right: px(radii[2]),
        bottom_left: px(radii[3]),
    }
}

fn inset_bounds(rect: Bounds<Pixels>, widths: [f32; 4]) -> Bounds<Pixels> {
    let [top, right, bottom, left] = widths;
    Bounds {
        origin: point(rect.origin.x + px(left), rect.origin.y + px(top)),
        size: size(
            (rect.size.width - px(left + right)).max(px(0.0)),
            (rect.size.height - px(top + bottom)).max(px(0.0)),
        ),
    }
}

/// Inner radii after insetting by side widths (CSS Backgrounds 3 §5.2).
fn inset_radii(radii: Radii, widths: [f32; 4]) -> Radii {
    let [top, right, bottom, left] = widths;
    [
        (radii[0] - top.max(left)).max(0.0),
        (radii[1] - top.max(right)).max(0.0),
        (radii[2] - bottom.max(right)).max(0.0),
        (radii[3] - bottom.max(left)).max(0.0),
    ]
}

/// Points of one side of a rounded rectangle, from the diagonal of its first corner
/// to the diagonal of its second. Splitting each corner at its diagonal gives adjoining
/// sides a common seam, also when their widths or colours differ.
fn side_points(rect: Bounds<Pixels>, radii: Radii, side: usize) -> Vec<Point<Pixels>> {
    let corners = [
        (rect.origin, radii[0], 1.0f32, 1.0f32),
        (rect.top_right(), radii[1], -1.0, 1.0),
        (rect.bottom_right(), radii[2], -1.0, -1.0),
        (rect.bottom_left(), radii[3], 1.0, -1.0),
    ];
    let mut points = Vec::new();
    for end in 0..2 {
        let (corner, r, sx, sy) = corners[(side + end) % 4];
        if r <= 0.0 {
            points.push(corner);
            continue;
        }
        for i in 0..=8 {
            let angle =
                (225.0 + side as f32 * 90.0 + (end as f32 + i as f32 / 8.0) * 45.0).to_radians();
            points.push(point(
                corner.x + px((sx + angle.cos()) * r),
                corner.y + px((sy + angle.sin()) * r),
            ));
        }
    }
    points
}

/// Centres of round dots spaced `step` apart along an open polyline.
fn dots_along(points: &[Point<Pixels>], step: f32) -> Vec<Point<Pixels>> {
    let mut dots = Vec::new();
    if step <= 0.0 || points.is_empty() {
        return dots;
    }
    let mut carry = 0.0f32;
    dots.push(points[0]);
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let dx = f32::from(b.x - a.x);
        let dy = f32::from(b.y - a.y);
        let length = (dx * dx + dy * dy).sqrt();
        if length <= 0.0 {
            continue;
        }
        let mut at = step - carry;
        while at <= length {
            let t = at / length;
            dots.push(point(a.x + px(dx * t), a.y + px(dy * t)));
            at += step;
        }
        carry = length - (at - step);
    }
    dots
}

fn add_circle(builder: &mut PathBuilder, center: Point<Pixels>, radius: f32) {
    let r = point(px(radius), px(radius));
    builder.move_to(point(center.x, center.y - px(radius)));
    builder.arc_to(
        r,
        px(0.0),
        false,
        true,
        point(center.x, center.y + px(radius)),
    );
    builder.arc_to(
        r,
        px(0.0),
        false,
        true,
        point(center.x, center.y - px(radius)),
    );
    builder.close();
}

/// Paint a border or outline ring at window coordinates. A uniform solid ring is one
/// quad; mixed colours split at the corner diagonals; dashed and dotted sides stroke
/// the ring's centre line.
fn paint_ring(rect: Bounds<Pixels>, radii: Radii, sides: [Stroke; 4], window: &mut Window) {
    let widths = sides.map(|side| side.width);
    let Some(first) = sides.iter().find(|side| side.width > 0.0) else {
        return;
    };
    let uniform = sides.iter().all(|side| {
        side.width <= 0.0 || (side.style == StrokeStyle::Solid && side.rgba == first.rgba)
    });
    if uniform {
        window.paint_quad(quad(
            rect,
            corners(radii),
            transparent_black(),
            Edges {
                top: px(widths[0]),
                right: px(widths[1]),
                bottom: px(widths[2]),
                left: px(widths[3]),
            },
            hsla(first.rgba),
            BorderStyle::Solid,
        ));
        return;
    }
    let inner = inset_bounds(rect, widths);
    let inner_radii = inset_radii(radii, widths);
    let half = widths.map(|w| w * 0.5);
    let middle = inset_bounds(rect, half);
    let middle_radii = inset_radii(radii, half);
    for (index, side) in sides.into_iter().enumerate() {
        if side.width <= 0.0 || side.rgba & 0xff == 0 {
            continue;
        }
        let ink = hsla(side.rgba);
        let built = match side.style {
            StrokeStyle::Solid => {
                let mut points = side_points(rect, radii, index);
                points.extend(side_points(inner, inner_radii, index).into_iter().rev());
                let mut builder = PathBuilder::fill();
                builder.add_polygon(&points, true);
                builder.build()
            }
            StrokeStyle::Dashed => {
                let step = side.width.max(0.5);
                let mut builder = PathBuilder::stroke(px(side.width))
                    .dash_array(&[px(step * 3.0), px(step * 2.0)]);
                builder.add_polygon(&side_points(middle, middle_radii, index), false);
                builder.build()
            }
            StrokeStyle::Dotted => {
                let mut builder = PathBuilder::fill();
                let dots = dots_along(
                    &side_points(middle, middle_radii, index),
                    side.width.max(0.5) * 2.0,
                );
                for dot in dots {
                    add_circle(&mut builder, dot, side.width * 0.5);
                }
                builder.build()
            }
        };
        if let Ok(path) = built {
            window.paint_path(path, ink);
        }
    }
}

fn corner_inset(radius: f32, distance: f32) -> f32 {
    if radius <= 0.0 || distance >= radius {
        return 0.0;
    }
    let t = 1.0 - distance.max(0.0) / radius;
    radius * (1.0 - (1.0 - t * t).sqrt())
}

/// Horizontal spans of a rounded clip, as disjoint device-pixel bands in window
/// coordinates. `ContentMask` is rectangular, so a rounded clip paints its contents
/// once per band of identical rows.
fn clip_bands(
    area: Bounds<Pixels>,
    radii: Radii,
    visible: Bounds<Pixels>,
    scale: f32,
) -> Vec<Bounds<Pixels>> {
    let mut bands = Vec::new();
    let visible = area.intersect(&visible);
    if visible.is_empty() {
        return bands;
    }
    if radii.iter().all(|r| *r <= 0.0) {
        bands.push(visible);
        return bands;
    }
    let snap = |p: Pixels| (f32::from(p) * scale).round() as i32;
    let first = snap(visible.top());
    let last = snap(visible.bottom());
    let mut start = first;
    let mut previous = (0, 0);
    for row in first..=last {
        let y = (row as f32 + 0.5) / scale;
        let top = y - f32::from(area.top());
        let bottom = f32::from(area.bottom()) - y;
        let left = corner_inset(radii[0], top).max(corner_inset(radii[3], bottom));
        let right = corner_inset(radii[1], top).max(corner_inset(radii[2], bottom));
        let span = (
            snap(area.left() + px(left)).max(snap(visible.left())),
            snap(area.right() - px(right)).min(snap(visible.right())),
        );
        if row > first && (span != previous || row == last) {
            let band = Bounds::from_corners(
                point(px(previous.0 as f32 / scale), px(start as f32 / scale)),
                point(px(previous.1 as f32 / scale), px(row as f32 / scale)),
            );
            if !band.is_empty() {
                bands.push(band);
            }
            start = row;
        }
        previous = span;
    }
    bands
}

fn ellipse(rect: Bounds<Pixels>, stroke: Option<f32>) -> Option<gpui_kit::Path<Pixels>> {
    let mut builder = stroke.map_or_else(PathBuilder::fill, |w| PathBuilder::stroke(px(w)));
    let (left, top) = (f32::from(rect.origin.x), f32::from(rect.origin.y));
    let (width, height) = (f32::from(rect.size.width), f32::from(rect.size.height));
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let center_x = left + width / 2.0;
    let radius = point(px(width / 2.0), px(height / 2.0));
    builder.move_to(point(px(center_x), px(top)));
    builder.arc_to(
        radius,
        px(0.0),
        true,
        true,
        point(px(center_x), px(top + height)),
    );
    builder.arc_to(radius, px(0.0), true, true, point(px(center_x), px(top)));
    builder.close();
    builder.build().ok()
}

/// Device-pixel rectangles of the lines GPUI draws with a run, for the run's shadow.
fn decoration_rects(
    line: &gpui_kit::ShapedLine,
    decoration: crate::model_card::Decoration,
    thickness: Pixels,
    scale: f32,
) -> Vec<(i32, i32, i32, i32)> {
    let device = |value: Pixels| (f32::from(value) * scale).round() as i32;
    let (width, height) = (device(line.width), device(thickness).max(1));
    if width <= 0 {
        return Vec::new();
    }
    let underline =
        gpui_kit::underline_y_offset(line.ascent + line.descent, line.ascent, line.descent);
    [
        (decoration.overline, px(0.0)),
        (decoration.underline, underline),
        (decoration.line_through, line.ascent * 0.75),
    ]
    .into_iter()
    .filter(|(drawn, _)| *drawn)
    .map(|(_, y)| (0, device(y), width, height))
    .collect()
}

fn paint_text_line(
    line: &gpui_kit::ShapedLine,
    // Left edge and baseline of the fragment, in window coordinates.
    anchor: Point<Pixels>,
    overline: Option<(Hsla, Pixels)>,
    shadows: crate::text_shadow::Shadows<'_>,
    window: &mut Window,
    cx: &mut App,
) {
    // A line height of ascent + descent puts the glyph baseline at origin.y + ascent,
    // so the fragment baseline is honoured exactly.
    let ascent = line.ascent;
    let descent = line.descent;
    let origin = point(anchor.x, anchor.y - ascent);
    shadows.paint(line, origin, window, cx);
    if let Some((ink, thickness)) = overline {
        window.paint_quad(fill(
            Bounds {
                origin,
                size: size(line.width, thickness),
            },
            ink,
        ));
    }
    let _ = line.paint(origin, ascent + descent, TextAlign::Left, None, window, cx);
}

fn paint_ops(ops: &[PaintOp], frame: Frame, window: &mut Window, cx: &mut App) {
    for op in ops {
        match op {
            PaintOp::Shadow {
                rect,
                radii,
                shadows,
            } => {
                let layers: Vec<BoxShadow> = shadows
                    .iter()
                    .map(|shadow| BoxShadow {
                        color: hsla(shadow.rgba),
                        offset: point(
                            px(frame.len(shadow.offset_x)),
                            px(frame.len(shadow.offset_y)),
                        ),
                        blur_radius: px(frame.len(shadow.blur)),
                        spread_radius: px(frame.len(shadow.spread)),
                        inset: false,
                    })
                    .collect();
                window.paint_drop_shadows(
                    frame.bounds(*rect),
                    corners(frame.radii(*radii)),
                    &layers,
                );
            }
            PaintOp::Fill { rect, rgba, radii } => {
                window.paint_quad(
                    fill(frame.bounds(*rect), hsla(*rgba))
                        .corner_radii(corners(frame.radii(*radii))),
                );
            }
            PaintOp::Border { rect, radii, sides } => {
                let sides = sides.map(|side| Stroke {
                    width: frame.len(side.width),
                    ..side
                });
                paint_ring(frame.bounds(*rect), frame.radii(*radii), sides, window);
            }
            PaintOp::Outline {
                rect,
                radii,
                stroke,
            } => {
                let stroke = Stroke {
                    width: frame.len(stroke.width),
                    ..*stroke
                };
                paint_ring(
                    frame.bounds(*rect),
                    frame.radii(*radii),
                    [stroke; 4],
                    window,
                );
            }
            PaintOp::Clip { rect, radii, ops } => {
                let bands = clip_bands(
                    frame.bounds(*rect),
                    frame.radii(*radii),
                    window.content_mask().bounds,
                    window.scale_factor(),
                );
                for band in bands {
                    window.with_content_mask(Some(ContentMask { bounds: band }), |window| {
                        paint_ops(ops, frame, window, cx);
                    });
                }
            }
            PaintOp::Text {
                x,
                baseline,
                text,
                font_family,
                font_size,
                font_weight,
                italic,
                rgba,
                decoration,
                decoration_rgba,
                text_shadows,
                ..
            } => {
                let size_px = frame.len(*font_size);
                // Sub-pixel glyphs are invisible; skipping them paints nothing invented.
                if size_px < 1.0 || text.is_empty() {
                    continue;
                }
                let line_ink = hsla(*decoration_rgba);
                let thickness = px((size_px / 16.0).max(1.0));
                let run = TextRun {
                    len: text.len(),
                    font: font(font_family, *font_weight, *italic),
                    color: hsla(*rgba),
                    background_color: None,
                    underline: decoration.underline.then_some(UnderlineStyle {
                        thickness,
                        color: Some(line_ink),
                        wavy: false,
                    }),
                    strikethrough: decoration.line_through.then_some(StrikethroughStyle {
                        thickness,
                        color: Some(line_ink),
                    }),
                };
                let line = window.text_system().shape_line(
                    SharedString::from(text.to_owned()),
                    px(size_px),
                    &[run],
                    None,
                );
                paint_text_line(
                    &line,
                    point(
                        px(frame.origin.0 + x * frame.scale),
                        px(frame.origin.1 + baseline * frame.scale),
                    ),
                    decoration.overline.then_some((line_ink, thickness)),
                    crate::text_shadow::Shadows {
                        layers: text_shadows,
                        scale: frame.scale,
                        ink: *rgba,
                        opacity: 1.,
                        decorations: decoration_rects(
                            &line,
                            *decoration,
                            thickness,
                            window.scale_factor(),
                        ),
                    },
                    window,
                    cx,
                );
            }
            PaintOp::Marker { rect, kind, rgba } => {
                let bounds = frame.bounds(*rect);
                let ink = hsla(*rgba);
                match kind.as_str() {
                    "square" => window.paint_quad(fill(bounds, ink)),
                    "disc" => {
                        if let Some(path) = ellipse(bounds, None) {
                            window.paint_path(path, ink);
                        }
                    }
                    "circle" => {
                        let stroke = frame.len(1.0).max(0.5);
                        let inner = inset_bounds(bounds, [stroke / 2.0; 4]);
                        if let Some(path) = ellipse(inner, Some(stroke)) {
                            window.paint_path(path, ink);
                        }
                    }
                    _ => {}
                }
            }
            PaintOp::Image {
                rect,
                draw,
                radii,
                raster,
                ..
            } => {
                let area = frame.bounds(*rect);
                let draw = frame.bounds(*draw);
                let radii = frame.radii(*radii);
                // Round only the content box, never the interior edges of a
                // letterboxed image.
                if area.intersect(&draw) == area {
                    window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                        let _ = window.paint_image(
                            area,
                            draw,
                            corners(radii),
                            raster.image.clone(),
                            0,
                            false,
                        );
                    });
                } else {
                    for band in clip_bands(
                        area,
                        radii,
                        window.content_mask().bounds,
                        window.scale_factor(),
                    ) {
                        window.with_content_mask(Some(ContentMask { bounds: band }), |window| {
                            let _ = window.paint_image(
                                draw,
                                draw,
                                Corners::default(),
                                raster.image.clone(),
                                0,
                                false,
                            );
                        });
                    }
                }
            }
            PaintOp::Placeholder { rect, reason } => {
                let bounds = frame.bounds(*rect);
                let mut marker = outline(bounds, hsla(0xd97706ff), BorderStyle::Dashed);
                marker.background = hsla(0xd9770622).into();
                window.paint_quad(marker);
                let size_px = frame.len(11.0);
                if size_px >= 1.0 && !reason.is_empty() {
                    let run = TextRun {
                        len: reason.len(),
                        font: font("monospace", 400.0, false),
                        color: hsla(0x92400eff),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let line = window.text_system().shape_line(
                        SharedString::from(reason.clone()),
                        px(size_px),
                        &[run],
                        None,
                    );
                    let _ = line.paint(
                        point(bounds.origin.x + px(frame.len(5.0)), bounds.origin.y),
                        bounds.size.height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
            }
        }
    }
}

/// Paint one card into `bounds`, scaling the model viewport to the bounds' width.
pub fn paint_card(paint: &CardPaint, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let frame = Frame {
        origin: (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
        scale: f32::from(bounds.size.width) / paint.viewport_width.max(1.0),
    };
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(fill(bounds, hsla(paint.canvas)));
        paint_ops(&paint.ops, frame, window, cx);
    });
}

/// A full-size GPUI element painting `paint` into its own bounds.
pub fn model_card_canvas(paint: Arc<CardPaint>) -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        move |bounds, _, window, cx| paint_card(&paint, bounds, window, cx),
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        }
    }

    #[test]
    fn generic_families_map_to_platform_faces() {
        assert_eq!(first_family("system-ui, sans-serif"), SANS);
        assert_eq!(first_family("\"Inter\", sans-serif"), "Inter");
        assert_eq!(first_family("ui-monospace, Menlo"), MONO);
        assert_eq!(first_family(""), SANS);
    }

    #[test]
    fn frame_maps_layout_geometry_uniformly() {
        let frame = Frame {
            origin: (10.0, 20.0),
            scale: 0.5,
        };
        let b = frame.bounds(Rect {
            x: 100.0,
            y: 40.0,
            width: 200.0,
            height: 60.0,
        });
        assert_eq!(b, bounds(60.0, 40.0, 100.0, 30.0));
        assert_eq!(frame.radii([8.0, 4.0, 0.0, 2.0]), [4.0, 2.0, 0.0, 1.0]);
    }

    #[test]
    fn side_contours_meet_at_corner_diagonals() {
        let rect = bounds(0.0, 0.0, 100.0, 50.0);
        let radii = [10.0, 10.0, 10.0, 10.0];
        for side in 0..4 {
            let this = side_points(rect, radii, side);
            let next = side_points(rect, radii, (side + 1) % 4);
            let end = this[this.len() - 1];
            let start = next[0];
            assert!(
                (f32::from(end.x - start.x)).abs() < 1e-3
                    && (f32::from(end.y - start.y)).abs() < 1e-3,
                "side {side} seam {end:?} != {start:?}"
            );
        }
        // Square corners use the corner point itself.
        let square = side_points(rect, [0.0; 4], 0);
        assert_eq!(
            square,
            vec![point(px(0.0), px(0.0)), point(px(100.0), px(0.0))]
        );
    }

    #[test]
    fn dotted_strokes_space_dots_by_twice_the_width() {
        let line = [point(px(0.0), px(0.0)), point(px(10.0), px(0.0))];
        let dots = dots_along(&line, 2.0);
        let xs: Vec<f32> = dots.iter().map(|p| f32::from(p.x)).collect();
        assert_eq!(xs, vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
    }

    #[test]
    fn inset_radii_shrink_by_the_wider_adjacent_side() {
        assert_eq!(
            inset_radii([10.0, 10.0, 10.0, 10.0], [2.0, 4.0, 1.0, 12.0]),
            [0.0, 6.0, 6.0, 0.0]
        );
    }

    #[test]
    fn rounded_clip_bands_follow_the_corner_curve() {
        let area = bounds(0.0, 0.0, 40.0, 40.0);
        let viewport = bounds(0.0, 0.0, 100.0, 100.0);
        let square = clip_bands(area, [0.0; 4], viewport, 1.0);
        assert_eq!(square, vec![area]);
        let bands = clip_bands(area, [10.0; 4], viewport, 1.0);
        assert!(bands.len() > 2, "{bands:?}");
        // The top band is inset by the radius curve; a middle band spans the width.
        let top = bands[0];
        assert!(top.origin.x > px(0.0) && top.right() < px(40.0), "{top:?}");
        assert!(
            bands
                .iter()
                .any(|band| band.origin.x == px(0.0) && band.right() == px(40.0))
        );
        for band in &bands {
            assert!(band.top() >= px(0.0) && band.bottom() <= px(40.0));
        }
        // Clips outside the visible mask produce nothing.
        assert!(clip_bands(area, [10.0; 4], bounds(50.0, 50.0, 10.0, 10.0), 1.0).is_empty());
    }
}
