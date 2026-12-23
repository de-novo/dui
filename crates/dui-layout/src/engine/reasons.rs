//! Collects the reasons why a value is not proven, each once.

use super::static_position;
use dui_core::source_model as sm;

pub(super) fn push_scrollbar_reason(reasons: &mut Vec<String>, reason: &str) {
    if !reasons.iter().any(|entry| entry == reason) {
        reasons.push(reason.to_owned());
    }
}

pub(super) const INLINE_STATIC_POSITION_UNKNOWN: static_position::Reasons =
    static_position::Reasons {
        left: "left: the static position after inline content is not proven",
        top: "top: the static position after inline content is not proven",
    };

/// Partition the layout-unresolved copy: paint-only or scroll-indicator evidence never
/// enters `BoxNode::unresolved`. `scrollbarColor` only paints the indicator (CSS
/// Scrollbars 1 §2), and `scrollbarWidth`/`scrollbarGutter` values can reserve space
/// only inside the border box of a scroll container; where that reservation is unproven
/// the uncertainty is carried axis-specifically in the box's layout facts instead of
/// poisoning the outer border box. The raw entries are returned for that axis merge.
pub(super) fn split_scrollbar_unresolved(unresolved: Vec<String>) -> (Vec<String>, Vec<String>) {
    let mut layout = Vec::new();
    let mut scroll_indicator = Vec::new();
    for entry in unresolved {
        match crate::style::unresolved_entry_property(&entry) {
            Some(sm::StyleProperty::ScrollbarColor) => {}
            Some(sm::StyleProperty::ScrollbarWidth | sm::StyleProperty::ScrollbarGutter) => {
                push_scrollbar_reason(&mut scroll_indicator, &entry);
            }
            _ => layout.push(entry),
        }
    }
    (layout, scroll_indicator)
}

pub(super) fn push_unresolved_once(unresolved: &mut Vec<String>, reason: &str) {
    if !unresolved.iter().any(|entry| entry == reason) {
        unresolved.push(reason.to_owned());
    }
}
