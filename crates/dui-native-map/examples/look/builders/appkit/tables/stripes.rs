use super::*;

fn full() -> F {
    across(F::object([("top", number(0.)), ("bottom", number(0.))]))
}
fn inset(side: f64) -> F {
    F::object([("left", number(side)), ("right", number(side))])
}
fn ends(side: f64, corner: F) -> F {
    let mut style = inset(side);
    style.put("borderRadius", corner);
    condition(&[EDGE], style)
}
fn decoration(name: &str, only: &[&str], style: F, when: F) -> F {
    F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("only", words(only)),
        ("style", style),
        ("when", when),
    ])
}
pub(super) fn behind(f: &impl Measurements, side: f64) -> Read<Vec<F>> {
    let radius = lists::corner(f)?;
    let join = sample(f, "table-chosen-two", "chosenLine")?;
    let band = decoration(
        "band",
        &["has:striped", "odd"],
        overlay(
            full(),
            &bg(&f.color("tableBand", "table-striped", "bandFill")?),
        ),
        list([ends(side, radius.clone())]),
    );
    let mut corners = inset(side);
    for key in [
        "borderTopLeftRadius",
        "borderTopRightRadius",
        "borderBottomLeftRadius",
        "borderBottomRightRadius",
    ] {
        corners.put(key, radius.clone());
    }
    let when = list([
        condition(&["focused"], bg("$selectedContent")),
        condition(
            &[SIDEBAR],
            bg(&f.color("sidebarChosen", CHOSEN, "chosenFill")?),
        ),
        condition(
            &[SIDEBAR, "focused"],
            bg(&f.color(
                "sidebarChosenFocused",
                "table.source-list-chosen-focused",
                "chosenFill",
            )?),
        ),
        condition(&[EDGE], corners),
        condition(
            &[EDGE, "previous:selected"],
            F::object([
                ("borderTopLeftRadius", number(0.)),
                ("borderTopRightRadius", number(0.)),
            ]),
        ),
        condition(
            &[EDGE, "next:selected"],
            F::object([
                ("borderBottomLeftRadius", number(0.)),
                ("borderBottomRightRadius", number(0.)),
            ]),
        ),
    ]);
    let chosen = decoration(
        "chosen",
        &["item:selected"],
        overlay(full(), &bg("$unemphasizedSelectedContent")),
        when,
    );
    let joint = |token, id| ink(f, token, id, "chosenLine").map(|v| F::object([("background", v)]));
    let style = F::object([
        ("position", text("absolute")),
        ("bottom", number(0.)),
        ("left", join.at("x").clone()),
        ("right", join.at("x").clone()),
        ("height", join.at("height").clone()),
        (
            "background",
            ink(f, "tableJoint", "table-chosen-two", "chosenLine")?,
        ),
    ]);
    let when = list([
        condition(
            &["focused"],
            joint("tableJointFocused", "table-chosen-two-focused")?,
        ),
        condition(
            &[SIDEBAR],
            joint("sidebarJoint", "table.source-list-chosen-two")?,
        ),
        condition(
            &[SIDEBAR, "focused"],
            joint(
                "sidebarJointFocused",
                "table.source-list-chosen-two-focused",
            )?,
        ),
    ]);
    let joint = decoration(
        "joint",
        &[EDGE, "item:selected", "next:selected"],
        style,
        when,
    );
    Ok(vec![band, chosen, joint])
}
pub(super) fn line(f: &impl Measurements, only: &[&str]) -> Read<F> {
    let x = value(&sample(f, "table-chosen-two", "chosenLine")?, "x")?;
    let mut flags = vec!["has:row-lines"];
    flags.extend_from_slice(only);
    let style = across(F::object([
        ("bottom", number(0.)),
        ("height", number(1.)),
        ("background", text("$tableGrid")),
    ]));
    Ok(decoration(
        "line",
        &flags,
        style,
        list([condition(&[EDGE], inset(x)), grid()]),
    ))
}

pub(super) fn rest(f: &impl Measurements, side: f64, row_height: &F) -> Read<[F; 2]> {
    let ends = list([ends(side, lists::corner(f)?)]);
    let band = |odd, content| {
        decoration(
            "band",
            &["has:striped", odd, content],
            overlay(full(), &bg("$tableBand")),
            ends.clone(),
        )
    };
    let parts = list([
        band("odd", "!odd:content"),
        band("!odd", "odd:content"),
        line(f, &[])?,
    ]);
    let when = list([condition(
        &["has:row-height"],
        F::object([("height", height())]),
    )]);
    let place = F::object([
        ("name", text("place")),
        ("repeat", number(40.)),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("height", row_height.clone()),
            ]),
        ),
        ("when", when),
        ("parts", parts),
    ]);
    let style = F::object([
        ("direction", text("column")),
        ("grow", number(1.)),
        ("flexBasis", number(0.)),
        ("minHeight", number(0.)),
        ("overflow", text("hidden")),
    ]);
    let rest = |name, tests: &[&str]| {
        F::object([
            ("name", text(name)),
            ("only", words(tests)),
            ("style", style.clone()),
            ("parts", list([place.clone()])),
        ])
    };
    Ok([
        rest("rest-striped", &["has:striped"]),
        rest("rest-row-lines", &["has:row-lines", "!has:striped", FLAT]),
    ])
}
