//! What the lines of one block container are laid out with.

use super::{
    items::InlineToken,
    line_align::LineAlign,
    line_box::{InlineLine, InlineStrut},
    lines::{LineSpace, break_lines},
    text_units,
    tokens::prepare_inline_tokens,
};
use crate::engine::{
    leaf_context::{FloatRect, LeafContext},
    text_fit,
    tree_build::record::Record,
};
use std::borrow::Cow;
use taffy::tree::Layout;

#[derive(Clone, Copy)]
pub(in crate::engine) struct InlineBlockLayout<'a> {
    pub(in crate::engine) width: f64,
    pub(in crate::engine) container_line_height: f64,
    pub(in crate::engine) align: LineAlign,
    pub(in crate::engine) no_wrap: bool,
    pub(in crate::engine) floats: &'a [FloatRect],
    pub(in crate::engine) first_line_indent: f64,
    pub(in crate::engine) strut: Option<InlineStrut>,
}

impl<'a> InlineBlockLayout<'a> {
    /// The lines of `record` in a content box of `width`.
    pub(in crate::engine) fn of(
        record: &Record,
        context: Option<&'a LeafContext>,
        width: f64,
    ) -> Self {
        Self {
            width,
            container_line_height: record.container_strut.line_height(),
            align: record.line_align(),
            no_wrap: record.inline_no_wrap,
            floats: context.map_or(&[], |context| context.float_rects.as_slice()),
            first_line_indent: context
                .and_then(|context| context.text_indent.as_ref())
                .and_then(|indent| indent.px(Some(width), false))
                .unwrap_or(0.0),
            strut: Some(record.container_strut),
        }
    }

    /// The lines of `record` in the box the solver gave it.
    pub(in crate::engine) fn in_solved_box(
        record: &Record,
        context: Option<&'a LeafContext>,
        layout: &Layout,
    ) -> Self {
        let width = f64::from(layout.size.width)
            - f64::from(layout.border.left)
            - f64::from(layout.border.right)
            - f64::from(layout.padding.left)
            - f64::from(layout.padding.right);
        Self::of(record, context, width.max(0.0))
    }

    /// The tokens with the sizes and breaks that the width gives them.
    pub(in crate::engine) fn prepare(self, tokens: &[InlineToken]) -> Cow<'_, [InlineToken]> {
        prepare_inline_tokens(tokens, Some(self.width), self.no_wrap, self.floats)
    }

    /// The lines of prepared tokens, before they are aligned.
    pub(in crate::engine) fn lines(self, tokens: &[InlineToken]) -> Vec<InlineLine> {
        break_lines(
            tokens,
            LineSpace {
                width: Some(self.width),
                no_wrap: self.no_wrap,
                line_height: self.container_line_height,
                floats: self.floats,
                first_line_indent: self.first_line_indent,
                strut: self.strut,
            },
        )
    }

    /// The aligned lines of prepared tokens, and the tokens in the size the lines show.
    pub(in crate::engine) fn aligned_lines(
        self,
        tokens: &[InlineToken],
    ) -> (Cow<'_, [InlineToken]>, Vec<InlineLine>) {
        let mut lines = self.lines(tokens);
        let mut tokens = text_fit::scaled(tokens, &lines);
        // The width that a text is rounded up to is part of what is aligned.
        text_units::widen_texts(&mut tokens, &mut lines);
        self.align.apply(&mut lines, &tokens, self.width);
        (tokens, lines)
    }
}
