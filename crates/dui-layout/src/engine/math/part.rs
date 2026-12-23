//! A measured part of a formula and how it goes into the box around it.

use super::{
    edges::Styled,
    enlarge::Sign,
    metrics::{Arrangement, Metrics},
    operator::Core,
    prepare::{Notes, PlacedBar},
    stand_in::{declare, px, shapeless, word},
};
use dui_core::source_model::{self as sm, StyleProperty as P};

/// A part with the size of its margin box, ready to be placed.
pub(super) struct Part {
    pub(super) element: sm::Element,
    pub(super) metrics: Metrics,
    /// The operator the part stands for (§3.2.4.1).
    pub(super) core: Option<Core>,
    /// How far a large operator leans over the script below it.
    pub(super) italic: f64,
    /// The part is only space (§3.2.5.1).
    pub(super) space: bool,
    pub(super) zoom: f64,
    /// How far the part is drawn from its place.
    pub(super) nudge: (f64, f64),
}

/// What is inside a box, before its edges.
#[derive(Default)]
pub(super) struct Content {
    pub(super) arrangement: Arrangement,
    pub(super) parts: Vec<Part>,
    /// Children that take no place in the formula, and the text of a token.
    pub(super) others: Vec<sm::Node>,
    /// The baseline of the text of a token below the top of the content.
    pub(super) baseline: Option<f64>,
    /// The glyphs drawn for the part itself.
    pub(super) sign: Option<Sign>,
    pub(super) core: Option<Core>,
    pub(super) italic: f64,
    pub(super) space: bool,
}

/// The content box and what is above its baseline.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) ascent: f64,
}

impl Content {
    pub(super) fn frame(&self, own: Styled<'_>) -> Frame {
        let size = self.arrangement.size;
        let edges = own.edges();
        let across =
            edges.padding.left + edges.padding.right + edges.border.left + edges.border.right;
        let down =
            edges.padding.top + edges.padding.bottom + edges.border.top + edges.border.bottom;
        Frame {
            width: own.size([P::Width, P::MinWidth, P::MaxWidth], size.width, across),
            height: own.size(
                [P::Height, P::MinHeight, P::MaxHeight],
                size.ascent + size.descent,
                down,
            ),
            ascent: size.ascent,
        }
    }

    /// The children at their places in a content box, whose corner is `corner` from that of
    /// the box they are laid out against. `zoom` is that of the parent.
    pub(super) fn placed(self, frame: Frame, corner: (f64, f64), rtl: bool) -> Vec<sm::Node> {
        let Arrangement {
            size,
            places,
            centred,
            ..
        } = self.arrangement;
        let start = if centred {
            (frame.width - size.width) / 2.0
        } else {
            0.0
        };
        let mut children = Vec::with_capacity(self.parts.len() + self.others.len());
        for (part, place) in self.parts.into_iter().zip(places) {
            let x = start + place.x;
            let x = if rtl {
                frame.width - x - part.metrics.width
            } else {
                x
            };
            let y = frame.ascent + place.down - part.metrics.ascent;
            let mut element = part.element;
            let (right, down) = part.nudge;
            declare(&mut element, P::Position, word("absolute"));
            declare(&mut element, P::Left, px(corner.0 + x + right, part.zoom));
            declare(&mut element, P::Top, px(corner.1 + y + down, part.zoom));
            children.push(sm::Node::Element(element));
        }
        children.extend(self.others);
        children
    }

    /// Notes what the layout itself does not know of this content.
    pub(super) fn note(&self, id: &str, rtl: bool, notes: &mut Notes) {
        if let Some(baseline) = self.baseline {
            notes.baselines.insert(id.to_owned(), baseline);
        }
        if let Some(bar) = self.arrangement.bar {
            let top = self.arrangement.size.ascent - bar.up - bar.thickness / 2.0;
            let bar = PlacedBar {
                top,
                thickness: bar.thickness,
                span: bar.span,
                rtl,
            };
            notes.bars.insert(id.to_owned(), bar);
        }
        if let Some(sign) = &self.sign {
            notes.signs.insert(id.to_owned(), (sign.clone(), rtl));
        }
    }

    /// The box of a part with this content.
    pub(super) fn boxed(self, element: &sm::Element, own: Styled<'_>, notes: &mut Notes) -> Part {
        self.note(&element.id, own.rtl(), notes);
        let frame = self.frame(own);
        let edges = own.edges();
        let metrics = Metrics {
            width: edges.before() + frame.width + edges.after(),
            ascent: edges.above() + frame.ascent,
            descent: frame.height - frame.ascent + edges.below(),
        };
        let zoom = own.env.zoom;
        let mut out = shapeless(element);
        for (property, value) in [
            (P::Display, word("block")),
            (P::BoxSizing, word("content-box")),
            (P::Width, px(frame.width, zoom)),
            (P::Height, px(frame.height, zoom)),
        ] {
            declare(&mut out, property, value);
        }
        if self.baseline.is_some() {
            one_line(&mut out, own);
        }
        let (core, italic, space) = (self.core.clone(), self.italic, self.space);
        let corner = (edges.padding.left, edges.padding.top);
        out.children = self.placed(frame, corner, own.rtl());
        Part {
            element: out,
            metrics,
            core,
            italic,
            space,
            zoom,
            nudge: own.nudge(),
        }
    }
}

/// Keeps the text of a token on one line.
pub(super) fn one_line(element: &mut sm::Element, own: Styled<'_>) {
    let kept = matches!(
        own.word(P::WhiteSpace),
        Some("pre" | "pre-wrap" | "break-spaces")
    );
    let space = if kept { "pre" } else { "nowrap" };
    declare(element, P::WhiteSpace, word(space));
}
