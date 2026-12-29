//! The links between the cards of the map. They run at right angles through the gaps, so a
//! link never crosses a card between its ends.
use super::CardBox;
use crate::{layout::NodeMetrics, screen_graph::MapEdge, tokens::Palette};
use dui_render_gpui::viewer::dashes;
use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, Window, point, px};
use std::collections::BTreeMap;

pub(super) struct Links {
    pub edges: Vec<MapEdge>,
    /// The selected or hovered screen, whose links stand out.
    pub focus: Option<usize>,
    pub cards: BTreeMap<usize, CardBox>,
    pub card_width: f32,
    pub metrics: NodeMetrics,
    pub zoom: f32,
    /// Where the map starts in the window.
    pub pan: (f32, f32),
    pub colors: Palette,
}

/// Where a link leaves one card and reaches the other.
struct Ends {
    from: (f32, f32),
    to: (f32, f32),
    horizontal: bool,
}

impl Ends {
    /// The direction the link goes in, along its first axis.
    fn direction(&self) -> f32 {
        let forward = if self.horizontal {
            self.to.0 >= self.from.0
        } else {
            self.to.1 >= self.from.1
        };
        if forward { 1.0 } else { -1.0 }
    }
}

impl Links {
    pub fn paint(&self, window: &mut Window, bounds: Bounds<Pixels>) {
        for (idx, edge) in self.edges.iter().enumerate() {
            if let (Some(from), Some(to)) =
                (self.cards.get(&edge.from_idx), self.cards.get(&edge.to_idx))
            {
                self.paint_link(window, bounds, idx, edge, from, to);
            }
        }
    }

    fn paint_link(
        &self,
        window: &mut Window,
        bounds: Bounds<Pixels>,
        idx: usize,
        edge: &MapEdge,
        from: &CardBox,
        to: &CardBox,
    ) {
        let origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        let focused = self.focus.and_then(|id| edge.neighbor(id)).is_some();
        let width = (1.6 * self.zoom.sqrt()).clamp(1.2, 2.5) * if focused { 1.6 } else { 1.0 };
        let color = self.color(edge, focused);
        let ends = self.ends(from, to);
        let at = |(x, y): (f32, f32)| point(px(origin.0 + x), px(origin.1 + y));

        let mut line = PathBuilder::stroke(px(width));
        let mut corners = vec![at(ends.from)];
        corners.extend(self.corners(idx, &ends, from, to).into_iter().map(at));
        corners.push(at(ends.to));
        // Only a link that a run followed has an unbroken line.
        let dash = match edge.source.as_str() {
            "verified" => None,
            "inferred" => Some((3.0, 4.0)),
            _ => Some((8.0, 4.0)),
        };
        if let Some(dash) = dash {
            for (start, end) in dashes(&corners, dash, at(self.pan), bounds) {
                line.move_to(start);
                line.line_to(end);
            }
        } else {
            line.move_to(corners[0]);
            for corner in &corners[1..] {
                line.line_to(*corner);
            }
        }
        if let Ok(path) = line.build() {
            window.paint_path(path, color);
        }
        paint_arrow(window, origin, &ends, color);
    }

    fn color(&self, edge: &MapEdge, focused: bool) -> Hsla {
        let verified = edge.source == "verified";
        let mut color = if verified {
            self.colors.primary
        } else if focused {
            self.colors.foreground
        } else {
            self.colors.map_link
        };
        if !focused {
            color.a *= if self.focus.is_some() {
                0.08
            } else if verified {
                0.72
            } else {
                0.28
            };
        }
        color
    }

    /// The sides of the two cards that face each other along the longer distance.
    fn ends(&self, a: &CardBox, b: &CardBox) -> Ends {
        let width = self.card_width;
        let middle = |card: &CardBox| card.top + card.height * 0.5;
        let center = |card: &CardBox| card.left + width * 0.5;
        let horizontal = (b.left - a.left).abs() >= (b.top - a.top).abs();
        let (from, to) = if horizontal && b.left >= a.left {
            ((a.left + width, middle(a)), (b.left, middle(b)))
        } else if horizontal {
            ((a.left, middle(a)), (b.left + width, middle(b)))
        } else if b.top >= a.top {
            ((center(a), a.top + a.height), (center(b), b.top))
        } else {
            ((center(a), a.top), (center(b), b.top + b.height))
        };
        Ends {
            from,
            to,
            horizontal,
        }
    }

    fn corners(&self, idx: usize, ends: &Ends, a: &CardBox, b: &CardBox) -> Vec<(f32, f32)> {
        let ((sx, sy), (tx, ty)) = (ends.from, ends.to);
        if !ends.horizontal {
            let y = (sy + ty) * 0.5;
            return vec![(sx, y), (tx, y)];
        }
        let step = (self.metrics.card_width + self.metrics.col_gap) * self.zoom;
        if (b.left - a.left).abs() <= step * 1.1 {
            let x = (sx + tx) * 0.5;
            return vec![(x, sy), (x, ty)];
        }
        // Past a whole column: leave the card, cross in the gap over the target's row, enter.
        let stub = (self.metrics.col_gap * self.zoom * 0.34).clamp(10.0, 40.0);
        let exit = sx + ends.direction() * stub;
        let entry = tx - ends.direction() * stub;
        let y = self.gutter(idx, exit, entry, b);
        vec![(exit, sy), (exit, y), (entry, y), (entry, ty)]
    }

    /// The height at which a link crosses the columns between `exit` and `entry`: over the
    /// target's row, or past every card in between when one lies there.
    fn gutter(&self, idx: usize, exit: f32, entry: f32, target: &CardBox) -> f32 {
        const CLEARANCE: f32 = 6.0;
        let track = ((idx % 3) as f32 - 1.0) * 4.0;
        let wanted = target.top - (self.metrics.row_gap * self.zoom * 0.42).max(12.0) + track;
        let (low, high) = (exit.min(entry) + 2.0, exit.max(entry) - 2.0);
        let mut blocked = false;
        let (mut top, mut bottom) = (f32::INFINITY, f32::NEG_INFINITY);
        for card in self.cards.values() {
            if card.left + self.card_width > low && card.left < high {
                blocked |=
                    wanted >= card.top - CLEARANCE && wanted <= card.top + card.height + CLEARANCE;
                top = top.min(card.top);
                bottom = bottom.max(card.top + card.height);
            }
        }
        if !blocked {
            return wanted;
        }
        let spread = 5.0 * ((idx % 4) as f32);
        let above = top - 14.0 - spread;
        let below = bottom + 14.0 + spread;
        if (wanted - above).abs() <= (wanted - below).abs() {
            above
        } else {
            below
        }
    }
}

fn paint_arrow(window: &mut Window, origin: (f32, f32), ends: &Ends, color: Hsla) {
    const LENGTH: f32 = 6.0;
    let direction = ends.direction();
    let angle = if ends.horizontal {
        0.0_f32.atan2(direction)
    } else {
        direction.atan2(0.0)
    };
    let (x, y) = (origin.0 + ends.to.0, origin.1 + ends.to.1);
    let wing = |turn: f32| {
        point(
            px(x - LENGTH * (angle + turn).cos()),
            px(y - LENGTH * (angle + turn).sin()),
        )
    };
    let mut arrow = PathBuilder::fill();
    arrow.add_polygon(&[point(px(x), px(y)), wing(-0.5), wing(0.5)], true);
    if let Ok(path) = arrow.build() {
        window.paint_path(path, color);
    }
}
