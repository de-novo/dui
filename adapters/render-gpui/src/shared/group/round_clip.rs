//! The round corners of overflow clips.
//!
//! GPUI clips to rectangles only, so a round corner cuts whole pixels, where Chrome keeps the
//! share of each pixel inside the curve. A step that reaches past the curve of a corner is
//! painted by GPUI everywhere but in the square of that corner, which holds the step as the CPU
//! raster draws it under the same clips. A step that stays inside every curve needs the
//! rectangle of the clip alone. What the CPU raster does not draw keeps the row clip of
//! [`with_clip`](super::super::clips::with_clip).

use super::{
    Drawer, WindowGlyphs, clipped,
    description::{describe, describe_box, key_rect},
    head, isolation, layer, own,
    refusals::check,
    step_area,
};
use crate::{
    glyph_paint,
    paint_order::{Chain, Step},
    raster::{self, Raster},
    shared::{
        clips::overflow_clip,
        decorated_box::decorated_box,
        drawing::has_drawing,
        painter::SharedPainter,
        radii::{EllipticalRadii, corner_inset},
        style_values::{Rect, frame, number},
    },
    turns,
};
use gpui::{App, Bounds, Pixels, Point, RenderImage, Window, point, px};
use std::{fmt::Write as _, sync::Arc};

/// The most device pixels along a side of a corner drawn on the CPU.
const MAX_CORNER: f32 = 512.0;

/// The place and picture of what shows there.
struct Corner {
    at: Point<Pixels>,
    /// It was drawn just now, not found among those kept.
    drawn: bool,
    picture: Option<(Arc<RenderImage>, Rect)>,
}

/// The clips around a step.
struct Clips {
    areas: Vec<(Rect, EllipticalRadii)>,
}

impl<'a> SharedPainter<'a> {
    /// Paints a step, or a part of it, under the clips of `chain`.
    pub(in crate::shared) fn paint_clipped(
        &self,
        (step, chain): (&Step<'a>, &Chain<'a>),
        window: &mut Window,
        cx: &mut App,
        paint: &mut dyn FnMut(&mut Window, &mut App),
    ) {
        let corners = self.round_corners(step, chain, window);
        let Some((clips, squares)) = corners else {
            return self.within(chain, true, window, &mut |window| paint(window, cx));
        };
        // Nothing else is drawn in the squares, so they may come first.
        if turns::group(|| self.paint_corners((step, &clips), &squares, window, cx)) {
            self.within(chain, false, window, &mut |window| {
                outside(&squares, window, &mut |window| paint(window, cx));
            });
        } else {
            self.within(chain, true, window, &mut |window| paint(window, cx));
        }
    }

    /// Paints what the step shows in the corners; `false` when one of them cannot be drawn.
    fn paint_corners(
        &self,
        (step, clips): (&Step<'a>, &Clips),
        squares: &[Rect],
        window: &mut Window,
        cx: &App,
    ) -> bool {
        let mut corners = Vec::new();
        for square in squares {
            let Some(corner) = self.corner(step, clips, *square, window, cx) else {
                return false;
            };
            let drawn = corner.drawn;
            corners.push(corner);
            // The corners drawn so far are kept, so the next run gets further.
            if drawn && corners.len() < squares.len() && turns::late() {
                turns::again();
                return true;
            }
        }
        for corner in corners {
            let place = (corner.at, crate::warp_raster::Sampling::Supersampled);
            // A picture the window cannot take leaves its corner empty for this frame.
            let _ = raster::paint_at(corner.picture, place, window);
        }
        true
    }

    /// The clips and the squares of the corners to draw on the CPU; `None` when no clip is round
    /// or the row clip has to do.
    fn round_corners(
        &self,
        step: &Step<'a>,
        chain: &Chain<'a>,
        window: &Window,
    ) -> Option<(Clips, Vec<Rect>)> {
        if chain.is_none() || crate::transform::active() {
            return None;
        }
        let mask = crate::pen::mask(window);
        let clips = self.round_clips(chain, mask)?;
        if !self.draws_alone(step) || check(self, std::slice::from_ref(step), 0, None).is_some() {
            return None;
        }
        let device = window.scale_factor();
        let area = clipped(self, chain, step_area(self, step)).intersect(&mask);
        let squares = clips.touched(area, device);
        let most = px(MAX_CORNER / device);
        if squares
            .iter()
            .any(|square| square.size.width > most || square.size.height > most)
        {
            return None;
        }
        Some((clips, squares))
    }

    /// The clips of a chain, one of which is round.
    fn round_clips(&self, chain: &Chain<'a>, mask: Rect) -> Option<Clips> {
        let mut areas = Vec::new();
        let mut next = chain;
        while let Some(link) = next {
            let node = link.of.node;
            let values = self.values(node);
            if node.edge_cutout.is_some() || glyph_paint::clips_text(&values) {
                return None;
            }
            areas.extend(overflow_clip(node, &values, mask));
            next = &link.outer;
        }
        areas
            .iter()
            .any(|(_, radii)| *radii != EllipticalRadii::default())
            .then_some(Clips { areas })
    }

    /// Whether the CPU raster can draw the step without what lies behind it.
    fn draws_alone(&self, step: &Step<'a>) -> bool {
        let of = head(step).0;
        let node = of.node;
        match step {
            Step::Group(..) => {
                let inside = isolation::inside(self, node);
                // A group fades by its own opacity only.
                let own = own(self, node)
                    .and_then(|values| number(values, "opacity"))
                    .map_or(1.0, |opacity| opacity.clamp(0.0, 1.0) as f32);
                !layer(self, node)
                    && !inside.0
                    && !inside.1
                    && (own >= 1.0 || (own - of.opacity).abs() < 1e-4)
            }
            Step::Content(..) => !(self.is_image(node) && self.has_content(node)),
            Step::Decoration(..) | Step::Foreground(..) => {
                !self.context.nodes.get(&node.id).is_some_and(has_drawing)
            }
            Step::TableLines(..) | Step::Raised(..) | Step::Outline(..) => true,
        }
    }

    /// What a step shows in the square of a corner.
    fn corner(
        &self,
        step: &Step<'a>,
        clips: &Clips,
        square: Rect,
        window: &mut Window,
        cx: &App,
    ) -> Option<Corner> {
        let device = window.scale_factor();
        let tmp = web_time::Instant::now();
        let (local, at) = raster::local(square, device);
        let mut description = String::from("corner:");
        for (area, radii) in &clips.areas {
            let _ = write!(description, "{:?}{radii:?}", key_rect(*area, at));
        }
        {
            self.describe_step(step, square, at, &mut description);
        }
        let size = key_rect(local, Point::default());
        let _ = write!(description, "{size:?}");
        let key = self.group_key(&description, device);
        let mut drawn = false;
        let tmp_a = tmp.elapsed().as_secs_f64() * 1e3;
        let picture = raster::cached_image(key, window, |window| {
            drawn = true;
            let mut out = Raster::new(local, device)?;
            let web = self.context.web;
            self.draw_corner(&mut out, step, -at, &mut WindowGlyphs { window, cx, web })?;
            Some(out)
        })?;
        let tmp_b = tmp.elapsed().as_secs_f64() * 1e3;
        if tmp_b > 8.0 {
            println!("TMP corner {tmp_b:.1} text {tmp_a:.1} drawn {drawn} {:?} step {} group {}", local.size, head(step).0.node.id, matches!(step, Step::Group(..)));
        }
        Some(Corner { at, drawn, picture })
    }

    /// Draws a step under its clips on a raster of its own.
    pub(super) fn draw_corner(
        &self,
        out: &mut Raster,
        step: &Step<'_>,
        shift: Point<Pixels>,
        glyphs: &mut dyn super::Glyphs,
    ) -> Option<()> {
        let drawer = Drawer {
            painter: self,
            shift,
            page: None,
            cull: None,
            resampled: false,
        };
        drawer.steps(out, std::slice::from_ref(step), 1.0, glyphs)
    }

    /// What the picture of a step in `square` depends on. Boxes that look the same share it.
    fn describe_step(&self, step: &Step<'a>, square: Rect, at: Point<Pixels>, out: &mut String) {
        let of = head(step).0;
        let kind = match step {
            Step::Decoration(..) => 'd',
            Step::TableLines(..) => 't',
            Step::Content(..) => 'c',
            Step::Raised(..) => 'r',
            Step::Outline(..) => 'o',
            Step::Foreground(..) => 'f',
            Step::Group(..) => 'g',
        };
        let node = of.node;
        // Beside the box itself: its place when it is painted elsewhere, its parts, and what
        // tells an empty cell from another one.
        let _ = write!(
            out,
            "{kind}{}{:?}{:?}{:?}{:?}{}",
            of.opacity,
            key_rect(frame(&decorated_box(node)), at),
            node.block_fragments,
            node.gaps,
            node.tag,
            node.children.is_empty(),
        );
        match step {
            Step::Group(..) => describe(self, node, at, Some(square), out),
            Step::Raised(_, container, _) => {
                describe_box(self, node, at, Some(square), out);
                let _ = write!(out, "{}", node.id);
                describe_box(self, container, at, Some(square), out);
            }
            Step::Decoration(..)
            | Step::TableLines(..)
            | Step::Content(..)
            | Step::Outline(..)
            | Step::Foreground(..) => describe_box(self, node, at, Some(square), out),
        }
    }
}

impl Clips {
    /// The squares of the corners whose curve cuts something of `area`, on whole device pixels
    /// and apart from each other.
    fn touched(&self, area: Rect, device: f32) -> Vec<Rect> {
        let mut squares: Vec<Rect> = Vec::new();
        for (clip, radii) in &self.areas {
            for (index, radius) in radii.all().into_iter().enumerate() {
                if radius.horizontal <= 0.0 || radius.vertical <= 0.0 {
                    continue;
                }
                let (right, below) = (index == 1 || index == 2, index >= 2);
                let part = area.intersect(clip);
                let across = if right {
                    clip.right() - part.right()
                } else {
                    part.left() - clip.left()
                };
                let down = if below {
                    clip.bottom() - part.bottom()
                } else {
                    part.top() - clip.top()
                };
                let inset = corner_inset(radius, f32::from(down));
                if part.is_empty()
                    || f32::from(across) >= radius.horizontal
                    || f32::from(down) >= radius.vertical
                    || inset + 1.0 / device <= f32::from(across)
                {
                    continue;
                }
                let (width, height) = (px(radius.horizontal), px(radius.vertical));
                let corner = Bounds {
                    origin: point(
                        if right {
                            clip.right() - width
                        } else {
                            clip.left()
                        },
                        if below {
                            clip.bottom() - height
                        } else {
                            clip.top()
                        },
                    ),
                    size: gpui::size(width, height),
                };
                add_apart(&mut squares, on_pixels(corner, device));
            }
        }
        squares
    }
}

/// The whole device pixels that `area` touches.
fn on_pixels(area: Rect, device: f32) -> Rect {
    // Noise does not reach into the next pixel.
    let noise = 1.0 / 128.0;
    let low = |at: Pixels| px((f32::from(at) * device + noise).floor() / device);
    let high = |at: Pixels| px((f32::from(at) * device - noise).ceil() / device);
    Bounds::from_corners(
        point(low(area.left()), low(area.top())),
        point(high(area.right()), high(area.bottom())),
    )
}

/// Adds `square`, joined with those it overlaps.
fn add_apart(squares: &mut Vec<Rect>, mut square: Rect) {
    while let Some(index) = squares
        .iter()
        .position(|other| !other.intersect(&square).is_empty())
    {
        square = square.union(&squares.swap_remove(index));
    }
    squares.push(square);
}

/// The rectangles of `area` outside `squares`, which lie apart from each other.
fn around(area: Rect, squares: &[Rect]) -> Vec<Rect> {
    let mut rows: Vec<Pixels> = squares
        .iter()
        .flat_map(|square| [square.top(), square.bottom()])
        .filter(|&row| row > area.top() && row < area.bottom())
        .chain([area.top(), area.bottom()])
        .collect();
    rows.sort_by(|a, b| f32::from(*a).total_cmp(&f32::from(*b)));
    rows.dedup();
    let mut parts = Vec::new();
    for pair in rows.windows(2) {
        let (top, bottom) = (pair[0], pair[1]);
        let mut holes: Vec<_> = squares
            .iter()
            .filter(|square| square.top() < bottom && square.bottom() > top)
            .map(|square| (square.left(), square.right()))
            .collect();
        holes.sort_by(|a, b| f32::from(a.0).total_cmp(&f32::from(b.0)));
        let mut left = area.left();
        for (start, end) in holes.into_iter().chain([(area.right(), area.right())]) {
            let right = start.min(area.right());
            if right > left {
                parts.push(Bounds::from_corners(point(left, top), point(right, bottom)));
            }
            left = left.max(end);
        }
    }
    parts
}

/// Paints everywhere but in `squares`.
fn outside(squares: &[Rect], window: &mut Window, paint: &mut dyn FnMut(&mut Window)) {
    if squares.is_empty() {
        return paint(window);
    }
    for bounds in around(crate::pen::mask(window), squares) {
        crate::pen::masked(window, bounds, &mut *paint);
    }
}

#[cfg(test)]
mod tests;
