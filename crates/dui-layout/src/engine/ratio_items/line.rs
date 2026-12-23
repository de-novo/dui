//! The flex container of an item, against which its percentages and its stretching count.

use super::{
    item::{Extent, Item, set},
    words::{Words, word},
};
use crate::engine::{
    atomic_inline::height_basis::{AtomicOuterHeightBasis, atomic_containing_block_height_basis},
    intrinsic_limits::IntrinsicLimits,
    output::LayoutError,
    percentages::bases::settled_content_height,
    tree_build::{builder::Builder, item_context::length},
};
use std::collections::BTreeMap;
use taffy::{
    AbsoluteAxis, MaybeResolve, NodeId, ResolveOrZero,
    prelude::{
        AlignItems, BoxSizing, Dimension, Display, FlexDirection, FlexWrap, LengthPercentageAuto,
        Position, Size, Style,
    },
    style::ExpandedDimension,
};

/// The content box of a flex container, as far as its items can refer to it.
pub(super) struct Line {
    node: NodeId,
    main: AbsoluteAxis,
    inner: Size<f32>,
    known: Size<Option<f32>>,
    single: bool,
    align: AlignItems,
}

impl Line {
    pub(super) fn of(
        builder: &Builder<'_>,
        indices: &BTreeMap<u64, usize>,
        index: usize,
    ) -> Result<Option<Self>, LayoutError> {
        let node = builder.records[index].taffy;
        let style = builder.tree.style(node)?;
        if style.display != Display::Flex {
            return Ok(None);
        }
        let layout = builder.tree.layout(node)?;
        let edges = layout.padding.sum_axes() + layout.border.sum_axes();
        let inner = layout.size - edges;
        let height = atomic_containing_block_height_basis(builder, indices, index, 0)?;
        let height = matches!(height, AtomicOuterHeightBasis::Definite(_))
            || settled_content_height(builder, index)?.is_some();
        Ok(Some(Self {
            node,
            main: match style.flex_direction {
                FlexDirection::Row | FlexDirection::RowReverse => AbsoluteAxis::Horizontal,
                FlexDirection::Column | FlexDirection::ColumnReverse => AbsoluteAxis::Vertical,
            },
            inner,
            // The width of a box is settled before its height.
            known: Size {
                width: Some(inner.width),
                height: height.then_some(inner.height),
            },
            single: style.flex_wrap == FlexWrap::NoWrap,
            align: style.align_items,
        }))
    }

    /// The item without its ratio. `None` when it has none, or when one of its sizes is not a
    /// length: that one is left to the solver.
    pub(super) fn item(
        &self,
        builder: &Builder<'_>,
        node: NodeId,
    ) -> Result<Option<Item>, LayoutError> {
        let style = builder.tree.style(node)?;
        let Some(ratio) = style.aspect_ratio else {
            return Ok(None);
        };
        if matches!(style.position, Position::Absolute | Position::Fixed)
            || style.display == Display::None
            || style.item_is_compressible_replaced
        {
            return Ok(None);
        }
        let calc = |_, _| 0.0;
        let edges = style.padding.resolve_or_zero(self.known.width, calc)
            + style.border.resolve_or_zero(self.known.width, calc);
        let edges = edges.sum_axes();
        let outside = match style.box_sizing {
            BoxSizing::BorderBox => Size::ZERO,
            BoxSizing::ContentBox => edges,
        };
        let limits = (builder.intrinsic_limits.iter()).find(|limits| limits.node() == node);
        let words = |axis| Words::of(style, limits, axis);
        let (along_words, across_words) = (words(self.main), words(self.main.other_axis()));
        let Some(plain) = self.plain(style, limits, edges, outside) else {
            return Ok(None);
        };
        let extent = |axis: AbsoluteAxis| Extent {
            own: length(plain.size.get_abs(axis)),
            least: length(plain.min_size.get_abs(axis).into()),
            most: length(plain.max_size.get_abs(axis).into()),
        };
        let (along, across) = (extent(self.main), extent(self.main.other_axis()));
        let stretched = across.own.is_none() && across_words.own.is_none() && self.stretches(style);
        let margin = style
            .margin
            .resolve_or_zero(self.known.width, calc)
            .sum_axes();
        let cross = self.main.other_axis();
        let line = (self.known.get_abs(cross))
            .filter(|_| {
                stretched
                    && self.single
                    && !(across_words.most.is_some() && self.main == AbsoluteAxis::Vertical)
            })
            .map(|line| (line - margin.get_abs(cross)).max(edges.get_abs(cross)));
        let wanted = across.own.or(line);
        let scrolls =
            style.overflow.x.is_scroll_container() || style.overflow.y.is_scroll_container();
        Ok(Some(Item {
            node,
            line: self.node,
            fills: (stretched && self.single).then(|| margin.get_abs(cross)),
            main: self.main,
            ratio,
            outside,
            along,
            along_words,
            across,
            across_words,
            basis_word: word(style.flex_basis),
            wanted,
            definite: wanted.map(|size| across.limit(size)),
            room: self.inner.width - margin.width,
            stretched,
            scrolls,
            plain,
        }))
    }

    fn stretches(&self, style: &Style) -> bool {
        let margins = match self.main {
            AbsoluteAxis::Horizontal => [style.margin.top, style.margin.bottom],
            AbsoluteAxis::Vertical => [style.margin.left, style.margin.right],
        };
        let align = style.align_self.unwrap_or(self.align);
        matches!(align, AlignItems::NORMAL | AlignItems::STRETCH)
            && margins.iter().all(|margin| !margin.is_auto())
    }

    /// The style with lengths of the border box and without the ratio. Words count as `auto`.
    fn plain(
        &self,
        style: &Style,
        words: Option<&IntrinsicLimits>,
        edges: Size<f32>,
        outside: Size<f32>,
    ) -> Option<Style> {
        let calc = |_, _| 0.0;
        let resolved = |size: Dimension, axis: AbsoluteAxis| {
            let resolved: Option<f32> = size.maybe_resolve(self.known.get_abs(axis), calc);
            let outer = |size: f32| (size + outside.get_abs(axis)).max(edges.get_abs(axis));
            match resolved {
                Some(size) => Some(Dimension::length(outer(size))),
                None if size.is_auto() || is_percentage(size) || word(size).is_some() => {
                    Some(Dimension::auto())
                }
                None => None,
            }
        };
        let both = |size: Size<Dimension>| {
            let width = resolved(size.width, AbsoluteAxis::Horizontal)?;
            let height = resolved(size.height, AbsoluteAxis::Vertical)?;
            Some(Size { width, height })
        };
        let limits = |size: Size<LengthPercentageAuto>| {
            let limit = |size| {
                length(size).map_or(LengthPercentageAuto::auto(), LengthPercentageAuto::length)
            };
            both(size.map(Dimension::from)).map(|size| size.map(limit))
        };
        let mut plain = style.clone();
        plain.aspect_ratio = None;
        plain.box_sizing = BoxSizing::BorderBox;
        plain.size = both(style.size)?;
        plain.min_size = limits(style.min_size)?;
        plain.max_size = limits(style.max_size)?;
        for axis in [AbsoluteAxis::Horizontal, AbsoluteAxis::Vertical] {
            // These have already been measured, without the ratio.
            let [least, most] = words.map_or([None; 2], |words| words.along(axis));
            if least.is_some() {
                set(&mut plain.min_size, axis, LengthPercentageAuto::auto());
            }
            if most.is_some() {
                set(&mut plain.max_size, axis, LengthPercentageAuto::auto());
            }
        }
        plain.flex_basis = resolved(style.flex_basis, self.main)?;
        Some(plain)
    }
}

fn is_percentage(size: Dimension) -> bool {
    matches!(size.expand(), ExpandedDimension::Percent(_))
}
