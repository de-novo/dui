//! The document moved by the scroll position of the page.
//!
//! The viewport scrolls every box except a fixed one that no box contains, and what moves with
//! such a box (CSS Position 3 §2.1). The position never passes the end of the content
//! (CSS Overflow 3 §2.2).

use super::*;

/// Why the document keeps its unscrolled position.
const PAGE_SCROLL_UNSUPPORTED: &str =
    "scroll: the initial scroll position of the viewport is not computed";

/// A scrolled page, in layout coordinates.
pub(super) struct Page {
    offset: ScrollPosition,
    /// Which boxes move with the page, in tree order.
    rides: Vec<bool>,
}

impl Page {
    /// The page at `wanted`, or as far toward it as its content reaches.
    pub(super) fn of(
        flat: &[Flat<'_>],
        cb: &[Option<usize>],
        viewport: Size2,
        wanted: ScrollPosition,
    ) -> Self {
        let mut rides: Vec<bool> = Vec::with_capacity(flat.len());
        for (index, item) in flat.iter().enumerate() {
            // Tree order visits a containing block before the boxes it contains.
            rides.push(cb[index].map_or(item.position != Some("fixed"), |at| rides[at]));
        }
        let mut offset = ScrollPosition::default();
        if wanted.nonzero().is_some() {
            for index in (0..flat.len()).filter(|index| rides[*index] && !inside(flat, cb, *index))
            {
                let area = Area::of(flat[index].node);
                let margin = if index == 0 {
                    (flat[0].margin.right, flat[0].margin.bottom)
                } else {
                    (0.0, 0.0)
                };
                offset.x = offset.x.max(area.right + margin.0 - viewport.width);
                offset.y = offset.y.max(area.bottom + margin.1 - viewport.height);
            }
            offset.x = wanted.x.clamp(0.0, offset.x);
            offset.y = wanted.y.clamp(0.0, offset.y);
        }
        Self { offset, rides }
    }

    /// How far the page has moved under the viewport at this box: nothing at a fixed one.
    pub(super) fn at(&self, index: usize) -> ScrollPosition {
        if self.rides[index] {
            self.offset
        } else {
            ScrollPosition::default()
        }
    }
}

/// Whether a box around this one keeps its overflow off the page. The overflow of the root,
/// and of a body that is no container of its own, is that of the viewport.
fn inside(flat: &[Flat<'_>], cb: &[Option<usize>], index: usize) -> bool {
    let mut current = cb[index];
    while let Some(at) = current {
        let of_viewport = at == 0
            || (flat[at].parent == Some(0)
                && flat[at].node.tag.as_deref() == Some("body")
                && !is_container(&flat[at]));
        if is_container(&flat[at])
            || (!of_viewport && flat[at].scroll.is_some_and(ScrollStyle::clips))
        {
            return true;
        }
        current = cb[at];
    }
    false
}

/// A target or snapping of the page itself; the position it asks for is not computed.
pub(super) fn report(
    flat: &[Flat<'_>],
    cb: &[Option<usize>],
    reasons: &mut BTreeMap<usize, Vec<String>>,
) {
    for index in 0..flat.len() {
        let page = scroller(flat, cb, index).is_none()
            && flat[index].scroll.is_some_and(|scroll| {
                scroll.target.is_some()
                    || (index == 0 && scroll.snap_type && !is_container(&flat[0]))
            });
        if page {
            reasons
                .entry(index)
                .or_default()
                .push(PAGE_SCROLL_UNSUPPORTED.to_owned());
        }
    }
}
