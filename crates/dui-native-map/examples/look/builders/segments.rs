//! UIKit's selected capsule is measured along an inset row of pixels.
use super::*;

const ID: &str = "segmented-control";
const PICTURES: &str = "slot:segment-background|segment-background-selected";

struct Selection {
    height: f64,
    inset: f64,
    radius: f64,
    start: f64,
}
fn selection(case: &F) -> Read<Selection> {
    let height = value(frame(case), "height")?;
    let run = probe(case, ID, "selected")?;
    let inset = round(value(run, "y")?);
    let radius = (height - 2. * inset) / 2.;
    // Only the probe's own coordinates are rounded. Its nested sample point is exact.
    let depth = value(run.at("at"), "y")? - inset;
    let cut = radius - (radius * radius - (radius - depth).powi(2)).sqrt();
    Ok(Selection {
        height,
        inset,
        radius,
        start: round(value(run, "x")?) - cut,
    })
}

fn picture(name: &str, slot: &str, test: &str) -> F {
    F::object([
        ("name", text(name)),
        ("only", words(&[&format!("slot:{slot}"), test])),
        ("slot", text(slot)),
        (
            "style",
            F::object([
                ("width", text("100%")),
                ("height", text("100%")),
                ("alignItems", text("stretch")),
            ]),
        ),
    ])
}

fn parts(inset: f64) -> F {
    let by_content = condition(
        &["has:by-content"],
        F::object([("flexBasis", text("auto"))]),
    );
    let mut base = F::object([
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("flexBasis", number(0.)),
        ("minWidth", number(0.)),
    ]);
    let mut plain = base.clone();
    plain.put("direction", text("column"));
    plain.put("padding", number(inset));
    let segment = F::object([
        ("name", text("segment")),
        ("only", words(&[&format!("!{PICTURES}")])),
        ("style", plain),
        ("when", list([by_content.clone()])),
        ("repeat", text("slot:content")),
        ("slot", text("item")),
    ]);
    base.put("direction", text("overlay"));
    base.put("alignItems", text("center"));
    base.put("justifyContent", text("center"));
    let chosen = condition(
        &["item:selected"],
        F::object([("color", text("$systemBackground"))]),
    );
    let pictures = list([
        picture(
            "picture",
            "segment-background",
            "!item:selected or !slot:segment-background-selected",
        ),
        picture(
            "picture-chosen",
            "segment-background-selected",
            "item:selected",
        ),
        F::object([
            ("name", text("segment")),
            ("slot", text("item")),
            (
                "style",
                F::object([("position", text("relative")), ("padding", number(inset))]),
            ),
        ]),
    ]);
    list([
        segment,
        F::object([
            ("name", text("pictured")),
            ("only", words(&[PICTURES])),
            ("style", base),
            ("when", list([by_content, chosen])),
            ("repeat", text("slot:content")),
            ("parts", pictures),
        ]),
    ])
}

pub(super) fn track(f: &impl Measurements) -> Read<F> {
    let case = f.case(
        ID,
        &[
            "geometry/frame",
            "scenes/light/measured/selected",
            "scenes/light/measured/trackColor",
        ],
    )?;
    let Selection { height, inset, .. } = selection(&case)?;
    let disabled = f.case(
        "segmented-control-disabled",
        &["scenes/light/measured/trackColor"],
    )?;
    let rgb = |s: &str| {
        let [r, g, b, _] = channels(s);
        [r, g, b].map(f64::from)
    };
    let track = |c: &F| {
        c.at("scenes")
            .at("light")
            .at("measured")
            .string("trackColor")
            .map(rgb)
            .ok_or("Cannot read properties of undefined (reading 'slice')")
    };
    let background = f.color("segmentedTrack", ID, "trackColor")?;
    let opacity = crate::marks::opacity(
        track(&case)?,
        track(&disabled)?,
        rgb(&f.system_background()?),
    );
    let style = F::object([
        ("height", number(height)),
        ("borderRadius", number(height / 2.)),
        ("background", text(&background)),
        ("color", text("$label")),
    ]);
    let when = list([
        condition(&["disabled"], F::object([("opacity", number(opacity))])),
        condition(
            &["has:divider"],
            F::object([("gap", F::object([("times", text("divider"))]))]),
        ),
        condition(
            &[PICTURES],
            F::object([
                ("height", text("auto")),
                ("borderRadius", number(0.)),
                ("background", text("#00000000")),
            ]),
        ),
    ]);
    let open = list([
        F::object([("what", text("The selected capsule's shadow"))]),
        F::object([
            ("if", words(&["has:divider"])),
            (
                "what",
                text(
                    "The track between two segments, which UIKit leaves out around a divider: the pieces of the track are drawn as one",
                ),
            ),
        ]),
    ]);
    Ok(F::object([
        ("source", text("segmented")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("track")),
                ("source", text("measured")),
                ("style", style),
                ("when", when),
                ("parts", parts(inset)),
            ]),
        ),
    ]))
}

pub(super) fn segment(f: &impl Measurements) -> Read<F> {
    let case = f.case(
        ID,
        &[
            "geometry/frame",
            "scenes/light/measured/selected",
            "scenes/light/measured/selectedWeight",
            "parts/labels",
        ],
    )?;
    let Selection {
        radius,
        start,
        inset,
        ..
    } = selection(&case)?;
    let sizes = case
        .at("parts")
        .at("labels")
        .items()
        .iter()
        .map(|item| value(item.at("font"), "pointSize"))
        .collect::<Read<Vec<_>>>()?;
    if sizes.is_empty() || sizes.windows(2).any(|pair| pair[0] != pair[1]) {
        return Err(format!(
            "the segment labels differ in size: {}",
            sizes
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    if (start - inset).abs() > 0.5 {
        return Err(format!(
            "the selected capsule starts at {start}, not at the track's inset"
        ));
    }
    let style = F::object([
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("width", text("fill")),
        ("height", text("fill")),
        ("borderRadius", number(radius)),
        ("fontSize", number(sizes[0])),
    ]);
    let mut selected = F::object([(
        "background",
        text(&f.color_field("segmentSelected", ID, "selected", "color")?),
    )]);
    if let Some(name) = probe(&case, ID, "selectedWeight")?.string("weight")
        && let Ok(w) = weight(name)
    {
        selected.put("fontWeight", w)
    }
    let id = "segmented-control.part-disabled";
    let off = f.labeled_case(id, &[], &["Two"])?;
    let two = off
        .at("parts")
        .at("labels")
        .items()
        .iter()
        .find(|item| item.string("text") == Some("Two"))
        .ok_or_else(|| format!("{id} has no label Two"))?;
    let when = list([
        condition(&["selected", "!has:off"], selected),
        condition(
            &["has:off"],
            F::object([("color", text(&f.ink("segmentOff", two.at("color"))?))]),
        ),
    ]);
    let parts = list([
        F::object([("name", text("icon")), ("slot", text("icon"))]),
        label("label", F::object([])),
        label("content", F::object([])),
    ]);
    let open = list([F::object([
        ("if", words(&["slot:icon"])),
        (
            "what",
            text("The space between an image and the label, which the UIKit host has not measured"),
        ),
    ])]);
    Ok(F::object([
        ("source", text("segmented")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("segment")),
                ("source", text("measured")),
                ("style", style),
                ("when", when),
                ("parts", parts),
            ]),
        ),
    ]))
}
