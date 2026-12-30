//! Sticky boxes at the initial scroll position (CSS Position 3 §3.4, measured in Chrome 159).
//!
//! A sticky box is kept inside the sticky view rectangle of its nearest scroll container, or
//! the viewport, by its insets, but not past its containing block. The view is the scrollport
//! less the container's padding; its scroll padding does not count. Sticky boxes between a
//! box and its scroll container move it first, and a table part sticks inside its table.

use super::*;
use crate::engine::output::Size2;
use std::collections::BTreeMap;
use taffy::prelude::{LengthPercentageAuto, Rect};

/// The scroll frame sticky boxes are placed in.
pub(super) struct Frame<'a, 'b> {
    pub(super) flat: &'a [Flat<'b>],
    pub(super) cb: &'a [Option<usize>],
    pub(super) starts: &'a [Start],
    pub(super) viewport: Size2,
    pub(super) page: &'a page::Page,
    pub(super) nested: bool,
}

impl Frame<'_, '_> {
    /// How far each box sticks, in tree order. Tree order moves a sticky ancestor first.
    pub(super) fn sticks(&self, reasons: &mut BTreeMap<usize, Vec<String>>) -> Vec<ScrollPosition> {
        let mut sticks = vec![ScrollPosition::default(); self.flat.len()];
        for index in 0..self.flat.len() {
            let Some(inset) = self.flat[index].inset else {
                continue;
            };
            let Some(parent) = self.flat[index].parent else {
                continue;
            };
            let holder = scroller(self.flat, self.cb, index);
            if holder.is_none() && self.nested {
                reasons
                    .entry(index)
                    .or_default()
                    .push(NESTED_STICKY_UNSUPPORTED.to_owned());
                continue;
            }
            let moved = self.moved_by_ancestors(&sticks, index, holder);
            let mut own = Area::of(self.flat[index].node);
            let mut limit = self.limit(index, parent, holder);
            for area in [&mut own, &mut limit] {
                area.left += moved.x;
                area.right += moved.x;
                area.top += moved.y;
                area.bottom += moved.y;
            }
            sticks[index] = stick_box(own, self.view(index, holder), limit, inset);
        }
        sticks
    }

    /// The sticky view rectangle: the scrollport of `holder` less its padding, at its offset,
    /// or the viewport over the page.
    fn view(&self, index: usize, holder: Option<usize>) -> Area {
        let Some(at) = holder else {
            let offset = self.page.at(index);
            return Area {
                left: offset.x,
                top: offset.y,
                right: offset.x + self.viewport.width,
                bottom: offset.y + self.viewport.height,
            };
        };
        let node = self.flat[at].node;
        let port = Area::scrollport(node);
        let offset = self.starts[at].offset;
        Area {
            left: port.left + node.padding.left + offset.x,
            top: port.top + node.padding.top + offset.y,
            right: port.right - node.padding.right + offset.x,
            bottom: port.bottom - node.padding.bottom + offset.y,
        }
    }

    /// What the sticky boxes between `index` and its scroll container have moved it by.
    fn moved_by_ancestors(
        &self,
        sticks: &[ScrollPosition],
        index: usize,
        holder: Option<usize>,
    ) -> ScrollPosition {
        let mut moved = ScrollPosition::default();
        let mut current = self.cb[index];
        while let Some(at) = current
            && Some(at) != holder
        {
            moved.x += sticks[at].x;
            moved.y += sticks[at].y;
            current = self.cb[at];
        }
        moved
    }

    /// The area the margin box of the sticky box stays in: the content box of its parent, the
    /// scrollable overflow less padding when the parent is the scroll container, and the
    /// table for a table part, which has no margin.
    fn limit(&self, index: usize, parent: usize, holder: Option<usize>) -> Area {
        let table_part = matches!(
            self.flat[index].display,
            Some(
                "table-cell"
                    | "table-row"
                    | "table-row-group"
                    | "table-header-group"
                    | "table-footer-group"
            )
        );
        let limiter = if table_part {
            self.table_of(parent).unwrap_or(parent)
        } else {
            parent
        };
        let node = self.flat[limiter].node;
        let mut limit = if holder == Some(limiter) {
            let extent = self.starts[limiter].extent;
            let port = Area::scrollport(node);
            Area {
                left: port.left + node.padding.left,
                top: port.top + node.padding.top,
                right: extent.right - node.padding.right,
                bottom: extent.bottom - node.padding.bottom,
            }
        } else {
            Area {
                left: node.x + node.border.left + node.padding.left,
                top: node.y + node.border.top + node.padding.top,
                right: node.x + node.width - node.border.right - node.padding.right,
                bottom: node.y + node.height - node.border.bottom - node.padding.bottom,
            }
        };
        if !table_part {
            let margin = self.flat[index].margin;
            limit.left += margin.left;
            limit.top += margin.top;
            limit.right -= margin.right;
            limit.bottom -= margin.bottom;
        }
        limit
    }

    /// The nearest table at or above `from`.
    fn table_of(&self, from: usize) -> Option<usize> {
        let mut current = Some(from);
        while let Some(at) = current {
            if matches!(self.flat[at].display, Some("table" | "inline-table")) {
                return Some(at);
            }
            current = self.flat[at].parent;
        }
        None
    }
}

/// How far a box at `own` sticks in `view` by its insets, inside `limit`.
fn stick_box(
    own: Area,
    view: Area,
    limit: Area,
    inset: Rect<LengthPercentageAuto>,
) -> ScrollPosition {
    let width = view.right - view.left;
    let height = view.bottom - view.top;
    ScrollPosition {
        x: stick(
            (own.left, own.right),
            (view.left, view.right),
            (inset_px(inset.left, width), inset_px(inset.right, width)),
            (limit.left, limit.right),
        ),
        y: stick(
            (own.top, own.bottom),
            (view.top, view.bottom),
            (inset_px(inset.top, height), inset_px(inset.bottom, height)),
            (limit.top, limit.bottom),
        ),
    }
}

/// How far a sticky box moves on one axis: toward `start + near` or `end - far` of the view,
/// but not out of `[limit_start, limit_end]`.
fn stick(
    (start, end): (f64, f64),
    view: (f64, f64),
    (near, far): (Option<f64>, Option<f64>),
    limit: (f64, f64),
) -> f64 {
    let mut delta: f64 = 0.0;
    if let Some(far) = far
        && end > view.1 - far
    {
        delta = (view.1 - far - end).max(limit.0 - start).min(0.0);
    }
    if let Some(near) = near
        && start + delta < view.0 + near
    {
        delta = (view.0 + near - start).min(limit.1 - end).max(0.0);
    }
    delta
}

fn inset_px(value: LengthPercentageAuto, basis: f64) -> Option<f64> {
    use taffy::style::ExpandedLengthPercentageAuto as Lpa;
    match value.expand() {
        Lpa::Length(px) => Some(f64::from(px)),
        Lpa::Percent(fraction) => Some(f64::from(fraction) * basis),
        Lpa::Auto | Lpa::Calc(_) => None,
    }
}
