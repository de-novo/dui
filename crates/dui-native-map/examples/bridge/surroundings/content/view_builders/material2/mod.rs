//! The design of Material Components before Material 3. Each builder reads the
//! measured facts in emission order, so the first value that differs is named.
use super::writing::*;
use super::*;
use material3::{menu_actions, times};
mod bars;
mod buttons;
mod choices;
mod fields;
mod panes;
mod pickers;
mod ranges;

const KINDS: [&str; 38] = [
    "alert-dialog",
    "badge",
    "bottom-sheet",
    "button",
    "card",
    "checkbox",
    "chip",
    "date-picker",
    "divider",
    "drop-down-list",
    "floating-action-button",
    "menu",
    "menu-button",
    "menu-item",
    "navigation-bar",
    "navigation-drawer",
    "navigation-drawer-item",
    "navigation-rail",
    "navigation-rail-item",
    "progress-bar",
    "progress-ring",
    "radio-button",
    "range-slider",
    "segment",
    "segmented-control",
    "slider",
    "snack-bar",
    "switch",
    "tab",
    "tab-bar",
    "tab-bar-item",
    "tab-strip",
    "text-field",
    "time-input",
    "time-picker",
    "toolbar-button",
    "toolbar",
    "tooltip",
];
/// Every kind the host drew in this design, in the order of the table.
pub(super) fn controls() -> Outcome {
    builders("material2", &KINDS)
}
pub(super) fn build(kind: &str, from: Js) -> Outcome {
    let facts = Facts(from.need("facts"));
    match kind {
        "alert-dialog" => panes::alert_dialog(facts),
        "badge" => panes::badge(from, facts),
        "bottom-sheet" => panes::bottom_sheet(facts),
        "button" => buttons::button(facts),
        "card" => panes::card(facts),
        "checkbox" => choices::checkbox(from, facts),
        "chip" => choices::chip(facts),
        "date-picker" => pickers::date(facts),
        "divider" => panes::divider(from, facts),
        "drop-down-list" => fields::drop_down_list(from, facts),
        "floating-action-button" => buttons::floating(facts),
        "menu" => panes::menu(facts),
        "menu-button" => menu_actions::menu_button(from, facts),
        "menu-item" => panes::menu_item(from, facts),
        "navigation-bar" => bars::navigation_bar(from, facts),
        "navigation-drawer" => bars::drawer(facts),
        "navigation-drawer-item" => bars::drawer_item(facts),
        "navigation-rail" => bars::rail(facts),
        "navigation-rail-item" => bars::rail_item(facts),
        "progress-bar" => ranges::progress_bar(from, facts),
        "progress-ring" => ranges::progress_ring(from, facts),
        "radio-button" => choices::radio_button(from, facts),
        "range-slider" => ranges::range_slider(from, facts),
        "segment" => buttons::segment(facts),
        "segmented-control" => buttons::segmented_control(facts),
        "slider" => ranges::slider(from, facts),
        "snack-bar" => panes::snack_bar(facts),
        "switch" => choices::switch(from, facts),
        "tab" => bars::tab(facts),
        "tab-bar" => bars::tab_bar(facts),
        "tab-bar-item" => bars::tab_bar_item(facts),
        "tab-strip" => bars::tab_strip(),
        "text-field" => fields::text_field(from, facts),
        "time-input" => times::time_input(facts, &pickers::time()),
        "time-picker" => times::time_picker(facts, &pickers::time()),
        "toolbar-button" => menu_actions::toolbar_button(from, facts, "$textPrimary"),
        "toolbar" => bars::toolbar(from, facts),
        "tooltip" => panes::tooltip(from, facts),
        _ => fail(&format!("no builder of {kind}")),
    }
}
/// Plain geometry at the places the host shows.
pub(super) fn glyphs() -> Js {
    let check = js!({
        viewBox: "0 0 24 24",
        // Two bars of 2 with square ends, which a line of the look does not have.
        d: "M3.4 13.4L9 19L21 7L19.6 5.6L9 16.2L4.8 12Z",
        source: "drawn",
    });
    let circled = js!({
        viewBox: "0 0 24 24",
        d: "M5.53 13.34L9.19 17L17.66 8.53",
        stroke: 1.5,
        source: "drawn",
    });
    let close = js!({
        viewBox: "0 0 18 18",
        d: "M9 1A8 8 0 0 1 9 17A8 8 0 0 1 9 1ZM5 6.13L7.87 9L5 11.87L6.13 13L9 10.13L11.87 13L13 11.87L10.13 9L13 6.13L11.87 5L9 7.87L6.13 5Z",
        source: "drawn",
    });
    js!({
        barCut: bars::cut().glyph(),
        chipCheck: check,
        chipCircledCheck: circled,
        chipClose: close,
    })
}
