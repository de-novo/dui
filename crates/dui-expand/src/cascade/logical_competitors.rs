//! Logical and physical spellings that set the same side, corner or axis.

use crate::cascade::writing_mode;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Spellings that always compete, whatever the writing mode: legacy name aliases with
/// no logical/physical meaning (CSS Text 3 §5.5: `word-wrap` is an alias of
/// `overflow-wrap`).
pub(super) fn writing_independent_competitors(css_property: &str) -> Option<Rc<BTreeSet<String>>> {
    let family: &[&str] = match css_property {
        "overflow-wrap" | "word-wrap" => &["overflow-wrap", "word-wrap"],
        // Chrome 159 cascades `border-spacing` as a shorthand of its two prefixed
        // longhands, and `transform-origin` as one of its prefixed axes: a later
        // `-webkit-border-horizontal-spacing` or `-webkit-transform-origin-x` overrides
        // that axis (measured with getComputedStyle). The model keeps one declaration for
        // both axes, so a winning prefixed longhand leaves the value unresolved instead
        // of letting the earlier shorthand stand.
        "border-spacing"
        | "-webkit-border-horizontal-spacing"
        | "-webkit-border-vertical-spacing" => &[
            "border-spacing",
            "-webkit-border-horizontal-spacing",
            "-webkit-border-vertical-spacing",
        ],
        "transform-origin"
        | "-webkit-transform-origin-x"
        | "-webkit-transform-origin-y"
        | "-webkit-transform-origin-z" => &[
            "transform-origin",
            "-webkit-transform-origin-x",
            "-webkit-transform-origin-y",
            "-webkit-transform-origin-z",
        ],
        _ => return None,
    };
    let mut set: BTreeSet<String> = family.iter().map(|name| (*name).to_owned()).collect();
    set.insert(css_property.to_owned());
    Some(Rc::new(set))
}

/// The union of competitors over every writing mode: a prefilter that never misses a
/// declaration which can set this side, corner or axis in some writing mode.
fn logical_competitors_uncached(css_property: &str) -> Option<BTreeSet<String>> {
    if let Some(set) = writing_independent_competitors(css_property) {
        return Some(set.as_ref().clone());
    }
    writing_mode::competitors_in_any_mode(css_property).filter(|set| set.len() > 1)
}

/// The spellings that set the same physical side, corner or axis as `css_property` in
/// one proven writing mode (CSS Logical 1 §4).
type ModeCompetitorCache =
    BTreeMap<(String, writing_mode::WritingMode), Option<Rc<BTreeSet<String>>>>;

pub(super) fn logical_competitors_in(
    css_property: &str,
    mode: writing_mode::WritingMode,
) -> Option<Rc<BTreeSet<String>>> {
    thread_local! {
        static CACHE: RefCell<ModeCompetitorCache> = const { RefCell::new(BTreeMap::new()) };
    }
    let key = (css_property.to_owned(), mode);
    if let Some(cached) = CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let value = writing_mode::competitors(css_property, mode).map(Rc::new);
    CACHE.with(|cache| cache.borrow_mut().insert(key, value.clone()));
    value
}

thread_local! {
    static LOGICAL_COMPETITORS_CACHE: RefCell<BTreeMap<String, Option<Rc<BTreeSet<String>>>>> =
        const { RefCell::new(BTreeMap::new()) };
}

pub(crate) fn logical_competitors(css_property: &str) -> Option<Rc<BTreeSet<String>>> {
    if let Some(cached) =
        LOGICAL_COMPETITORS_CACHE.with(|cache| cache.borrow().get(css_property).cloned())
    {
        return cached;
    }
    let value = logical_competitors_uncached(css_property).map(Rc::new);
    LOGICAL_COMPETITORS_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(css_property.to_owned(), value.clone());
    });
    value
}
