//! Segmented controls, split buttons and tab views share the same bezel,
//! divider and label measurements for the five AppKit sizes.
use super::*;
use marks::{ink, note, placed, sample, shape};
mod page;
mod split;
mod tabs;
const REGULAR: &str = "segmented-control-regular";
const NONE: &str = "segmented-control-none-regular";
const OFF: &str = "segmented-control-regular-disabled";

pub(in crate::builders::appkit) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "segment" => segment(f),
        "segmented-control" => track(f),
        "split-button" => split::build(f),
        "page" => page::build(f),
        "tab-bar" => tabs::bar(f),
        "tab-bar-item" => tabs::item(f),
        _ => Err(format!("unknown segment {kind}")),
    }
}
fn geometry(f: &impl Measurements, id: &str) -> Read<F> {
    Ok(frame(&f.case(id, &["geometry/frame"])?).clone())
}
fn height(f: &impl Measurements, size: &str) -> Read<f64> {
    value(
        &geometry(f, &format!("segmented-control-{size}"))?,
        "height",
    )
}
fn bezel(f: &impl Measurements, key: &str, font: bool) -> Read<Sized> {
    sized(|size| {
        let h = height(f, size)?;
        let r = shape_radius(f, &format!("segmented-control-none-{size}"))?.min(h / 2.);
        let mut style = F::object([(key, number(h)), ("borderRadius", number(r))]);
        if font {
            let case = f.case(&format!("segmented-control-{size}"), &["cell/font"])?;
            style.put(
                "fontSize",
                case.at("cell").at("font").at("pointSize").clone(),
            );
        }
        Ok(style)
    })
}
fn ends(f: &impl Measurements) -> Read<Vec<F>> {
    let sizes = sized(|size| {
        let frame = geometry(f, &format!("segmented-control-capsule-{size}"))?;
        Ok(F::object([(
            "borderRadius",
            number(value(&frame, "height")? / 2.),
        )]))
    })?;
    Ok(prefixed("has:capsule", sizes))
}
fn padding(f: &impl Measurements, size: &str) -> Read<f64> {
    Ok(value(
        &sample(f, &format!("segmented-control-{size}"), "chosenInk")?,
        "x",
    )?
    .floor())
}
fn picture(f: &impl Measurements, size: &str) -> Read<F> {
    sample(f, &format!("segmented-control-picture-{size}"), "picture")
}
fn icons(f: &impl Measurements, split: bool) -> Read<Vec<F>> {
    let mut out = Vec::new();
    for size in SIZES {
        let mut flags = vec![text("slot:icon"), text("slot:label")];
        if split || size != "regular" {
            flags.push(F::Text(only_size(size)));
        }
        let style = F::object([("paddingStart", picture(f, size)?.at("x").clone())]);
        out.push(F::object([("if", F::List(flags)), ("style", style)]));
    }
    out.sort_by_key(|e| e.at("if").items().len());
    Ok(out)
}
fn content() -> F {
    list([
        F::object([("name", text("icon")), ("slot", text("icon"))]),
        label("label", F::object([])),
        label("content", F::object([])),
    ])
}
fn disabled(f: &impl Measurements) -> Read<F> {
    Ok(condition(
        &["disabled"],
        F::object([("color", ink(f, "segmentTextDisabled", OFF, "ink")?)]),
    ))
}
fn line_sizes(f: &impl Measurements) -> Read<Sized> {
    sized(|size| {
        let line = sample(f, &format!("segmented-control-none-{size}"), "line")?;
        Ok(F::object([("height", line.at("height").clone())]))
    })
}
fn hidden() -> [F; 2] {
    ["item:selected", "previous:selected"]
        .map(|test| condition(&[test], F::object([("background", text("#00000000"))])))
}
fn divider(f: &impl Measurements, mut line: Sized, only: &str, hide: bool) -> Read<F> {
    let mut style = overlay(F::object([("width", number(1.))]), &line.regular);
    style.put("background", ink(f, "segmentLine", NONE, "line")?);
    if hide {
        line.entries.extend(hidden());
    }
    Ok(F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("only", words(&[only])),
        ("style", style),
        ("when", F::List(line.entries)),
    ]))
}
fn track(f: &impl Measurements) -> Read<F> {
    let mut outer = bezel(f, "height", false)?;
    let line = line_sizes(f)?;
    let plain = plain(&[&outer, &line]);
    outer.regular.put("alignItems", text("stretch"));
    outer.regular.put(
        "background",
        F::Text(f.color("segmentTrack", REGULAR, "track")?),
    );
    outer.entries.extend(ends(f)?);
    let tracks = F::object([
        ("kind", text("tracks")),
        ("tracks", list([F::object([("fr", number(1.))])])),
    ]);
    outer.entries.push(condition(
        &["has:equal"],
        F::object([
            ("display", text("grid")),
            ("gridAutoFlow", text("column")),
            ("gridAutoColumns", tracks),
        ]),
    ));
    let line = divider(f, line, "!first", true)?;
    let flow = F::object([
        ("grow", number(1.)),
        ("direction", text("column")),
        ("alignSelf", text("stretch")),
    ]);
    let segment = F::object([
        ("name", text("segment")),
        ("style", flow),
        ("slot", text("item")),
        ("stretch", F::Bool(true)),
    ]);
    let place = F::object([
        ("name", text("place")),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([("grow", number(1.)), ("alignItems", text("center"))]),
        ),
        ("parts", list([line, segment])),
    ]);
    let root = F::object([
        ("name", text("track")),
        ("source", text("measured")),
        ("style", outer.regular),
        ("when", F::List(outer.entries)),
        ("parts", list([place])),
    ]);
    Ok(F::object([
        ("source", text("segmented")),
        (
            "hands",
            words(&["size", "disabled", "inactive", "number:capsule"]),
        ),
        ("plain", plain),
        ("root", root),
    ]))
}
fn segment(f: &impl Measurements) -> Read<F> {
    let outer = bezel(f, "minWidth", true)?;
    let labelled = sized(|s| Ok(F::object([("paddingX", number(padding(f, s)?))])))?;
    let plain = plain(&[&outer, &labelled]);
    let pic = picture(f, "regular")?;
    let gap = value(&geometry(f, "segmented-control-picture-regular")?, "width")?
        - value(&geometry(f, REGULAR)?, "width")?
        - value(&pic, "width")?
        + padding(f, "regular")?
        - value(&pic, "x")?;
    let base = F::object([
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("grow", number(1.)),
        ("gap", number(round(gap))),
        ("textWidthRounding", text("device-pixel")),
    ]);
    let mut style = overlay(base, &outer.regular);
    style.put("color", ink(f, "segmentText", NONE, "ink")?);
    let mut when = outer.entries;
    when.extend(ends(f)?);
    when.extend(prefixed("slot:label", labelled));
    when.extend(icons(f, false)?);
    when.push(disabled(f)?);
    for (flags, id, suffix) in [
        (&["selected"][..], REGULAR, ""),
        (&["selected", "disabled"][..], OFF, "Disabled"),
    ] {
        let fill = f.color(&format!("segmentFill{suffix}"), id, "chosen")?;
        let ink = ink(f, &format!("segmentOnFill{suffix}"), id, "chosenInk")?;
        when.push(condition(
            flags,
            F::object([("background", F::Text(fill)), ("color", ink)]),
        ));
    }
    let root = F::object([
        ("name", text("segment")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", content()),
    ]);
    Ok(F::object([
        ("source", text("segmented")),
        ("plain", plain),
        ("root", root),
    ]))
}
