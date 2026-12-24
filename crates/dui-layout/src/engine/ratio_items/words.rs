//! Sizes that are given as `min-content`, `max-content` or `fit-content`.
//!
//! Such a size is that of the content, or follows through the ratio from the size of the other
//! axis: a width where the height is known, and a height always, since a width comes first. A
//! limit of the cross size follows the main size that the item ends with.

use super::item::{Item, set};
use crate::engine::{
    intrinsic_limits::{Intrinsic, IntrinsicLimits},
    output::LayoutError,
    tree_build::builder::Builder,
};
use taffy::{
    AbsoluteAxis, AvailableSpace,
    prelude::{Dimension, LengthPercentageAuto, Size, Style},
};

/// The words in the place of a size and of its limits.
#[derive(Clone, Copy, Default)]
pub(super) struct Words {
    pub(super) own: Option<Intrinsic>,
    pub(super) least: Option<Intrinsic>,
    pub(super) most: Option<Intrinsic>,
}

impl Words {
    pub(super) fn of(style: &Style, limits: Option<&IntrinsicLimits>, axis: AbsoluteAxis) -> Self {
        let [least, most] = limits.map_or([None; 2], |limits| limits.along(axis));
        Self {
            own: word(style.size.get_abs(axis)),
            least,
            most,
        }
    }

    pub(super) fn limits(&self) -> bool {
        self.least.is_some() || self.most.is_some()
    }
}

pub(super) fn word(size: Dimension) -> Option<Intrinsic> {
    if size == Dimension::min_content() {
        Some(Intrinsic::MinContent)
    } else if size == Dimension::max_content() || size == Dimension::content() {
        Some(Intrinsic::MaxContent)
    } else if size == Dimension::fit_content() {
        Some(Intrinsic::Fit)
    } else {
        None
    }
}

impl Item {
    /// Gives the words the lengths with which the line is shared out.
    pub(super) fn settle_words(&mut self, builder: &mut Builder<'_>) -> Result<(), LayoutError> {
        if self.main == AbsoluteAxis::Vertical {
            let Words { least, most, .. } = self.across_words;
            if let Some(word) = least {
                self.across.least = Some(self.width_by_word(builder, word)?);
            }
            if let Some(word) = most {
                self.across.most = Some(self.width_by_word(builder, word)?);
            }
            self.definite = self.definite.map(|size| self.across.limit(size));
        }
        let Words { own, least, most } = self.along_words;
        if let Some(word) = own {
            self.along.own = Some(self.along_by_word(builder, word)?);
        }
        if let Some(word) = least {
            self.along.least = Some(self.along_by_word(builder, word)?);
        }
        if let Some(word) = most {
            let most = self.along_by_word(builder, word)?;
            self.along.most = Some(most);
            let most = LengthPercentageAuto::length(most);
            set(&mut self.plain.max_size, self.main, most);
        }
        Ok(())
    }

    /// The cross size of an item in a column.
    fn width_by_word(
        &self,
        builder: &mut Builder<'_>,
        word: Intrinsic,
    ) -> Result<f32, LayoutError> {
        if let Some(height) = self.along.own {
            return Ok(self.through(AbsoluteAxis::Horizontal, height));
        }
        self.content_width(builder, word, None)
    }

    /// The main size.
    pub(super) fn along_by_word(
        &self,
        builder: &mut Builder<'_>,
        word: Intrinsic,
    ) -> Result<f32, LayoutError> {
        if let Some(definite) = self.definite {
            return Ok(self.through(self.main, definite));
        }
        let size = match self.main {
            AbsoluteAxis::Horizontal => self.content_width(builder, word, None)?,
            AbsoluteAxis::Vertical => {
                let width = self.automatic_width(builder)?;
                self.through(self.main, width)
            }
        };
        Ok(self.within_cross_limits(size))
    }

    /// The width of an item in a column without a known one.
    pub(super) fn automatic_width(&self, builder: &mut Builder<'_>) -> Result<f32, LayoutError> {
        let word = self.across_words.own.unwrap_or(Intrinsic::Fit);
        self.content_width(builder, word, None)
    }

    /// The width of the content, in a box of this height.
    pub(super) fn content_width(
        &self,
        builder: &mut Builder<'_>,
        word: Intrinsic,
        height: Option<f32>,
    ) -> Result<f32, LayoutError> {
        let known = Size {
            width: None,
            height,
        };
        let mut width = |space| Ok(self.measured(builder, known, space)?.width);
        match word {
            Intrinsic::MinContent => width(AvailableSpace::MinContent),
            Intrinsic::MaxContent => width(AvailableSpace::MaxContent),
            Intrinsic::Fit => {
                let most = width(AvailableSpace::MaxContent)?;
                if most <= self.room {
                    return Ok(most);
                }
                Ok(width(AvailableSpace::MinContent)?.max(self.room))
            }
        }
    }

    /// A cross size within its limits, with this main size.
    pub(super) fn limit_across(&self, cross: f32, used: f32) -> f32 {
        let mut across = self.across;
        let follows = Some(self.through(self.main.other_axis(), used));
        if self.across_words.least.is_some() {
            across.least = follows;
        }
        if self.across_words.most.is_some() {
            across.most = follows;
        }
        across.limit(cross)
    }
}
