//! What an atomic inline box asks of the width of the block that holds it.

use crate::engine::inline::items::{InlineItem, InlineToken};
use std::borrow::Cow;

/// The smallest and the preferred width of the margin box. They do not follow the width of
/// the line: a percentage width counts as `auto` (CSS Sizing 3 §5.2.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::engine) struct Contribution {
    smallest: f64,
    preferred: f64,
}

impl Contribution {
    /// The same smallest width, with another preferred width.
    pub(in crate::engine) fn preferring(smallest: f64, preferred: f64) -> Self {
        Self {
            smallest,
            preferred,
        }
    }

    /// The widths of the border box of an item with its margins.
    pub(in crate::engine) fn of(item: &InlineItem, (smallest, preferred): (f64, f64)) -> Self {
        let margins = item.margin_left + item.margin_right;
        Self {
            smallest: smallest + margins,
            preferred: preferred + margins,
        }
    }
}

/// The tokens as they count in the smallest or the preferred width of their block.
pub(in crate::engine) fn intrinsic_tokens(
    tokens: &[InlineToken],
    smallest: bool,
) -> Cow<'_, [InlineToken]> {
    if tokens.iter().all(|token| token.contribution.is_none()) {
        return Cow::Borrowed(tokens);
    }
    let mut tokens = tokens.to_vec();
    for token in &mut tokens {
        if let Some(own) = token.contribution {
            token.width = if smallest {
                own.smallest
            } else {
                own.preferred
            };
        }
    }
    Cow::Owned(tokens)
}
