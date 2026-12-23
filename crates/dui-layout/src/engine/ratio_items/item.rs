//! The sizes of one item: from its cross size through the ratio, or from its content.

use crate::engine::{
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
    pub(super) across: Extent,
    /// The cross size where it does not depend on the main size.
    pub(super) definite: Option<f32>,
    pub(super) stretched: bool,
    pub(super) scrolls: bool,
    /// The line is as large as the container, less these margins of the item.
    pub(super) fills: Option<f32>,
}

/// What an item is measured for.
#[derive(Clone, Copy, PartialEq)]
enum Content {
    Least,
    Most,
}

impl Item {
    /// A size of the one axis from one of the other.
    fn through(&self, to: AbsoluteAxis, other: f32) -> f32 {
        let inner = (other - self.outside.get_abs(to.other_axis())).max(0.0);
        let through = match to {
            AbsoluteAxis::Horizontal => inner * self.ratio,
            AbsoluteAxis::Vertical => inner / self.ratio,
        };
        through + self.outside.get_abs(to)
    }

    /// The size of the box around its content, without limits.
    fn measured(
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

    /// The box of a column item: as wide as its cross size, or as its content in the room.
    fn fitting(&self, builder: &mut Builder<'_>, room: f32) -> Result<Size<f32>, LayoutError> {
        let mut width = self.definite;
        if width.is_none() {
            let most = self.measured(builder, Size::NONE, AvailableSpace::MaxContent)?;
            if most.width <= room {
                return Ok(most);
            }
            let least = self.measured(builder, Size::NONE, AvailableSpace::MinContent)?;
            width = Some(least.width.max(room));
        }
        let known = Size {
            width,
            height: None,
        };
        self.measured(builder, known, AvailableSpace::Definite(room))
    }

    /// The main size of the content. A known cross size gives at least its share by the ratio,
    /// and the limits of an unknown one limit it through the ratio.
    fn content_along(
        &self,
        builder: &mut Builder<'_>,
        content: Content,
        room: f32,
    ) -> Result<f32, LayoutError> {
        let size = match self.main {
            AbsoluteAxis::Horizontal => {
                let known = Size {
                    width: None,
                    height: self.definite,
                };
                let available = match content {
                    Content::Least => AvailableSpace::MinContent,
                    Content::Most => AvailableSpace::MaxContent,
                };
                self.measured(builder, known, available)?.width
            }
            AbsoluteAxis::Vertical => {
                let size = self.fitting(builder, room)?;
                size.height.max(self.through(self.main, size.width))
            }
        };
        if let Some(definite) = self.definite {
            return Ok(size.max(self.through(self.main, definite)));
        }
        let limit = |limit: Option<f32>| limit.map(|limit| self.through(self.main, limit));
        let most = limit(self.across.most).unwrap_or(f32::INFINITY);
        Ok(size.min(most).max(limit(self.across.least).unwrap_or(0.0)))
    }

    /// The style with which the line is shared out.
    pub(super) fn to_flex(
        &self,
        builder: &mut Builder<'_>,
        room: f32,
    ) -> Result<Style, LayoutError> {
        let basis = match (length(self.plain.flex_basis), self.along.own, self.definite) {
            (Some(basis), _, _) => basis,
            (None, Some(own), _) => own,
            (None, None, Some(definite)) => self.through(self.main, definite),
            (None, None, None) => self.content_along(builder, Content::Most, room)?,
        };
        let least = match self.along.least {
            Some(least) => least,
            None if self.scrolls => 0.0,
            None => {
                let content = self.content_along(builder, Content::Least, room)?;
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

    /// The cross size of an item with this main size. The content does not reach over it,
    /// unless the item scrolls or has a least size of its own.
    pub(super) fn cross(&self, builder: &mut Builder<'_>, used: f32) -> Result<f32, LayoutError> {
        let across = self.main.other_axis();
        let mut cross = self.through(across, used);
        if self.across.least.is_none() && !self.scrolls {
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
        Ok(self.across.limit(cross))
    }

    /// Whether the solver can stretch the item over its cross size: in one of several lines, whose
    /// sizes only the solver has. The content must not reach over the item, or it would count.
    pub(super) fn grows_with_its_line(&self) -> bool {
        self.stretched && self.fills.is_none() && self.across.least.is_none() && !self.scrolls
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
        let filled = self
            .across
            .limit((line.size - edges).get_abs(across) - margins);
        let now = builder.tree.layout(self.node)?.size.get_abs(across);
        Ok((filled > now + EQUAL).then_some(filled))
    }
}

pub(super) fn set<T>(size: &mut Size<T>, axis: AbsoluteAxis, value: T) {
    match axis {
        AbsoluteAxis::Horizontal => size.width = value,
        AbsoluteAxis::Vertical => size.height = value,
    }
}
