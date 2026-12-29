//! The look of standard AppKit controls, from what the AppKit reference host recorded in
//! rules/controls/measured/appkit.v1.json. A size, rect, font or system color comes from AppKit's
//! own answer; a fill, corner or mark that AppKit does not answer comes from the host's picture and
//! is cited as `measured`.
use crate::native::*;
use crate::{builders, channels, marks, near, nearest, over, round};
use dui_native_map::foundation::fact::FactValue as F;
use dui_native_map::foundation::number::js_text;

mod bar_styles;
mod bars;
mod bezels;
mod buttons;
mod calendar;
mod choices;
mod color_panel;
mod colors;
mod dates;
mod fields;
mod menus;
mod paint;
mod palette;
mod parts;
mod sources;
mod touch_bar;
mod touch_colors;
mod window_bar;
use paint::*;
use palette::like;
use parts::*;

/// The kinds in the order of the table.
const CONTROLS: [&str; 85] = [
    "alert-dialog",
    "autocomplete-field",
    "bottom-sheet",
    "button",
    "button-group",
    "calendar",
    "carousel",
    "carousel-item",
    "checkbox",
    "date-field",
    "date-picker",
    "divider",
    "expander",
    "drop-down-list",
    "circular-slider",
    "column-browser",
    "browser-column",
    "browser-row",
    "find-bar",
    "form",
    "gauge",
    "group-box",
    "icon-label",
    "image-view",
    "list",
    "list-row",
    "list-section",
    "menu",
    "menu-button",
    "menu-item",
    "menu-palette",
    "menu-separator",
    "menu-swatch",
    "navigation-bar",
    "page",
    "password-field",
    "path-control",
    "path-item",
    "popover",
    "progress-bar",
    "progress-ring",
    "radio-button",
    "radio-group",
    "radio-item",
    "rating-bar",
    "rule-editor",
    "rule-editor-row",
    "ruler",
    "ruler-marker",
    "scrollbar",
    "search-field",
    "segment",
    "segmented-control",
    "slider",
    "split-button",
    "split-view",
    "stepper",
    "suggestion",
    "swipe-action",
    "swipe-actions",
    "suggestion-list",
    "suggestion-section",
    "switch",
    "tab-bar",
    "tab-bar-item",
    "tab-sidebar",
    "tab-sidebar-item",
    "table",
    "table-column",
    "table-row",
    "text-area",
    "text-field",
    "text-label",
    "toggle-button",
    "toolbar",
    "status-item",
    "color-button",
    "color-picker",
    "font-picker",
    "drawer",
    "token-field",
    "touch-bar",
    "touch-bar-item",
    "toolbar-button",
    "window",
];

/// The gauge of a control and the accessory gauges of SwiftUI beside it.
fn gauge(f: &Facts) -> Read<F> {
    let config = builders::appkit::build(f, "gauge-input")?;
    let look = accessory::Look {
        bare: "-bare",
        color: "$label",
        mark: "$gaugeMark",
        second: "$secondaryLabel",
        bar: config.at("colors").at("bar").clone(),
        open: config.at("sizes").at("open").clone(),
        whole: config.at("sizes").at("whole").clone(),
        name: config.at("sizes").at("name").clone(),
    };
    let parts = accessory::gauges(f, &look)?;
    let input = obj! { config: config, parts: parts, variant: accessory::ACCESSORY, open: accessory::open() };
    builders::appkit::layer(f, "gauge", input)
}

fn build(f: &Facts, kind: &str) -> Read<F> {
    let layer = |layer: &str, look: F| builders::appkit::layer(f, layer, look);
    match kind {
        "autocomplete-field" => fields::combo(f),
        "button" => buttons::button(f),
        "button-group" => bars::button_group(f),
        "calendar" => calendar::calendar(f),
        "checkbox" => choices::checkbox(f),
        "color-button" => colors::color_well(f),
        "color-picker" => color_panel::color_panel(f),
        "date-field" => dates::date_field(f),
        "date-picker" => dates::date_picker(f),
        "drop-down-list" => layer("condition-menu", menus::popup(f)?),
        "gauge" => gauge(f),
        "menu-button" => menus::pull_down(f),
        "navigation-bar" => window_bar::navigation_bar(f),
        "password-field" => layer("card-field", fields::password_field(f)?),
        "radio-button" => choices::radio(f),
        "radio-item" => layer("radio-item", choices::radio(f)?),
        "search-field" => {
            let look = fields::in_sidebar(fields::search(f)?, f)?;
            layer("search-field", bars::with_toolbar_search(look, f)?)
        }
        "switch" => choices::toggle(f),
        "text-field" => layer("field-variants", fields::text_field(f)?),
        "text-label" => layer("condition-label", fields::label(f)?),
        "toggle-button" => buttons::toggle_button(f),
        "token-field" => layer("token-field", fields::token_field(f)?),
        "toolbar" => window_bar::toolbar(f),
        "toolbar-button" => bars::toolbar_button(f),
        "touch-bar" => Ok(touch_bar::touch_bar()),
        "touch-bar-item" => touch_bar::touch_bar_item(f),
        "window" => Ok(window_bar::window()),
        _ => builders::appkit::build(f, kind),
    }
}

pub(crate) fn table(measured: &F) -> Read<F> {
    let f = &Facts::new(measured, None);
    let colors = palette::system_colors(f)?;
    let mut controls = Vec::new();
    for kind in CONTROLS {
        let look = build(f, kind).map_err(|error| format!("{kind}: {error}"))?;
        controls.push((kind.to_owned(), states::rounded(kind, look)));
    }
    // The builders have read every color; AppKit fills a selected row with the
    // unemphasized color while its window is inactive.
    let mut twins = f.inactive();
    twins.put("selectedContent", text("unemphasizedSelectedContent"));
    let heights = lines::Heights::of(measured.at("cases"));
    let line = |size: f64| heights.line(size);
    for (_, look) in &mut controls {
        let root = lines::typeset(&states::expand(look.at("root"), &twins), &line);
        look.put("root", root);
    }
    let size = measured.at("fonts").at("systemFontSize").n("regular")?;
    Ok(obj! {
        schemaVersion: 1,
        look: "appkit",
        textUnit: "dp",
        base: obj! {
            fontFamily: "system-ui", fontSize: size, _: line(size), fontWeight: 400, pixelSnapping: "half-down",
            textWidthRounding: "device-pixel",
        },
        sources: sources::sources(),
        colors: palette::finished(f, colors)?,
        glyphs: f.glyphs(),
        controls: F::Record(controls),
    })
}

#[cfg(test)]
mod tests;
