//! The sizes of one item: from its cross size through the ratio, or from its content.

use super::words::Words;
use crate::engine::{
    intrinsic_limits::Intrinsic,
    output::LayoutError,
    solver::compute_tree_layout,
    tree_build::{builder::Builder, item_context::length},
};
use taffy::{
    AbsoluteAxis, AvailableSpace, NodeId,
    prelude::{Dimension, LengthPercentageAuto, Size, Style},
};

/// A size of the border box with its limits. Percentages of something unknown count as `auto`.
#[derive(Clone, Copy)]
pub(super) struct Extent {
    pub(super) own: Option<f32>,
    pub(super) least: Option<f32>,
    pub(super) most: Option<f32>,
}

impl Extent {
    pub(super) fn limit(&self, value: f32) -> f32 {
        value
            .min(self.most.unwrap_or(f32::INFINITY))
            .max(self.least.unwrap_or(0.0))
    }
}

pub(super) struct Item {
    pub(super) node: NodeId,
    pub(super) line: NodeId,
    pub(super) main: AbsoluteAxis,
    /// The style without the ratio, of the border box.
    pub(super) plain: Style,
    /// Width by height of the box that the ratio is about.
    pub(super) ratio: f32,
    pub(super) outside: Size<f32>,
    pub(super) along: Extent,
    pub(super) along_words: Words,
    pub(super) across: Extent,
    pub(super) across_words: Words,
    pub(super) basis_word: Option<Intrinsic>,
    /// The cross size where it does not depend on the main size, before and within its limits.
    pub(super) wanted: Option<f32>,
    pub(super) definite: Option<f32>,
    /// The width for the item in the container.
    pub(super) room: f32,
    pub(super) stretched: bool,
    pub(super) scrolls: bool,
    /// The line is as large as the container, less these margins of the item.
    pub(super) fills: Option<f32>,
}

impl Item {
    /// A size of the one axis from one of the other.
    pub(super) fn through(&self, to: AbsoluteAxis, other: f32) -> f32 {
        let inner = (other - self.outside.get_abs(to.other_axis())).max(0.0);
        let through = match to {
            AbsoluteAxis::Horizontal => inner * self.ratio,
            AbsoluteAxis::Vertical => inner / self.ratio,
        };
        through + self.outside.get_abs(to)
    }

    /// The size of the box around its content, without limits.
    pub(super) fn measured(
        &self,
        builder: &mut Builder<'_>,
        size: Size<Option<f32>>,
        width: AvailableSpace,
    ) -> Result<Size<f32>, LayoutError> {
        let mut probe = self.plain.clone();
        probe.min_size = Size::auto();
        probe.max_size = Size::auto();
        probe.size = size.map(|size| size.map_or(Dimension::auto(), Dimension::length));
        let own = builder.tree.style(self.node)?.clone();
        builder.tree.set_style(self.node, probe)?;
        let available = Size {
            width,
            height: AvailableSpace::MaxContent,
        };
        compute_tree_layout(&mut builder.tree, self.node, available, builder.measurer)?;
        let size = builder.tree.layout(self.node)?.size;
        builder.tree.set_style(self.node, own)?;
        Ok(size)
    }

    /// A main size of the content, within the limits of the cross size carried over.
    pub(super) fn within_cross_limits(&self, size: f32) -> f32 {
        let limit = |limit: Option<f32>| limit.map(|limit| self.through(self.main, limit));
        let most = limit(self.across.most).unwrap_or(f32::INFINITY);
        size.min(most).max(limit(self.across.least).unwrap_or(0.0))
    }

    /// The main size under which the content does not let the item shrink. A known cross size
    /// gives at least its share by the ratio.
    fn least_content(&self, builder: &mut Builder<'_>) -> Result<f32, LayoutError> {
        match self.main {
            AbsoluteAxis::Horizontal => {
                let word = Intrinsic::MinContent;
                let width = self.content_width(builder, word, self.definite)?;
                Ok(match self.definite {
                    Some(definite) => width.max(self.through(self.main, definite)),
                    None => self.within_cross_limits(width),
                })
            }
            AbsoluteAxis::Vertical => {
                let width = match self.definite {
                    Some(definite) => definite,
                    None => self.automatic_width(builder)?,
                };
                let known = Size {
                    width: Some(width),
                    height: None,
                };
                let room = AvailableSpace::Definite(self.room);
                let height = self.measured(builder, known, room)?.height;
                Ok(self.within_cross_limits(height.max(self.through(self.main, width))))
            }
        }
    }

    /// The style with which the line is shared out.
    pub(super) fn to_flex(&self, builder: &mut Builder<'_>) -> Result<Style, LayoutError> {
        let basis = match (
            length(self.plain.flex_basis),
            self.basis_word,
            self.along.own,
        ) {
            (Some(basis), _, _) => basis,
            (None, Some(word), _) => self.along_by_word(builder, word)?,
            (None, None, Some(own)) => own,
            (None, None, None) => self.along_by_word(builder, Intrinsic::MaxContent)?,
        };
        let least = match self.along.least {
            Some(least) => least,
            None if self.scrolls => 0.0,
            None => {
                let content = self.least_content(builder)?;
                let least = self.along.own.map_or(content, |own| own.min(content));
                least.min(self.along.most.unwrap_or(f32::INFINITY))
            }
        };
        let mut style = self.plain.clone();
        style.flex_basis = Dimension::length(basis);
        set(
            &mut style.min_size,
            self.main,
            LengthPercentageAuto::length(least),
        );
        if let Some(definite) = self.definite {
            set(
                &mut style.size,
                self.main.other_axis(),
                Dimension::length(definite),
            );
        }
        Ok(style)
    }

    /// The cross size of an item with this main size.
    pub(super) fn cross(&self, builder: &mut Builder<'_>, used: f32) -> Result<f32, LayoutError> {
        if let Some(wanted) = self.wanted {
            return Ok(self.limit_across(wanted, used));
        }
        let across = self.main.other_axis();
        let mut cross = self.through(across, used);
        if self.holds_its_content() {
            let content = match self.main {
                AbsoluteAxis::Horizontal => {
                    let known = Size {
                        width: Some(used),
                        height: None,
                    };
                    self.measured(builder, known, AvailableSpace::Definite(used))?
                }
                AbsoluteAxis::Vertical => {
                    self.measured(builder, Size::NONE, AvailableSpace::MinContent)?
                }
            };
            cross = cross.max(content.get_abs(across));
        }
        Ok(self.limit_across(cross, used))
    }

    /// Whether the cross size that follows from the main one grows to that of the content. It does
    /// not where the item scrolls or has a least size of its own, nor in a column where the item
    /// has no height of its own.
    fn holds_its_content(&self) -> bool {
        let sized = self.main == AbsoluteAxis::Horizontal || self.along.own.is_some();
        let least = self.across.least.is_some() || self.across_words.least.is_some();
        sized && !least && !self.scrolls
    }

    /// Whether the cross size is settled only once the main size is.
    pub(super) fn follows(&self) -> bool {
        self.definite.is_none() || self.across_words.limits()
    }

    /// Whether the solver can stretch the item over its cross size: in one of several lines, whose
    /// sizes only the solver has. Its content would count if it reached over the item.
    pub(super) fn grows_with_its_line(&self) -> bool {
        let grows = self.holds_its_content() && self.across_words.most.is_none();
        self.stretched && self.fills.is_none() && grows
    }

    /// Whether an item in one of several lines is smaller than its content, so that the solver
    /// cannot stretch it.
    pub(super) fn hides_its_content(&self) -> bool {
        self.stretched && self.fills.is_none() && !self.grows_with_its_line()
    }

    /// The size that a stretched item gets from a line that is larger than it.
    pub(super) fn stretch(&self, builder: &Builder<'_>) -> Result<Option<f32>, LayoutError> {
        const EQUAL: f32 = 0.001;
        let Some(margins) = self.fills else {
            return Ok(None);
        };
        let across = self.main.other_axis();
        let line = builder.tree.layout(self.line)?;
        let edges = line.padding.sum_axes() + line.border.sum_axes();
        let size = builder.tree.layout(self.node)?.size;
        let filled = (line.size - edges).get_abs(across) - margins;
        let filled = self.limit_across(filled, size.get_abs(self.main));
        let now = size.get_abs(across);
        Ok((filled > now + EQUAL).then_some(filled))
    }
}

pub(super) fn set<T>(size: &mut Size<T>, axis: AbsoluteAxis, value: T) {
    match axis {
        AbsoluteAxis::Horizontal => size.width = value,
        AbsoluteAxis::Vertical => size.height = value,
    }
}
