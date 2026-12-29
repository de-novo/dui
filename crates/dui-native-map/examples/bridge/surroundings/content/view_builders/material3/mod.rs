//! The design of Material 3 in the Android library. Each builder changes the entry of
//! `material3` or of another look where the host measured something else.
use super::writing::*;
use super::*;
pub(super) mod bar_cut;
mod bars;
mod buttons;
mod choices;
pub(super) mod dates;
pub(super) mod fields;
pub(super) mod menu_actions;
mod pages;
mod panes;
mod ranges;
pub(super) mod steps;
pub(super) mod times;
pub(super) mod toolbar_insets;
pub(super) mod windows;

const KINDS: [&str; 43] = [
    "alert-dialog",
    "badge",
    "bottom-sheet",
    "button",
    "carousel",
    "checkbox",
    "chip",
    "date-picker",
    "drop-down-list",
    "floating-action-button",
    "icon-button",
    "list-row",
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
    "search-field",
    "search-view",
    "segment",
    "segmented-control",
    "slider",
    "snack-bar",
    "split-button",
    "split-button-leading",
    "split-button-trailing",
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
/// Every kind whose look differs from `material3`, in the order of the table.
pub(super) fn controls() -> Outcome {
    builders("material3", &KINDS)
}
pub(super) fn build(kind: &str, from: Js) -> Outcome {
    let facts = Facts(from.need("facts"));
    match kind {
        "alert-dialog" => panes::alert_dialog(from, facts),
        "badge" => panes::badge(from),
        "bottom-sheet" => bars::bottom_sheet(from, facts),
        "button" => buttons::button(from, facts),
        "carousel" => pages::carousel(facts),
        "checkbox" => choices::checkbox(from, facts),
        "chip" => choices::chip(from, facts),
        "date-picker" => dates::date_picker(facts, &dates::material3()),
        "drop-down-list" => fields::drop_down_list(from, facts),
        "floating-action-button" => buttons::floating(from, facts),
        "icon-button" => buttons::icon_button(from, facts),
        "list-row" => bars::list_row(from, facts),
        "menu-button" => menu_actions::menu_button(from, facts),
        "menu-item" => panes::menu_item(from, facts),
        "navigation-bar" => panes::navigation_bar(from, facts),
        "navigation-drawer" => bars::drawer(from, facts),
        "navigation-drawer-item" => bars::drawer_item(from, facts),
        "navigation-rail" => panes::rail(from, facts),
        "navigation-rail-item" => panes::rail_item(from, facts),
        "progress-bar" => ranges::progress_bar(from, facts),
        "progress-ring" => ranges::progress_ring(from, facts),
        "radio-button" => choices::radio_button(from, facts),
        "range-slider" => ranges::range_slider(from, facts),
        "search-field" => fields::search_field(from, facts),
        "search-view" => pages::search_view(from, facts),
        "segment" => choices::segment(from, facts),
        "segmented-control" => choices::segmented_control(from),
        "slider" => ranges::slider(from, facts),
        "snack-bar" => panes::snack_bar(from, facts),
        "split-button" => buttons::split(from, facts),
        "split-button-leading" => buttons::split_leading(from),
        "split-button-trailing" => buttons::split_trailing(from, facts),
        "switch" => choices::switch(from),
        "tab" => panes::tab(from, facts),
        "tab-bar" => panes::tab_bar(from),
        "tab-bar-item" => panes::tab_bar_item(from, facts),
        "tab-strip" => panes::tab_strip(from),
        "text-field" => fields::text_field(from, facts),
        "time-input" => times::time_input(facts, &times::material3()),
        "time-picker" => times::time_picker(facts, &times::material3()),
        "toolbar-button" => menu_actions::toolbar_button(from, facts, "$onSurface"),
        "toolbar" => bars::toolbar(from, facts),
        "tooltip" => panes::tooltip(from, facts),
        _ => fail(&format!("no builder of {kind}")),
    }
}
/// Plain geometry at the places the host shows.
pub(super) fn glyphs() -> Js {
    js!({
        materialWave: ranges::material_wave(),
        barCut: bars::legacy_cut().glyph(),
        materialBack: {
          viewBox: "0 0 24 24",
          d: "M20 11H7.8L13.4 5.4L12 4L4 12L12 20L13.4 18.6L7.8 13H20Z",
          source: "drawn",
        },
        materialCalendar: {
          viewBox: "0 0 24 24",
          d: "M2 5A2 2 0 0 1 4 3H5V1H7V3H17V1H19V3H20A2 2 0 0 1 22 5V21A2 2 0 0 1 20 23H4A2 2 0 0 1 2 21ZM4 8V21H20V8Z",
          source: "drawn",
        },
        materialCheck: {
          viewBox: "0 0 18 18",
          d: "M3.85 9.2L7.05 12.4L14.2 5.25",
          stroke: 2,
          source: "drawn",
        },
        materialChipCheck: {
          viewBox: "0 0 18 18",
          d: "M4.25 9.9L7 12.65L13.15 6.5",
          stroke: 1.06,
          source: "drawn",
        },
        materialChevronLeft: {
          viewBox: "0 0 24 24",
          d: "M15.4 7.4L14 6L8 12L14 18L15.4 16.6L10.8 12Z",
          source: "drawn",
        },
        materialChevronRight: {
          viewBox: "0 0 24 24",
          d: "M8.6 7.4L10 6L16 12L10 18L8.6 16.6L13.2 12Z",
          source: "drawn",
        },
        materialClock: {
          viewBox: "0 0 24 24",
          d: "M12 2A10 10 0 0 1 12 22A10 10 0 0 1 12 2ZM12 4A8 8 0 0 0 12 20A8 8 0 0 0 12 4ZM11 6H13V12L17 14.9L16 16.3L11 13Z",
          source: "drawn",
        },
        materialClose: {
          viewBox: "0 0 24 24",
          d: "M6.4 5L12 10.6L17.6 5L19 6.4L13.4 12L19 17.6L17.6 19L12 13.4L6.4 19L5 17.6L10.6 12L5 6.4Z",
          source: "drawn",
        },
        materialDash: { viewBox: "0 0 18 18", d: "M4 8H14V10H4Z", source: "drawn" },
        materialEdit: {
          viewBox: "0 0 24 24",
          d: "M3 17.25V21H6.75L17.8 9.95L14.05 6.2ZM15.15 5.1L17 3.25Q17.7 2.95 18.4 3.25L20.7 5.6Q21 6.3 20.7 7.05L18.9 8.85Z",
          source: "drawn",
        },
        materialError: {
          viewBox: "0 0 24 24",
          d: "M12 2A10 10 0 0 1 12 22A10 10 0 0 1 12 2ZM11 7V13H13V7ZM11 15V17H13V15Z",
          source: "drawn",
        },
        materialKeyboard: {
          viewBox: "0 0 24 24",
          d: "M2 7A2 2 0 0 1 4 5H20A2 2 0 0 1 22 7V17A2 2 0 0 1 20 19H4A2 2 0 0 1 2 17ZM5 8V10H7V8ZM8 8V10H10V8ZM11 8V10H13V8ZM14 8V10H16V8ZM17 8V10H19V8ZM5 11V13H7V11ZM8 11V13H10V11ZM11 11V13H13V11ZM14 11V13H16V11ZM17 11V13H19V11ZM8 15V17H16V15Z",
          source: "drawn",
        },
    })
}
