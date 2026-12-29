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
mod image;
mod ring;
mod ruler;
mod scrubber;
mod slider;
mod text;
mod values;
use values::options;
pub(crate) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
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
        "progress-bar" => values::bar(f),
        "plain-bar" => values::plain_bar(f),
        "text-area" => text::area(f),
        "progress-ring" => ring::ring(f),
        "status-item" => text::status(f),
        "circular-slider" => slider::circular(f),
        "divider" => divider(f),
        "group-box" => group(f),
        "list-row" => row(f),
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

fn row(f: &impl Measurements) -> Read<F> {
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
