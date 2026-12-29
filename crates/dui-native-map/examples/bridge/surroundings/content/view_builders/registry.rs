//! Bind the measured view kinds in stable emission order. Aliases share
//! their builder, except for autocomplete which selects a different case.
use super::*;
pub(super) fn controls(callbacks: Js) -> Outcome {
    let registry = fresh();
    for (kind, key) in [
        ("alert-dialog", "dialog"),
        ("autocomplete-field", "textField"),
        ("avatar", "avatar"),
        ("back-button", "backButton"),
        ("button", "button"),
        ("calendar", "calendar"),
        ("carousel", "carousel"),
        ("checkbox", "checkbox"),
        ("date-picker", "datePicker"),
        ("dialog", "dialog"),
        ("divider", "divider"),
        ("drop-down-list", "dropDown"),
        ("icon-button", "iconButton"),
        ("link", "link"),
        ("list", "list"),
        ("list-row", "listRow"),
        ("media-controls", "mediaControls"),
        ("menu", "menu"),
        ("menu-button", "menuButton"),
        ("menu-item", "menuItem"),
        ("menu-separator", "menuSeparator"),
        ("picker-wheel", "wheel"),
        ("popover", "popover"),
        ("progress-bar", "progressBar"),
        ("progress-ring", "progressRing"),
        ("radio-button", "radioButton"),
        ("rating-bar", "ratingBar"),
        ("scrollbar", "scrollbar"),
        ("search-field", "searchField"),
        ("slider", "slider"),
        ("switch", "toggle"),
        ("tab", "tab"),
        ("tab-strip", "tabStrip"),
        ("text-field", "textField"),
        ("text-label", "textLabel"),
        ("time-picker", "timePicker"),
        ("toast", "toast"),
        ("toggle-button", "toggleButton"),
        ("toolbar", "toolbar"),
        ("toolbar-button", "toolbarButton"),
        ("tooltip", "tooltip"),
        ("zoom-button", "zoomButton"),
    ] {
        let builder = callbacks.field(key);
        let bound = if kind == "autocomplete-field" {
            pair(port("withCase"), builder, text(kind))?
        } else {
            builder
        };
        put(registry, kind, bound)
    }
    Ok(registry)
}
