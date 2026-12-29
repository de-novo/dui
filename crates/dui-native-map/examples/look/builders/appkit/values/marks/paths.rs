use super::*;
const POP: &str = "variant:pop-up";
const MEASURED: [&str; 3] = ["mini", "small", "regular"];
fn heights(f: &impl Measurements, part: &str) -> Read<Sized> {
    sized(|size| {
        let size = if MEASURED.contains(&size) {
            size
        } else {
            "regular"
        };
        let case = f.case(&format!("path-control{part}-{size}"), &["geometry/frame"])?;
        Ok(F::object([(
            "height",
            number(value(frame(&case), "height")?),
        )]))
    })
}
fn fonts(f: &impl Measurements) -> Read<Sized> {
    sized(|size| {
        let case = f.case(&format!("path-control-{size}"), &["cell/font/pointSize"])?;
        Ok(F::object([(
            "fontSize",
            number(value(case.at("cell").at("font"), "pointSize")?),
        )]))
    })
}
fn variant(test: &str, group: Sized) -> Vec<F> {
    let mut out = vec![condition(&[test], group.regular)];
    for mut entry in group.entries {
        let mut tests = vec![text(test)];
        tests.extend_from_slice(entry.at("if").items());
        entry.put("if", F::List(tests));
        out.push(entry);
    }
    out
}
fn arrows(f: &impl Measurements, color: F) -> Read<Vec<F>> {
    let mut parts = Vec::new();
    for size in MEASURED {
        let id = format!("path-control.pop-up-{size}");
        let only = if size == "regular" {
            "!size:mini|small|large|extra-large".into()
        } else {
            format!("size:{size}")
        };
        for direction in ["up", "down"] {
            let arrow = sample(f, &id, &format!("{direction}Arrow"))?;
            let reach = arrow.at("reach");
            let glyph = format!("path-{direction}-{size}");
            let shape = shape(&overlay(arrow.clone(), reach), "chevron", direction)?;
            let mut style = placed(f, &glyph, reach, shape, [0.; 2])?;
            let case = f.case(&id, &["geometry/frame"])?;
            let right =
                value(frame(&case), "width")? - value(&style, "left")? - value(&style, "width")?;
            style.assign("left", None);
            style.put("right", number(right));
            style.put("color", color.clone());
            parts.push(F::object([
                ("name", text(&format!("{direction}-arrow"))),
                ("source", text("measured")),
                ("only", words(&[POP, &only])),
                ("glyph", text(&glyph)),
                ("style", style),
            ]));
        }
    }
    Ok(parts)
}
pub(super) fn control(f: &impl Measurements) -> Read<F> {
    let standard = heights(f, "")?;
    let popup = heights(f, ".pop-up")?;
    let empty = heights(f, "-empty")?;
    let mark = sample(f, "path-control-regular", "chevron")?;
    f.unique_glyph("path-step", shape(&mark, "chevron", "right")?)?;
    let plain = plain(&[&standard]);
    let mut style = overlay(
        F::object([
            ("position", text("relative")),
            ("width", text("fill")),
            ("alignItems", text("center")),
        ]),
        &standard.regular,
    );
    style.put(
        "color",
        ink(f, "pathStep", "path-control-texts-regular", "ink")?,
    );
    let mut when = standard.entries;
    when.extend(variant("slot:placeholder", empty));
    when.extend(variant(POP, popup));
    when.push(condition(
        &[POP],
        F::object([(
            "color",
            ink(f, "pathChosen", "path-control.pop-up-text-regular", "ink")?,
        )]),
    ));
    let mark_style = F::object([
        ("position", text("absolute")),
        ("right", number(1.)),
        ("top", text("50%")),
        (
            "marginTop",
            number(round(0.5 - value(&mark, "height")? / 2.)),
        ),
        ("width", mark.at("width").clone()),
        ("height", mark.at("height").clone()),
        (
            "color",
            ink(f, "pathMark", "path-control-regular", "chevron")?,
        ),
    ]);
    let mark = F::object([
        ("name", text("mark")),
        ("source", text("measured")),
        ("only", words(&["!last"])),
        ("glyph", text("path-step")),
        ("style", mark_style),
    ]);
    let item = F::object([("name", text("item")), ("slot", text("item"))]);
    let step = F::object([
        ("name", text("step")),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("alignItems", text("center")),
                ("height", text("fill")),
            ]),
        ),
        (
            "when",
            list([condition(
                &[POP, "!last"],
                F::object([("display", text("none"))]),
            )]),
        ),
        ("parts", list([item, mark])),
    ]);
    let placeholder = F::object([
        ("name", text("placeholder")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("whiteSpace", text("nowrap")),
                ("marginStart", number(8.)),
                (
                    "color",
                    ink(f, "pathPlaceholder", "path-control-empty-regular", "ink")?,
                ),
            ]),
        ),
        ("when", F::List(fonts(f)?.entries)),
        ("slot", text("placeholder")),
    ]);
    let mut parts = vec![step, placeholder];
    parts.extend(arrows(
        f,
        ink(f, "pathArrows", "path-control.pop-up-regular", "arrows")?,
    )?);
    let root = F::object([
        ("name", text("path")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", F::List(parts)),
    ]);
    let open = list([
        F::object([("what", note("The mark between two steps"))]),
        F::object([
            ("if", words(&["!variant:pop-up"])),
            (
                "what",
                text("AppKit shortens and hides the titles when the steps do not fit the width"),
            ),
        ]),
    ]);
    Ok(F::object([
        ("source", text("path")),
        ("hands", words(&["size", "variant"])),
        ("plain", plain),
        ("open", open),
        ("root", root),
    ]))
}
pub(super) fn item(f: &impl Measurements) -> Read<F> {
    let fonts = fonts(f)?;
    let picture = |suffix: &str| sample(f, &format!("path-control{suffix}"), "picture");
    let pictures = sized(|size| {
        Ok(F::object([(
            "square",
            picture(&format!("-{size}"))?.at("width").clone(),
        )]))
    })?;
    let plain = plain(&[&fonts, &pictures]);
    let style = overlay(
        F::object([
            ("alignItems", text("center")),
            ("gap", number(4.)),
            ("paddingStart", number(4.)),
            ("paddingEnd", number(11.)),
        ]),
        &fonts.regular,
    );
    let mut when = fonts.entries;
    for (test, suffix, pad) in [("slot:icon", "-regular", 9.), (POP, ".pop-up-regular", 0.)] {
        when.push(condition(
            &[test],
            F::object([
                ("paddingStart", picture(suffix)?.at("x").clone()),
                ("paddingEnd", number(pad)),
            ]),
        ));
    }
    let icon = F::object([
        ("name", text("icon")),
        ("source", text("measured")),
        ("style", pictures.regular),
        ("when", F::List(pictures.entries)),
        ("slot", text("icon")),
    ]);
    let parts = list([
        icon,
        label("label", F::object([])),
        label("content", F::object([])),
    ]);
    let root = F::object([
        ("name", text("step")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("source", text("path")),
        ("plain", plain),
        ("root", root),
    ]))
}
