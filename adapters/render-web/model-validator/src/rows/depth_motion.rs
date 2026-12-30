//! Transforms in depth: perspective, its origin, the depth of a transform's origin, shared 3D
//! rendering contexts and hidden back faces (CSS Transforms 2); and motion paths: the path a box
//! is placed on, the place along it, the box's turn, the point of the box on the path and where
//! a path without its own start begins (CSS Motion Path 1). The scenes are those of the
//! pictures in `src/pictures.ts`.
use super::{Case, Table, row};
use crate::{
    Result,
    css::{js, text, word},
    reference::clip_shape_css,
    scene::{Decl, SceneNode, decl, div, px},
    scenes::{over, stage},
    style, table, values,
};
use serde_json::{Value, json};

/// A turn about an axis in the plane, as the pictures write it.
fn turn(degrees: i32) -> Value {
    json!({ "kind": "transforms", "operations": [
        { "rotate3d": { "x": 0, "y": 1, "z": 0, "degrees": degrees } },
    ] })
}

fn card() -> Vec<Decl> {
    style! {
        width: "90px", height: "60px", background: "#8888ff", borderWidth: "2px",
        borderStyle: "solid",
    }
}

fn depth_rows() -> Table {
    let deep = |style: Vec<Decl>| {
        stage([div(style! {
            width: "160px", height: "100px", background: "#eeeeee",
        })
        .and(style)
        .target()
        .with([div(card()).and(style! { transform: turn(50) })])])
    };
    let origin = || {
        // The shared `+ 13` puts both origins far past the box; a third keeps the contrast
        // near it.
        let scene = deep(style! { perspectiveDistance: "120px" });
        row("0%", "100%", scene).over(3.0).draw(|case| {
            let axis = |name: &str| case.text(name).unwrap_or_else(|| "50%".to_owned());
            let (x, y) = (axis("perspectiveOriginX"), axis("perspectiveOriginY"));
            vec![format!("perspective-origin: {x} {y}")]
        })
    };
    let raised = div(card()).and(style! { marginStart: "30px", transform: turn(60) });
    let nested = div(style! {
        width: "120px", height: "70px", background: "#dddddd", transform: turn(60),
    })
    .with([div(style! {
        width: "80px", height: "50px", background: "#8888ff", transform: turn(-60),
    })
    .text("Ag")]);
    let rows: Table = table! {
        perspectiveDistance: row("120px", "none", deep(Vec::new())).css("perspective"),
        perspectiveOriginX: origin(),
        perspectiveOriginY: origin(),
        // The parent's perspective shows how far the turned box's origin lies from its plane.
        transformOriginZ: row("40px", "-40px", stage([div(style! {
            width: "160px", height: "100px", perspectiveDistance: "200px",
        }).with([raised.target()])])).draw(|case| {
            let axis = |name: &str, initial: &str| {
                case.text(name).unwrap_or_else(|| initial.to_owned())
            };
            vec![format!(
                "transform-origin: {} {} {}",
                axis("transformOriginX", "50%"),
                axis("transformOriginY", "50%"),
                axis("transformOriginZ", "0px"),
            )]
        }),
        // Shared: the child turned back keeps the parent's depth instead of being flattened.
        transformDepthMode: row("shared", "flat", stage([nested.target()]))
            .css_words("transform-style", &[("shared", "preserve-3d")]),
        backFaceVisibility: row("hidden", "visible", stage([
            div(card()).and(style! { transform: turn(180) }).target(),
        ])).css("backface-visibility"),
    };
    // Chrome rasterizes a box turned in 3D by where it stands on the page, so every depth cell
    // captures its reference and baseline in turn at the target's place.
    rows.into_iter()
        .map(|(property, row)| (property, row.in_turn()))
        .collect()
}

fn clip(shape: Value) -> Value {
    json!({ "kind": "clipShape", "clips": [{ "shape": shape }] })
}

/// A path of one straight segment, as the model writes one.
fn segment(from: [i32; 2], to: [i32; 2]) -> Value {
    clip(json!({ "path": { "segments": [
        { "kind": "move", "x": from[0], "y": from[1] },
        { "kind": "line", "x": to[0], "y": to[1] },
    ] } }))
}

/// `offset-path`: the model's straight-segment paths as SVG path data, other shapes as CSS.
fn path_css(case: &Case) -> Vec<String> {
    let segments = case.value["clips"][0]["shape"]["path"]["segments"].as_array();
    let path = if let Some(own) = word(Some(case.value)) {
        Some(own.to_owned())
    } else if let Some(segments) = segments {
        let data: Vec<String> = segments
            .iter()
            .map(|segment| {
                let start = if segment["kind"] == "move" { "M" } else { "L" };
                format!("{start}{} {}", text(&segment["x"]), text(&segment["y"]))
            })
            .collect();
        Some(format!("path(\"{}\")", data.join(" ")))
    } else {
        clip_shape_css(case.value)
    };
    path.map(|path| format!("offset-path: {path}"))
        .into_iter()
        .collect()
}

/// `offset-rotate` from its mode and angle: `fixed` is the angle alone.
fn rotate_css(case: &Case) -> Vec<String> {
    let value = |name: &str| case.own(name).map(|own| &own["value"]);
    let mode = value("offsetRotateMode").map_or_else(|| "auto".to_owned(), text);
    let angle = value("offsetRotateAngle").and_then(Value::as_f64);
    let mode = if mode == "fixed" {
        String::new()
    } else {
        format!("{mode} ")
    };
    vec![format!(
        "offset-rotate: {mode}{}deg",
        js(angle.unwrap_or(0.0))
    )]
}

/// `offset-anchor` or `offset-position` from both axes. An unset axis takes the property's
/// initial keyword; one keyword for both axes is written as is. Otherwise an `auto` anchor axis
/// is the transform origin's, here the centre, and a `normal` position axis the centre.
fn point_css(
    css: &'static str,
    property: &str,
    initial: &'static str,
) -> impl Fn(&Case) -> Vec<String> + Send + Sync + use<> {
    let axes = [format!("{property}X"), format!("{property}Y")];
    move |case| {
        let words = axes.each_ref().map(|axis| match case.own(axis) {
            None => Some(initial),
            own => word(own),
        });
        if let [Some(x), Some(y)] = words
            && x == y
        {
            return vec![format!("{css}: {x}")];
        }
        if css == "offset-position" && words.contains(&Some("auto")) {
            return Vec::new();
        }
        let part = |axis: &str| {
            let own = case.own(axis).filter(|own| own["kind"] != "keyword");
            own.map_or_else(|| Some("50%".to_owned()), |_| case.text(axis))
        };
        let parts = part(&axes[0]).zip(part(&axes[1]));
        parts
            .map(|(x, y)| format!("{css}: {x} {y}"))
            .into_iter()
            .collect()
    }
}

fn motion_rows() -> Result<Table> {
    let along = |style: Vec<Decl>| -> SceneNode {
        let own = style! {
            position: "absolute", top: "0px", left: "0px", width: "40px", height: "20px",
            background: "#ff8000",
        };
        let front = div(style! { width: "10px", height: "20px", background: "#0000ff" });
        stage([div(over(own, style)).target().with([front])])
    };
    // Level, so that a box placed on it is not turned and its edges stay on whole pixels.
    let level = || segment([10, 50], [150, 50]);
    // Rising, so that `auto` turns the box and `fixed` does not.
    let rising = segment([20, 80], [140, 20]);
    let on_level = |distance: Option<&str>| {
        along(
            style! { offsetPath: level(), offsetRotateMode: "fixed" }
                .into_iter()
                .chain(distance.map(|distance| decl("offsetDistance", distance)))
                .collect(),
        )
    };
    // Small lengths: the shared ones put the box's point past the stage at 1440px wide.
    let anchor = || {
        row("0%", "100%", on_level(Some("50%")))
            .small_lengths()
            .draw(point_css("offset-anchor", "offsetAnchor", "auto"))
            .named("offset-anchor")
    };
    // A circle without a centre starts at the offset position.
    let position = || {
        let around = clip(json!({ "circle": { "radius": px(30) } }));
        row(
            "0%",
            "100%",
            along(style! { offsetPath: around, offsetRotateMode: "fixed" }),
        )
        .draw(point_css("offset-position", "offsetPosition", "normal"))
        .named("offset-position")
    };
    Ok(table! {
        offsetPath: row(values::clip_shape("circle")?, "none", along(style! {
            offsetDistance: "20%", offsetRotateMode: "fixed",
        })).draw(path_css).named("offset-path"),
        offsetDistance: row("40px", "90px", on_level(None)).css("offset-distance"),
        offsetRotateMode: row("fixed", "auto", along(style! {
            offsetPath: rising, offsetDistance: "50%",
        })).draw(rotate_css).named("offset-rotate"),
        offsetRotateAngle: row(30, 0, along(style! {
            offsetPath: level(), offsetDistance: "50%", offsetRotateMode: "fixed",
        })).numbers(30.0, 0.0).draw(rotate_css).named("offset-rotate"),
        offsetAnchorX: anchor(),
        offsetAnchorY: anchor(),
        offsetPositionX: position(),
        offsetPositionY: position(),
    })
}

pub fn rows() -> Result<Table> {
    let mut rows = depth_rows();
    rows.extend(motion_rows()?);
    Ok(rows)
}
