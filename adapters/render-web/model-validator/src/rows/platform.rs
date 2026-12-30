//! Single properties where the platforms differ from CSS, each drawn as a construction of its
//! own: a box's paint on a rectangle of its own, frames of embedded documents, the row under a
//! lens, list markers of a picture, items that give way one after the other, and boxes painted
//! in a scope of the top layer.
use super::{Case, Row, Table, images::image_css, row};
use crate::{
    Result,
    css::{amount, js, text, word},
    scene::{SceneNode, div, el, px},
    scenes::{over, stage},
    style, table, values,
};
use serde_json::{Value, json};

struct Rectangle {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// The rectangle of one `inset()`, `xywh()` or `rect()` in a box of `width` by `height`.
fn rectangle(own: &Value, width: f64, height: f64) -> Option<Rectangle> {
    let clips = own["clips"].as_array().filter(|clips| clips.len() == 1)?;
    let (form, shape) = clips[0]["shape"].as_object()?.iter().next()?;
    let length = |name: &str, basis: f64, auto: f64| {
        let part = &shape[name];
        match part["unit"].as_str() {
            _ if part == "auto" => auto,
            Some("percent") => (amount(part) * basis) / 100.0,
            Some("px") => amount(part),
            _ => f64::NAN,
        }
    };
    if form == "xywh" {
        return Some(Rectangle {
            x: length("x", width, 0.0),
            y: length("y", height, 0.0),
            width: length("width", width, 0.0),
            height: length("height", height, 0.0),
        });
    }
    let (x, y) = (length("left", width, 0.0), length("top", height, 0.0));
    // An inset is measured from the far edges, a `rect()` from the near ones.
    let (right, bottom) = match form.as_str() {
        "inset" => (
            width - length("right", width, 0.0),
            height - length("bottom", height, 0.0),
        ),
        "rect" => (
            length("right", width, width),
            length("bottom", height, height),
        ),
        _ => return None,
    };
    Some(Rectangle {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}

/// `decorationArea` (an Android view on its way to another size) is the rectangle on which the
/// box paints its background, borders and round corners in place of its border box, while its
/// content keeps its layout (source model, `decorationArea`). The reference draws that paint as
/// an absolutely placed box at the rectangle, under the content, with percentages of the border
/// box: an `inset(12% 16%)` of the scene's 100x60 box is the 68x45.6 rectangle at (16, 7.2).
fn decoration_area() -> Row {
    fn area(case: &Case) -> Option<Rectangle> {
        let frame = if case.word("boxSizing") == Some("border-box") {
            0.0
        } else {
            2.0 * case.px("borderWidth").unwrap_or(0.0)
        };
        let side = |property: &str| case.px(property).unwrap_or(0.0) + frame;
        rectangle(case.own("decorationArea")?, side("width"), side("height"))
    }
    // Not the rectangle of the shared xywh() example, which differs only in its round corners,
    // and those the area does not have.
    let own = json!({ "kind": "clipShape", "clips": [{ "shape": {
        "xywh": { "x": px(20), "y": px(10), "width": px(50), "height": px(30) },
    } }] });
    // A framed box with round corners and a line of text, which keeps its place.
    let framed = div(style! {
        boxSizing: "border-box", width: "100px", height: "60px", background: "#d0d8f0",
        borderWidth: "4px", borderStyle: "solid", borderColor: "#2060d0", borderRadius: "8px",
    });
    row(own, "none", stage([framed.target().text("Ag")]))
        .mapping(
            "construction of the box's own paint on a layer at the rectangle, under its content",
        )
        // The box keeps its border widths, without their colour, and is the layer's containing
        // block and stacking context.
        .draw(|case| {
            if area(case).is_none() {
                return Vec::new();
            }
            let own = [
                "position: relative",
                "z-index: 0",
                "background: none",
                "border-color: transparent",
            ];
            own.map(str::to_owned).into()
        })
        .append(|case| {
            let area = area(case).filter(|area| area.width > 0.0 && area.height > 0.0);
            let Some(area) = area else {
                return String::new();
            };
            let border = case.px("borderWidth").unwrap_or(0.0);
            let css = |property: &str, initial: &str| {
                case.text(property).unwrap_or_else(|| initial.to_owned())
            };
            format!(
                "<div style=\"position: absolute; z-index: -1; box-sizing: border-box; \
                 left: {}px; top: {}px; width: {}px; height: {}px; background-color: {}; \
                 border: {}px {} {}; border-radius: {}\"></div>",
                js(area.x - border),
                js(area.y - border),
                js(area.width),
                js(area.height),
                css("background", "transparent"),
                js(border),
                css("borderStyle", "none"),
                css("borderColor", "currentcolor"),
                css("borderRadius", "0"),
            )
        })
}

/// Frames of embedded documents (CSS Sizing 4 §frame-sizing). Chrome 161 parses `frame-sizing`
/// but never resizes a frame: an iframe whose document is larger than the default object size,
/// or smaller, stays 300x150 with every value, also with the `responsive-embedded-sizing` meta
/// in the embedded document and with the `ResponsiveIframes` feature switched on. dui draws
/// what Chrome draws, so the value has no effect. Each cell proves that a frame keeps its size;
/// should Chrome start to resize, its reference grows and the cell fails.
fn embedded_content_sizing() -> Row {
    // It paints nothing, and its content is smaller than 300x150, so a frame it sized would
    // show all four borders inside the compared stage.
    let document = "<!doctype html><html style=\"overflow:hidden\"><body style=\"margin:0\"><div style=\"width:120px;height:70px\"></div></body></html>";
    let mut frame = el(
        "iframe",
        style! {
            display: "block", width: "auto", height: "auto", borderWidth: "4px",
            borderStyle: "solid", borderColor: "#0000aa",
        },
    );
    // The guard of the cell: the baseline draws the frame its content would size.
    frame.baseline_style = style! { width: "120px", height: "70px" };
    row("content-height", "auto", stage([frame.target()]))
        .css("frame-sizing")
        .unless("auto", "content-width")
        .attributes(|_| vec![("srcdoc".to_owned(), document.to_owned())])
        .mapping("Chrome 161 never resizes a frame by frame-sizing, so the value has no effect; the reference loads a larger document and keeps the default object size")
}

/// `lensMagnification` (Flutter `ListWheelScrollView.magnification`) enlarges the row of a
/// scroller whose center lies at the center of the viewport by that factor, around the
/// viewport's center (source model, `lensMagnification`). The scene's scroller is 90px tall
/// with three rows of 30px, so the middle one is under the lens; the reference scales it about
/// its own center, which is there.
fn lens_magnification() -> Row {
    /// The colour of the row under the lens, by which the reference knows it.
    const MIDDLE: &str = "#2060d0";
    let scroller = div(style! {
        width: "120px", height: "90px", overflowY: "auto", overflowX: "hidden",
    })
    .with(
        ["#d04020", MIDDLE, "#d0a020"].map(|fill| div(style! { height: "30px", background: fill })),
    );
    row(1.5, 1, stage([scroller.target()]))
        .numbers(1.5, 1.25)
        .children(|case, child| {
            let under = child
                .get("background")
                .is_some_and(|own| own["value"] == MIDDLE);
            if !under || case.value["kind"] != "number" {
                return Vec::new();
            }
            vec![format!("transform: scale({})", text(&case.value["value"]))]
        })
        .mapping("construction of a scale of the row under the lens about the viewport's center")
}

/// List markers drawn from a picture (CSS Lists 3 §3.1 `list-style-image`). The marker stands
/// inside the item, so the 70px test picture lands in the stage; a gradient marker takes
/// Chrome's size for an image without one.
fn list_style_image() -> Result<Row> {
    let item = el(
        "li",
        style! { background: "#eeeeee", listStylePosition: "inside" },
    );
    let list = el(
        "ul",
        style! { marginTop: "0px", marginBottom: "0px", paddingStart: "8px" },
    );
    let mut scene = stage([list.with([
        item.target().text("Item"),
        el("li", Vec::new()).text("Next"),
    ])]);
    // A text marker is drawn with the item's font, which the model must name.
    scene.style = over(scene.style, style! { fontFamily: "serif" });
    let picture = || values::image("url");
    Ok(row(picture()?, "none", scene)
        .unless("none", picture()?)
        .draw(|case| {
            let own = word(Some(case.value)).map(str::to_owned);
            own.or_else(|| image_css(case.value))
                .map(|image| format!("list-style-image: {image}"))
                .into_iter()
                .collect()
        })
        .mapping("adapter draws the model's list marker image as the CSS list-style-image of the same picture"))
}

/// `shrinkOrder: last-first` (Compose `Row`) lets each item take what it wants of the room
/// those before it leave, down to nothing, with the space after it part of that room (source
/// model, `shrinkOrder`). The reference places the items in grid tracks of the sizes that rule
/// gives the scene's row: 70, 50 and 40px wide with 6px between them in 140px take 70, 6, 50, 6
/// and the 8px left, where flex layout shrinks all three by their widths.
fn shrink_order() -> Row {
    let gives_way = |order: Option<&Value>, values: Option<&str>| {
        word(order) == Some("last-first") && values == Some("flex")
    };
    let item = |width: &str, fill: &str| div(style! { width: width, background: fill });
    let crowded = div(style! {
        display: "flex", width: "140px", height: "30px", columnGap: "6px",
    })
    .with([
        item("70px", "#d04020"),
        item("50px", "#2060d0"),
        item("40px", "#20a040"),
    ]);
    row("last-first", "together", stage([crowded.target()]))
        // The winning value, where the contrast is declared first on the same element.
        .draw(move |case| {
            if !gives_way(case.own("shrinkOrder"), case.word("display")) {
                return Vec::new();
            }
            let tracks = ["display: grid", "grid-template-columns: 70px 50px 8px"];
            tracks.map(str::to_owned).into()
        })
        // An item fills its track.
        .children(move |case, _| {
            if !gives_way(Some(case.value), case.word("display")) {
                return Vec::new();
            }
            ["width: auto", "min-width: 0"].map(str::to_owned).into()
        })
        .mapping(
            "construction of the items at the sizes they get one after the other, as their largest",
        )
}

/// `topLayerScope: painted` (the overlay of a Compose `SharedTransitionLayout`) paints the
/// boxes inside it with `topLayer: painted` at its own end, over its content and below what
/// follows it, where without a scope they are painted after the whole document (source model,
/// `topLayer` and `topLayerScope`). The reference writes the scope as a stacking context (CSS 2
/// Appendix E) and the painted box as positioned above everything in it.
fn top_layer_scope() -> Row {
    let filled = |width: &str, height: &str| div(style! { width: width, height: height });
    // A scope with a painted box under the box after it, and a positioned box after the scope
    // over the lower half of both: the painted box shows over the second box where the last
    // does not cover them and, without the scope, over the last box as well.
    let scope = div(Vec::new()).with([
        filled("60px", "40px").and(style! { background: "#d04020", topLayer: "painted" }),
        filled("80px", "40px").and(style! { marginTop: "-20px", background: "#2060d0" }),
    ]);
    let last: SceneNode = div(style! {
        position: "relative", width: "100px", height: "30px", marginTop: "-30px",
        background: "#20a040",
    });
    row("painted", "none", stage([scope.target(), last]))
        .draw(|case| {
            let painted = case.word("topLayerScope") == Some("painted");
            let css = painted.then(|| "isolation: isolate".to_owned());
            css.into_iter().collect()
        })
        // A painted box is raised over every box of the stacking context it paints in.
        .children(|_, child| {
            if word(child.get("topLayer")) != Some("painted") {
                return Vec::new();
            }
            ["position: relative", "z-index: 2000000000"]
                .map(str::to_owned)
                .into()
        })
        .mapping("construction of the painted boxes raised over the content of their scope, a stacking context")
}

pub fn rows() -> Result<Table> {
    Ok(table! {
        decorationArea: decoration_area(),
        embeddedContentSizing: embedded_content_sizing(),
        lensMagnification: lens_magnification(),
        listStyleImage: list_style_image()?,
        shrinkOrder: shrink_order(),
        topLayerScope: top_layer_scope(),
    })
}
