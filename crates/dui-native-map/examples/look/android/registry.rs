//! The measured view kinds in stable emission order, each with its builder. Aliases share a
//! builder, except for the autocomplete field, which reads a case of its own.
use super::*;
const CONTROLS: [(&str, &str); 42] = [
    ("alert-dialog", "window-dialog"),
    ("autocomplete-field", "field-text"),
    ("avatar", "surface-avatar"),
    ("back-button", "action-back"),
    ("button", "button"),
    ("calendar", "picker-calendar"),
    ("carousel", "surface-carousel"),
    ("checkbox", "choice-check"),
    ("date-picker", "picker-date"),
    ("dialog", "window-dialog"),
    ("divider", "list-divider"),
    ("drop-down-list", "field-dropdown"),
    ("icon-button", "icon-button"),
    ("link", "surface-link"),
    ("list", "list-rows"),
    ("list-row", "list-row"),
    ("media-controls", "media-panel"),
    ("menu", "window-menu"),
    ("menu-button", "action-menu"),
    ("menu-item", "window-item"),
    ("menu-separator", "surface-separator"),
    ("picker-wheel", "picker-wheel"),
    ("popover", "surface-popover"),
    ("progress-bar", "range-bar"),
    ("progress-ring", "range-ring"),
    ("radio-button", "choice-radio"),
    ("rating-bar", "range-rating"),
    ("scrollbar", "surface-scrollbar"),
    ("search-field", "field-search"),
    ("slider", "range-slider"),
    ("switch", "choice-switch"),
    ("tab", "list-tab"),
    ("tab-strip", "list-strip"),
    ("text-field", "field-text"),
    ("text-label", "list-label"),
    ("time-picker", "picker-time"),
    ("toast", "surface-toast"),
    ("toggle-button", "toggle-button"),
    ("toolbar", "action-toolbar"),
    ("toolbar-button", "action-toolbar-button"),
    ("tooltip", "list-tooltip"),
    ("zoom-button", "action-zoom"),
];
pub(super) fn controls() -> Js {
    object(CONTROLS.map(|(kind, builder)| (kind, text(builder))))
}
/// Runs the builder of a kind.
pub(super) fn built(kind: Js, builder: Js, input: Js) -> Outcome {
    let case = if equal(kind, text("autocomplete-field")) {
        kind
    } else {
        NONE
    };
    run(&string_value(builder), input, case)
}
