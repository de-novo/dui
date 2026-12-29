//! The AppKit host supplies the alignment rectangles, the title inset and
//! selected-row ink. Keep the row available to the SwiftUI list builder.
use super::*;
use panels::n as metric;

pub(crate) const SIZES: [&str; 5] = ["mini", "small", "regular", "large", "extraLarge"];
pub(crate) const SELECTION_STATES: [(&str, &str, &str); 2] = [
    ("inactive", "background", "$unemphasizedSelectedText"),
    ("scheme:dark", "color", "#ffffff"),
];
mod browser;
mod find;
pub(crate) mod glass;
mod image;
mod lists;
mod menus;
mod ring;
mod ruler;
mod scrubber;
mod slider;
mod tables;
mod text;
mod values;
use values::options;
pub(crate) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "form" | "icon-label" | "radio-group" | "card-section" | "card-row" | "card-switch" => {
            values::forms::build(f, kind)
        }
        "split-view" | "tab-sidebar" | "tab-sidebar-item" | "sidebar-shadow" | "font-sheet"
        | "beside-sidebar" | "page-corner" => glass::build(f, kind),
        "font-picker" => find::font::panel(f),
        "alert-dialog" => find::alert::panel(f),
        "bottom-sheet" => find::sheet(f),
        "find-bar" => find::bar(f),
        "menu" | "menu-item" | "menu-separator" | "menu-palette" | "menu-swatch" | "popover" => {
            menus::build(f, kind)
        }
        "rating-bar" => values::levels::rating(f),
        "gauge-input" => values::levels::accessory_input(f),
        "segment" | "segmented-control" | "split-button" | "tab-bar" | "tab-bar-item" | "page" => {
            values::segments::build(f, kind)
        }
        "button-capsule" => options::capsule(f),
        "button-tinted" => options::tinted(f),
        "button-hover-border" => Ok(options::hover()),
        "button-arrowless" => options::arrowless(f),
        "toggle-heights" => options::heights(f),
        "checkbox-room" => options::checkbox(f),
        "switch-gap" => {
            let base = f.case("switch-regular", &["geometry/frame"])?;
            Ok(number(options::gap(
                f,
                "switch-swiftui-regular-checked",
                "regular",
                value(frame(&base), "width")?,
            )?))
        }
        "slider" => values::slider(f),
        "scrollbar" => values::scrollbar(f),
        "stepper" | "expander" | "path-control" | "path-item" | "rule-editor"
        | "rule-editor-row" => values::marks::build(f, kind),
        "progress-bar" => values::bar(f),
        "plain-bar" => values::plain_bar(f),
        "text-area" => text::area(f),
        "progress-ring" => ring::ring(f),
        "status-item" => text::status(f),
        "circular-slider" => slider::circular(f),
        "drawer" => drawer::drawer(f),
        "swipe-actions" => Ok(swipes::actions()),
        "swipe-action" => swipes::action(f),
        "suggestion-list" => suggestions::list_control(f),
        "suggestion-section" => suggestions::section(f),
        "suggestion" => suggestions::row(f),
        "divider" => divider(f),
        "group-box" => group(f),
        "list" | "list-section" | "list-row" => lists::build(f, kind),
        "table" | "table-column" => tables::build(f, kind),
        "table-row" => layer(f, kind, tables::build(f, kind)?),
        "image-view" => image::view(f),
        "column-browser" => browser::browser(f),
        "browser-column" => browser::column(f),
        "browser-row" => browser::row(f),
        "ruler" => ruler::ruler(f),
        "ruler-marker" => Ok(ruler::marker()),
        "carousel" => scrubber::strip(f),
        "carousel-item" => scrubber::item(f),
        _ => Err(format!("unknown AppKit control {kind}")),
    }
}
fn box_control(name: &str, style: F, parts: F) -> F {
    F::object([
        ("source", text("box")),
        (
            "root",
            F::object([("name", text(name)), ("style", style), ("parts", parts)]),
        ),
    ])
}
fn divider(f: &impl Measurements) -> Read<F> {
    let case = f.case("divider", &["geometry/frame", "scenes/light/measured/line"])?;
    let line = probe(&case, "divider", "line")?;
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("top", number(round(value(line, "y")?))),
        ("height", number(round(value(line, "height")?))),
        ("background", text("$separator")),
    ]);
    let part = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", style),
    ]);
    Ok(box_control(
        "divider",
        F::object([
            ("width", text("fill")),
            ("height", frame(&case).at("height").clone()),
        ]),
        list([part]),
    ))
}

pub(super) fn row(f: &impl Measurements) -> Read<F> {
    let case = f.case("list-row", &["geometry/frame"])?;
    let view = frame(&case);
    let selected = f.case(
        "list-row-selected",
        &["scenes/light/ink", "scenes/dark/measured/corner"],
    )?;
    let ink = selected.at("scenes").at("light").at("ink");
    // In the light scene the label overlaps the sampled corner.
    let radius = selected
        .at("scenes")
        .at("dark")
        .at("measured")
        .at("corner")
        .number()
        .ok_or("list-row-selected has no corner in dark")?;
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("width", text("fill")),
        ("minHeight", view.at("height").clone()),
        ("color", text("$label")),
    ]);
    let when = list([
        condition(&["selected"], F::object([("color", text("$onAccent"))])),
        condition(
            &["selected", "inactive"],
            F::object([("color", text("$label"))]),
        ),
    ]);
    let right = value(view, "width")? - value(ink, "x")? - value(ink, "width")?;
    let fill = F::object([
        ("position", text("absolute")),
        ("top", ink.at("y").clone()),
        ("height", ink.at("height").clone()),
        ("left", ink.at("x").clone()),
        ("right", number(right)),
        ("background", text("$selectedContent")),
        ("borderRadius", number(round(radius))),
    ]);
    let selection = F::object([
        ("name", text("selection")),
        ("source", text("measured")),
        ("only", words(&["selected"])),
        ("style", fill),
    ]);
    let content = label("content", F::object([("position", text("relative"))]));
    Ok(F::object([
        ("source", text("row")),
        (
            "root",
            F::object([
                ("name", text("row")),
                ("style", style),
                ("when", when),
                ("parts", list([selection, content])),
            ]),
        ),
    ]))
}

fn group(f: &impl Measurements) -> Read<F> {
    let id = "group-box";
    let case = f.case(
        id,
        &[
            "parts",
            "scenes/light/measured/area",
            "scenes/light/measured/corner",
            "scenes/light/text",
        ],
    )?;
    let parts = case.at("parts");
    let area = probe(&case, id, "area")?;
    let inset = parts.at("titleRect").at("x");
    let start = case
        .at("scenes")
        .at("light")
        .at("text")
        .at("x")
        .number()
        .map(|n| number(round(n)))
        .unwrap_or_else(|| inset.clone());
    let title_style = F::object([
        ("whiteSpace", text("nowrap")),
        ("fontSize", parts.at("titleFont").at("pointSize").clone()),
        ("paddingStart", start),
        ("paddingEnd", inset.clone()),
        ("height", number(round(value(area, "y")?))),
    ]);
    let title = F::object([
        ("name", text("title")),
        ("source", text("measured")),
        ("style", title_style),
        ("slot", text("title")),
    ]);
    let fill = f.color("boxFill", id, "fill")?;
    let radius = probe(&case, id, "corner")?
        .number()
        .ok_or("missing box corner")?;
    let style = F::object([
        ("direction", text("column")),
        ("grow", number(1.)),
        ("background", text(&fill)),
        ("borderRadius", number(round(radius))),
        (
            "padding",
            parts.at("contentViewMargins").at("width").clone(),
        ),
        ("minHeight", number(round(value(area, "height")?))),
    ]);
    let when = list([condition(
        &["has:borderless"],
        F::object([("background", text("#00000000"))]),
    )]);
    let body = F::object([
        ("name", text("area")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", list([slot("content", column())])),
    ]);
    Ok(box_control(
        "box",
        F::object([("direction", text("column")), ("color", text("$label"))]),
        list([title, body]),
    ))
}

mod drawer;
mod suggestions;
mod swipes;

fn part(f: &impl Measurements, id: &str, key: &str, index: usize) -> Read<F> {
    let case = f.case(id, &[&format!("parts/{key}")])?;
    case.at("parts")
        .at(key)
        .items()
        .get(index)
        .cloned()
        .ok_or_else(|| format!("{id} has no {key}[{index}]"))
}

fn continuous(mut style: F) -> F {
    for corner in ["TopLeft", "TopRight", "BottomRight", "BottomLeft"] {
        style.put(&format!("corner{corner}Shape"), text("continuous"));
    }
    style
}

// The existing row and field builders supply the contents. Keep their order
// when adding the two swipe directions or attaching the three popup variants.
pub(crate) fn layer(f: &impl Measurements, kind: &str, mut look: F) -> Read<F> {
    if kind == "gauge" {
        return values::levels::gauge(f, look);
    }
    if kind == "field-variants" {
        let condition = values::marks::condition_control(f, "field", look)?;
        let entry = values::forms::layer(f, "form-entry", condition)?;
        let suggestions = layer(f, "text-field", entry)?;
        return values::forms::layer(f, "card-field", suggestions);
    }
    if let Some(control) = kind.strip_prefix("condition-") {
        return values::marks::condition_control(f, control, look);
    }
    if matches!(
        kind,
        "form-entry" | "card-field" | "token-field" | "radio-item"
    ) {
        return values::forms::layer(f, kind, look);
    }
    let mut root = look.at("root").clone();
    let mut style = root.at("style").clone();
    style.put("position", text("relative"));
    root.put("style", style);
    let cells = root.at("parts");
    let parts = match kind {
        "table-row" => {
            let mut open = look.at("open").items().to_vec();
            open.push(F::object([
                (
                    "if",
                    words(&["selected", "slot:leading-actions|trailing-actions"]),
                ),
                (
                    "what",
                    text("How the fill of a selected row moves with its cells"),
                ),
            ]));
            look.put("open", F::List(open));
            swipes::uncovered(f, cells)?
        }
        "search-field" | "text-field" => {
            let search = kind == "search-field";
            look.put(
                "hands",
                if search {
                    words(&["size", "variant"])
                } else {
                    words(&["size"])
                },
            );
            let mut result = cells.items().to_vec();
            result.extend(suggestions::attached(f, search)?);
            F::List(result)
        }
        _ => return Err(format!("unknown AppKit layer {kind}")),
    };
    root.put("parts", parts);
    look.put("root", root);
    Ok(look)
}
