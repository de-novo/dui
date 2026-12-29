use super::*;
const ROOM: f64 = 16.5;
const SPLIT: &str = "!variant:unified";
fn menu(f: &impl Measurements) -> Read<F> {
    let mut arrows = Vec::new();
    for size in SIZES {
        let id = format!("split-button-{size}");
        let case = f.case(&id, &["geometry/frame", "scenes/light/measured/arrow"])?;
        if probe(&case, &id, "arrow").is_err() {
            continue;
        }
        let m = sample(f, &id, "arrow")?;
        let name = format!("combo-arrow-{}", crate::marks::size_name(size));
        let from = [value(frame(&case), "width")? - ROOM, 0.];
        let style = placed(f, &name, &m, shape(&m, "chevron", "down")?, from)?;
        arrows.push(F::object([
            ("name", text("combo-arrow")),
            ("source", text("measured")),
            ("only", words(&[&only_size(size)])),
            ("glyph", text(&name)),
            ("style", style),
            ("when", list([])),
        ]));
    }
    let style = F::object([
        ("position", text("relative")),
        ("width", number(ROOM)),
        ("alignSelf", text("stretch")),
    ]);
    Ok(F::object([
        ("name", text("menu")),
        ("only", words(&[SPLIT])),
        ("style", style),
        ("parts", F::List(arrows)),
    ]))
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    let mut outer = bezel(f, "height", true)?;
    let line = line_sizes(f)?;
    let labelled = sized(|s| {
        Ok(F::object([
            ("paddingX", number(padding(f, s)?)),
            ("minWidth", number(0.)),
        ]))
    })?;
    let alone = sized(|s| Ok(F::object([("minWidth", number(height(f, s)?))])))?;
    let plain = plain(&[&outer, &line, &labelled, &alone]);
    outer.entries.push(disabled(f)?);
    let style = overlay(
        outer.regular,
        &F::object([
            ("position", text("relative")),
            ("alignItems", text("center")),
            (
                "background",
                F::Text(f.color("segmentTrack", REGULAR, "track")?),
            ),
            ("color", ink(f, "segmentText", NONE, "ink")?),
        ]),
    );
    let center = F::object([
        ("grow", number(1.)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("gap", number(8.)),
    ]);
    let mut when = alone.entries;
    when.extend(prefixed("slot:label|content", labelled));
    when.extend(icons(f, true)?);
    let button = F::object([
        ("name", text("button")),
        ("source", text("measured")),
        ("style", overlay(center, &alone.regular)),
        ("when", F::List(when)),
        ("parts", content()),
    ]);
    let parts = list([button, divider(f, line, SPLIT, false)?, menu(f)?]);
    let root = F::object([
        ("name", text("track")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(outer.entries)),
        ("parts", parts),
    ]);
    let open = list([F::object([
        ("if", words(&[SPLIT])),
        ("what", note("The arrow")),
    ])]);
    Ok(F::object([
        ("source", text("combo-button")),
        ("plain", plain),
        ("open", open),
        ("root", root),
    ]))
}
