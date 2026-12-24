//! How a vertical writing mode turns the horizontal layout of its boxes into place
//! (CSS Writing Modes 4 §3.1 and §6.4).
//!
//! A vertical subtree is laid out as horizontal-tb: its *logical* frame, where `x` runs
//! along the line (the inline axis) and `y` along the block axis. The block axis then runs
//! right to left (`vertical-rl`, `sideways-rl`) or left to right (`vertical-lr`,
//! `sideways-lr`), and the line runs top to bottom, or bottom to top in `sideways-lr`.

use crate::EdgeSizes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flow {
    VerticalRl,
    VerticalLr,
    SidewaysRl,
    SidewaysLr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    fn opposite(self) -> Side {
        match self {
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
        }
    }
}

/// How the glyphs of a turned piece of text lie: their tops face right after a clockwise
/// quarter turn and left after a counter-clockwise one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GlyphTurn {
    Clockwise,
    CounterClockwise,
}

impl Flow {
    pub(crate) fn from_keyword(keyword: &str) -> Option<Flow> {
        match keyword {
            "vertical-rl" => Some(Flow::VerticalRl),
            "vertical-lr" => Some(Flow::VerticalLr),
            "sideways-rl" => Some(Flow::SidewaysRl),
            "sideways-lr" => Some(Flow::SidewaysLr),
            _ => None,
        }
    }

    /// The physical side the logical side `logical` of the horizontal layout stands for.
    /// Logical top is block-start and logical left is the line's start in an ltr line
    /// (§6.4: line-left is the top, or the bottom in `sideways-lr`).
    pub(super) fn physical(self, logical: Side) -> Side {
        let (top, left) = match self {
            Flow::VerticalRl | Flow::SidewaysRl => (Side::Right, Side::Top),
            Flow::VerticalLr => (Side::Left, Side::Top),
            Flow::SidewaysLr => (Side::Left, Side::Bottom),
        };
        match logical {
            Side::Top => top,
            Side::Bottom => top.opposite(),
            Side::Left => left,
            Side::Right => left.opposite(),
        }
    }

    /// The logical side that stands for the physical side `physical`.
    pub(super) fn logical(self, physical: Side) -> Side {
        Side::ALL
            .into_iter()
            .find(|side| self.physical(*side) == physical)
            .unwrap_or(physical)
    }

    /// How text that is not upright turns (§5.1): clockwise, except in `sideways-lr`.
    pub(super) fn glyph_turn(self) -> GlyphTurn {
        match self {
            Flow::SidewaysLr => GlyphTurn::CounterClockwise,
            Flow::VerticalRl | Flow::VerticalLr | Flow::SidewaysRl => GlyphTurn::Clockwise,
        }
    }

    /// Whether the `sideways-*` mode turns every glyph (§3.1).
    pub(super) fn sideways(self) -> bool {
        matches!(self, Flow::SidewaysRl | Flow::SidewaysLr)
    }

    /// Whether the over side of a line is not where its block-start is mapped: in
    /// `vertical-lr` lines stack left to right but the glyph tops still face right, so the
    /// content of each line is mirrored within it (§4.2, line-over is right).
    pub(super) fn mirrors_lines(self) -> bool {
        self == Flow::VerticalLr
    }
}

/// A frame of the logical layout and where it is in the physical one.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub flow: Flow,
    /// The logical width and height of the frame.
    pub width: f64,
    pub height: f64,
}

/// A rectangle as `x`, `y`, `width`, `height`.
pub(super) type Rect = (f64, f64, f64, f64);

impl Frame {
    /// The distance of a logical rectangle from each logical side of the frame.
    fn distance(self, (x, y, width, height): Rect, side: Side) -> f64 {
        match side {
            Side::Top => y,
            Side::Bottom => self.height - y - height,
            Side::Left => x,
            Side::Right => self.width - x - width,
        }
    }

    /// The physical rectangle of a logical one, in the physical frame of size
    /// `height` × `width`.
    pub(super) fn rect(self, rect: Rect) -> Rect {
        (
            self.distance(rect, self.flow.logical(Side::Left)),
            self.distance(rect, self.flow.logical(Side::Top)),
            rect.3,
            rect.2,
        )
    }

    /// The physical x of a logical block-axis coordinate, and the physical y of a logical
    /// inline-axis coordinate.
    pub(super) fn x_of(self, y: f64) -> f64 {
        self.rect((0.0, y, 0.0, 0.0)).0
    }

    pub(super) fn y_of(self, x: f64) -> f64 {
        self.rect((x, 0.0, 0.0, 0.0)).1
    }

    pub(super) fn edges(self, logical: EdgeSizes) -> EdgeSizes {
        let get = |side: Side| match self.flow.logical(side) {
            Side::Top => logical.top,
            Side::Right => logical.right,
            Side::Bottom => logical.bottom,
            Side::Left => logical.left,
        };
        EdgeSizes {
            left: get(Side::Left),
            top: get(Side::Top),
            right: get(Side::Right),
            bottom: get(Side::Bottom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_rectangles_turn_into_the_physical_frame() {
        let frame = |flow| Frame {
            flow,
            width: 120.0,
            height: 64.0,
        };
        // A line 24 high at the block-start, 10 from the line start.
        let line = (10.0, 0.0, 50.0, 24.0);
        assert_eq!(frame(Flow::VerticalRl).rect(line), (40.0, 10.0, 24.0, 50.0));
        assert_eq!(frame(Flow::SidewaysRl).rect(line), (40.0, 10.0, 24.0, 50.0));
        assert_eq!(frame(Flow::VerticalLr).rect(line), (0.0, 10.0, 24.0, 50.0));
        assert_eq!(frame(Flow::SidewaysLr).rect(line), (0.0, 60.0, 24.0, 50.0));
        let edges = EdgeSizes {
            left: 1.0,
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
        };
        let turned = frame(Flow::VerticalRl).edges(edges);
        assert_eq!(
            (turned.left, turned.top, turned.right, turned.bottom),
            (4.0, 1.0, 2.0, 3.0)
        );
        let turned = frame(Flow::SidewaysLr).edges(edges);
        assert_eq!(
            (turned.left, turned.top, turned.right, turned.bottom),
            (2.0, 3.0, 4.0, 1.0)
        );
    }
}
