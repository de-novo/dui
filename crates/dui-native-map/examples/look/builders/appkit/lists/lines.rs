//! Adjacent selections replace the row separator with a joint. A labelled row
//! starts its separator after the icon column unless the app supplies an inset.
use super::*;
const ROUND: &str = "!variant:plain|bordered";
pub(in crate::builders::appkit) fn corner(f: &impl Measurements) -> Read<F> {
    let band = sample(f, "table-striped", "band")?;
    let missing = metric(&band, "width")? * metric(&band, "height")? - metric(&band, "area")?;
    Ok(number(round(
        (missing / (4. - std::f64::consts::PI)).sqrt(),
    )))
}
fn sides(layout: &Layout, f: &impl Measurements, header: bool) -> Read<Styles> {
    layout.styles(true, |p| {
        let (left, right) = p.sides(f, header)?;
        Ok(F::object([
            ("left", number(left)),
            ("right", number(right)),
        ]))
    })
}
fn labelled(layout: &Layout, f: &impl Measurements) -> Read<Vec<F>> {
    let words = sample(f, "list-icons", "words0")?;
    let case = f.case("list-icons", &["parts/cells"])?;
    let cell = case
        .at("parts")
        .at("cells")
        .items()
        .first()
        .ok_or("missing list icon cell")?;
    let start = round(metric(&words, "x")? - metric(&words, "bearing")? - value(cell, "x")?);
    Ok(layout
        .styles(true, |p| {
            Ok(F::object([("left", number(p.sides(f, false)?.0 + start))]))
        })?
        .under(&["item:has:labelled"]))
}
fn stroke(bottom: f64, height: f64, side: &F, background: F) -> F {
    let mut style = overlay(
        F::object([
            ("position", text("absolute")),
            ("bottom", number(bottom)),
            ("height", number(height)),
        ]),
        side,
    );
    style.put("background", background);
    style
}
pub(super) fn chosen(layout: &Layout, f: &impl Measurements) -> Read<[F; 2]> {
    let r = corner(f)?;
    let inset = number(metric(&sample(f, "list-one", "chosen")?, "x")?);
    let rounded = F::object([
        ("left", inset.clone()),
        ("right", inset),
        ("borderTopLeftRadius", r.clone()),
        ("borderTopRightRadius", r.clone()),
        ("borderBottomLeftRadius", r.clone()),
        ("borderBottomRightRadius", r),
    ]);
    let when = list([
        condition(&["focused"], background("$selectedContent")),
        condition(&[ROUND], rounded),
        condition(
            &[ROUND, "previous:selected"],
            F::object([
                ("borderTopLeftRadius", number(0.)),
                ("borderTopRightRadius", number(0.)),
            ]),
        ),
        condition(
            &[ROUND, "next:selected"],
            F::object([
                ("borderBottomLeftRadius", number(0.)),
                ("borderBottomRightRadius", number(0.)),
            ]),
        ),
    ]);
    let chosen = F::object([
        ("name", text("chosen")),
        ("source", text("measured")),
        ("only", words(&["item:selected"])),
        (
            "style",
            overlay(behind(), &background("$unemphasizedSelectedContent")),
        ),
        ("when", when),
    ]);
    let side = sides(layout, f, false)?;
    let joint = |token, id| f.color_field(token, id, "joint", "color");
    let style = stroke(
        0.,
        1.,
        &side.base,
        F::Text(joint("listJoint", "list-chosen")?),
    );
    let mut when = side.when;
    when.extend(labelled(layout, f)?);
    let flat = "variant:plain|bordered";
    when.extend([
        condition(
            &["focused"],
            background(&joint("listJointFocused", "list-chosen-focused")?),
        ),
        condition(
            &[flat],
            background(&joint("flatListJoint", "list.plain-chosen")?),
        ),
        condition(
            &[flat, "focused"],
            background(&joint("flatListJointFocused", "list.plain-chosen-focused")?),
        ),
    ]);
    let joint = F::object([
        ("name", text("joint")),
        ("source", text("measured")),
        (
            "only",
            words(&["item:selected", "next:selected", "!variant:sidebar"]),
        ),
        ("style", style),
        ("when", F::List(when)),
    ]);
    Ok([chosen, joint])
}

pub(super) fn line(
    layout: &Layout,
    f: &impl Measurements,
    name: &str,
    tests: &[&str],
    header: bool,
) -> Read<F> {
    let mut flags = vec!["!variant:sidebar"];
    flags.extend_from_slice(tests);
    let mut side = sides(layout, f, header)?;
    if !header {
        flags.extend([
            "!item:selected",
            "!next:selected",
            "!item:has:no-line-below",
            "!next:has:no-line-above",
            "!has:striped",
        ]);
        side.when.extend(labelled(layout, f)?);
        let from = layout.styles(true, |p| {
            Ok(F::object([(
                "left",
                F::object([
                    ("times", text("item:line-start")),
                    ("dp", number(1.)),
                    ("plus", number(p.sides(f, false)?.0)),
                ]),
            )]))
        })?;
        side.when.extend(from.under(&["item:has:line-start"]));
        side.when.push(condition(
            &["item:has:line-end"],
            F::object([
                ("right", text("auto")),
                (
                    "width",
                    F::object([("times", text("item:line-end")), ("dp", number(1.))]),
                ),
            ]),
        ));
    }
    Ok(F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(&flags)),
        ("style", stroke(0., 1., &side.base, text("$listLine"))),
        ("when", F::List(side.when)),
    ]))
}

pub(super) fn floating(layout: &Layout, f: &impl Measurements) -> Read<Vec<F>> {
    let inner = sides(layout, f, true)?;
    let full = Styles {
        base: F::object([("left", number(0.)), ("right", number(0.))]),
        when: vec![],
    };
    let mut out = Vec::new();
    for (name, probe, token, bottom, side) in [
        ("edge", "firstLineEdge", "floatingEdge", 0.5, &full),
        (
            "edge-below",
            "firstLineEdgeBelow",
            "floatingEdgeBelow",
            0.,
            &full,
        ),
        ("over", "firstLine", "floatingLine", 0.5, &inner),
        (
            "over-below",
            "firstLineBelow",
            "floatingLineBelow",
            0.,
            &inner,
        ),
    ] {
        let style = stroke(
            bottom,
            0.5,
            &side.base,
            F::Text(f.color(token, "list-sections", probe)?),
        );
        out.push(F::object([
            ("name", text(name)),
            ("source", text("measured")),
            ("only", words(&["has:first", "!variant:sidebar"])),
            ("style", style),
            ("when", F::List(side.when.clone())),
        ]));
    }
    Ok(out)
}
