//! Two small-control rows share field and segment measurements.
use super::*;
use values::marks::{ink, note, sample, shape};
pub(super) mod alert;
mod fields;
pub(super) mod font;
mod sign;
const BAR: &str = "find-bar";
const REPLACE: &str = "find-bar-replace";
const TEXT: &str = "find-bar-text";

fn small(kind: &str, label: &str, state: Option<F>) -> F {
    let mut item = F::object([
        ("kind", text(kind)),
        ("size", text("small")),
        ("inherit", words(&["inactive"])),
    ]);
    if let Some(state) = state {
        item.put("state", state);
    }
    item.put("texts", F::object([("label", text(label))]));
    item
}
fn checkbox(on: bool) -> F {
    let (flag, state) = if on {
        ("has:replaces", words(&["checked"]))
    } else {
        ("!has:replaces", list([]))
    };
    F::object([
        ("name", text("replace")),
        ("only", words(&[flag])),
        ("style", F::object([("shrink", number(0.))])),
        ("use", small("checkbox", "Replace", Some(state))),
    ])
}
fn segment(label: &str) -> F {
    let style = F::object([
        ("alignSelf", text("stretch")),
        ("direction", text("column")),
        ("justifyContent", text("center")),
    ]);
    F::object([
        ("name", text("segment")),
        ("style", style),
        ("use", small("segment", label, None)),
    ])
}
fn replacing(f: &impl Measurements, track: &F, corner: F, margin: f64) -> Read<F> {
    let field = fields::replace(f)?;
    let style = F::object([
        ("shrink", number(0.)),
        ("height", track.at("height").clone()),
        ("width", track.at("width").clone()),
        ("marginEnd", number(margin)),
        ("borderRadius", corner),
        ("background", text("$segmentTrack")),
        ("alignItems", text("center")),
    ]);
    let line = F::object([
        ("width", number(1.)),
        ("height", sample(f, BAR, "between")?.at("height").clone()),
        ("background", text("$segmentLine")),
    ]);
    let parts = list([
        segment("Replace"),
        F::object([("name", text("line")), ("style", line)]),
        segment("All"),
    ]);
    let buttons = F::object([
        ("name", text("buttons")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]);
    let row = F::object([
        ("alignItems", text("center")),
        ("gap", number(8.)),
        ("paddingStart", number(8.)),
        ("height", number(22.)),
    ]);
    Ok(F::object([
        ("name", text("replacing")),
        ("source", text("measured")),
        ("only", words(&["has:replaces"])),
        ("style", row),
        ("parts", list([field, buttons])),
    ]))
}

pub(super) fn bar(f: &impl Measurements) -> Read<F> {
    let width = value(frame(&f.case(BAR, &["geometry/frame"])?), "width")?;
    let replace = sample(f, REPLACE, "replaceTrack")?;
    let corner = glass::corner(f, REPLACE, "replaceTrack", 4., "light")?;
    let track = sample(f, BAR, "track")?;
    let margin = width - value(&track, "x")? - value(&replace, "width")?;
    let style = F::object([
        ("direction", text("column")),
        ("width", text("fill")),
        ("paddingY", number(6.)),
        ("gap", number(4.)),
        ("position", text("relative")),
        ("background", text("$textBackground")),
    ]);
    let row = F::object([
        ("alignItems", text("center")),
        ("gap", number(8.)),
        ("paddingX", number(8.)),
        ("height", track.at("height").clone()),
    ]);
    let done = F::object([
        ("name", text("done")),
        ("style", F::object([("shrink", number(0.))])),
        ("use", small("button", "Done", None)),
    ]);
    let parts = list([
        fields::find(f)?,
        fields::steps(f, &track)?,
        done,
        checkbox(false),
        checkbox(true),
    ]);
    let find = F::object([("name", text("find")), ("style", row), ("parts", parts)]);
    let replacing = replacing(f, &replace, corner, margin)?;
    let stroke = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("bottom", number(0.)),
        ("height", number(1.)),
        ("background", ink(f, "findLine", BAR, "line")?),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", stroke),
    ]);
    let root = F::object([
        ("name", text("bar")),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([find, replacing, line])),
    ]);
    let open = list([
        F::object([("what", note("The arrows"))]),
        F::object([(
            "what",
            text("The titles in another language than English: AppKit writes them itself"),
        )]),
    ]);
    Ok(F::object([
        ("source", text("find")),
        ("open", open),
        ("root", root),
    ]))
}

pub(super) fn sheet(f: &impl Measurements) -> Read<F> {
    let size = |name: &str| -> Read<F> {
        Ok(frame(&f.case(&format!("bottom-sheet-{name}"), &["geometry/frame"])?).clone())
    };
    let min = size("small")?;
    let style = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("background", text("$window")),
        ("color", text("$label")),
        ("minWidth", min.at("width").clone()),
        ("minHeight", min.at("height").clone()),
    ]);
    let when = list([
        condition(
            &["has:wide"],
            F::object([("width", size("wide")?.at("width").clone())]),
        ),
        condition(
            &["has:wide", "has:page"],
            F::object([("width", size("page")?.at("width").clone())]),
        ),
        condition(
            &["has:high", "has:form"],
            F::object([("height", size("form")?.at("height").clone())]),
        ),
        condition(
            &["has:high", "has:page"],
            F::object([
                ("alignSelf", text("stretch")),
                ("marginTop", number(20.)),
                ("marginBottom", number(20.)),
            ]),
        ),
    ]);
    let back = F::object([
        ("position", text("absolute")),
        ("inset", number(0.)),
        ("direction", text("column")),
    ]);
    let backdrop = F::object([
        ("name", text("backdrop")),
        ("style", back),
        ("slot", text("background")),
        ("stretch", F::Bool(true)),
    ]);
    let center = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("grow", number(1.)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
    ]);
    let stretch = list([
        condition(&["has:wide"], F::object([("alignItems", text("stretch"))])),
        condition(
            &["has:high"],
            F::object([("justifyContent", text("start"))]),
        ),
    ]);
    let content = F::object([
        ("name", text("content")),
        ("style", center),
        ("when", stretch),
        ("slot", text("content")),
    ]);
    let root = F::object([
        ("name", text("sheet")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", list([backdrop, content])),
    ]);
    let open = list([F::object([(
        "what",
        text(
            "The round corners, the shadow and the place of a sheet, which the window server gives it",
        ),
    )])]);
    Ok(F::object([
        ("source", text("sheet")),
        ("open", open),
        ("root", root),
    ]))
}
