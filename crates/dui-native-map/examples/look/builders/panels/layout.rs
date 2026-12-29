//! Row layout comes from the gaps between ink runs and the content space
//! left after the form's list margins. A taller control overlaps those margins.
use super::*;
const FORM: &str = "list.inset-grouped.form";
const IN_ROW: &str = "has:inRow";
const ICON: f64 = 24.;
const GAP: f64 = 16.;
pub(crate) const ICON_ROOM: f64 = ICON + GAP;
fn space(f: &impl Measurements, id: &str) -> Read<F> {
    let segments = sample(f, id, "segments")?;
    let [first, second, ..] = segments.items() else {
        return Err("Cannot read properties of undefined (reading '0')".into());
    };
    let at = |item: &F, index: usize| {
        item.items()
            .get(index)
            .and_then(F::number)
            .unwrap_or(f64::NAN)
    };
    Ok(number(at(second, 0) - at(first, 0) - at(first, 1)))
}
fn room(f: &impl Measurements, index: usize) -> Read<f64> {
    let row = f.case("list-row", &["parts/margins"])?;
    let margins = row.at("parts").at("margins");
    let form = f.case(FORM, &["parts/places/rows"])?;
    let place = form
        .at("parts")
        .at("places")
        .at("rows")
        .items()
        .get(index)
        .ok_or("Cannot read properties of undefined (reading 'height')")?;
    Ok(round(
        value(place, "height")? - value(margins, "top")? - value(margins, "bottom")?,
    ))
}
pub(crate) fn overlap(f: &impl Measurements, index: usize, height: f64) -> Read<F> {
    let room = room(f, index)?;
    Ok(if room < height {
        F::object([("marginY", number(round((room - height) / 2.)))])
    } else {
        F::object([])
    })
}
fn shade(color: &str) -> F {
    F::object([("color", text(color))])
}
fn missing(what: &str) -> F {
    gap(
        &[],
        &format!("{what}, which the UIKit host has not measured"),
    )
}
pub(super) fn labeled(f: &impl Measurements, icon: bool) -> Read<F> {
    let mut out = F::object([("source", text(if icon { "iconLabel" } else { "labeled" }))]);
    let mut root = F::object([("name", text("row")), ("source", text("measured"))]);
    let mut style = F::object([
        ("alignItems", text("center")),
        (
            "gap",
            space(f, if icon { "icon-label" } else { "labeled-value" })?,
        ),
    ]);
    if !icon {
        style.put("width", text("fill"));
    }
    style.put("color", text("$label"));
    root.put("style", style);
    if icon {
        out.put(
            "open",
            list([missing("The box a system image gets as the icon")]),
        );
        root.put(
            "when",
            list([condition(
                &[IN_ROW, "slot:icon"],
                F::object([("gap", number(GAP))]),
            )]),
        );
        let in_row = F::object([
            ("width", number(ICON)),
            ("shrink", number(0.)),
            ("justifyContent", text("center")),
            ("color", text("$tint")),
        ]);
        let icon = F::object([
            ("name", text("icon")),
            (
                "when",
                list([
                    condition(&[IN_ROW], in_row),
                    condition(&[IN_ROW, "has:monochrome"], shade("$secondaryLabel")),
                ]),
            ),
            ("slot", text("icon")),
        ]);
        root.put(
            "parts",
            list([
                icon,
                label("label", F::object([])),
                label("content", F::object([])),
            ]),
        );
    } else {
        root.put(
            "parts",
            list([
                label("label", F::object([("grow", number(1.))])),
                label("content", shade("$secondaryLabel")),
            ]),
        );
    }
    out.put("root", root);
    Ok(out)
}
pub(super) fn group(f: &impl Measurements) -> Read<F> {
    let glass = pad::shared(f)?;
    let center = F::object([("alignItems", text("center"))]);
    let rule = |name: &str, width: F| condition(&[name], F::object([("gap", width)]));
    let content = F::object([
        ("name", text("content")),
        ("style", center.clone()),
        (
            "when",
            list([
                rule("variant:bar", glass.at("space").clone()),
                rule("variant:apart", space(f, "button-group.apart.blocks")?),
            ]),
        ),
        ("slot", text("content")),
    ]);
    let root = F::object([
        ("name", text("row")),
        ("style", center),
        (
            "when",
            list([condition(&["variant:bar"], glass.at("surface").clone())]),
        ),
        ("parts", list([content])),
    ]);
    Ok(F::object([
        ("source", text("group")),
        ("hands", words(&["number:navigation"])),
        ("root", root),
    ]))
}
pub(super) fn picker(f: &impl Measurements) -> Read<F> {
    let id = "drop-down-list";
    let form = f.case(FORM, &["parts/labels", "parts/pictures"])?;
    let first = |key: &str| {
        form.at("parts")
            .at(key)
            .items()
            .first()
            .ok_or("Cannot read properties of undefined (reading 'width')")
    };
    let case = f.case(id, &["geometry/frame"])?;
    let width = value(frame(&case), "width")?;
    let height = value(frame(&case), "height")?;
    let up = sample(f, id, "up")?;
    let down = sample(f, id, "down")?;
    let words = sample(f, id, "words.text")?;
    let picture = first("pictures")?;
    let w = value(picture, "width")?;
    let h = value(picture, "height")?;
    let x = n(&up, "x")? + (n(&up, "width")? - w) / 2.;
    let y = (height - h) / 2.;
    let mut arrows = Vec::new();
    for (dir, m) in [("up", up), ("down", down)] {
        arrows.push(placed(
            f,
            &format!("picker-{dir}"),
            &m,
            directed_shape(&m, "chevron", dir)?,
            x,
            y,
        )?);
    }
    let title = first("labels")?.at("frame");
    let style = F::object([
        ("alignItems", text("center")),
        ("height", number(height)),
        (
            "paddingStart",
            number(round(n(&words, "x")? - n(&words, "bearing")?)),
        ),
        ("paddingEnd", number(round(width - x - w))),
        (
            "gap",
            number(round(
                value(picture, "x")? - value(title, "x")? - value(title, "width")?,
            )),
        ),
        (
            "color",
            text(&f.mark_color("pickerText", id, "words.text", None)?),
        ),
    ]);
    let row = F::object([
        ("width", text("fill")),
        ("height", number(room(f, 3)?)),
        ("paddingStart", number(0.)),
        ("paddingEnd", number(0.)),
        ("color", text("$secondaryLabel")),
    ]);
    let mut title = label(
        "label",
        F::object([("grow", number(1.)), ("color", text("$label"))]),
    );
    title.put("only", super::words(&[IN_ROW]));
    let mut hidden = label("no-label", F::object([("display", text("none"))]));
    hidden.put("slot", text("label"));
    hidden.put("only", super::words(&["!has:inRow"]));
    let glyphs = F::object([
        ("name", text("arrows")),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("width", number(w)),
                ("height", number(h)),
            ]),
        ),
        ("parts", F::List(arrows)),
    ]);
    let root = F::object([
        ("name", text("button")),
        ("source", text("measured")),
        ("style", style),
        (
            "when",
            list([
                condition(&[IN_ROW], row),
                condition(&["disabled"], shade("$tertiaryLabel")),
            ]),
        ),
        (
            "parts",
            list([
                title,
                hidden,
                label("text", F::object([])),
                label("content", F::object([])),
                glyphs,
            ]),
        ),
    ]);
    Ok(F::object([
        ("source", text("picker")),
        (
            "open",
            list([
                gap(
                    &[],
                    "The arrows are our own drawing from plain geometry at the measured box and stroke",
                ),
                missing("The height at other text sizes"),
            ]),
        ),
        ("root", root),
    ]))
}
pub(super) fn stepper(f: &impl Measurements) -> Read<F> {
    let id = "stepper";
    let case = f.case(
        id,
        &[
            "geometry/frame",
            "scenes/light/measured/fill",
            "scenes/dark/measured/fill",
        ],
    )?;
    let height = value(frame(&case), "height")?;
    let fill = F::object(["light", "dark"].map(|scheme| {
        (
            scheme,
            case.at("scenes")
                .at(scheme)
                .at("measured")
                .at("fill")
                .clone(),
        )
    }));
    let divider = sample(f, id, "divider")?;
    let ink = |token: &str, probe: &str| f.mark_color(token, id, probe, Some(&fill));
    let symbol = ink("stepperSymbol", "plus")?;
    let opacity = crate::marks::opacity([0.; 3], seen(&case, "light", "fill")?, [255.; 3]);
    let style = F::object([
        ("position", text("relative")),
        ("width", frame(&case).at("width").clone()),
        ("height", number(height)),
        ("shrink", number(0.)),
        ("borderRadius", number(height / 2.)),
        ("background", text(&format!("$label/{opacity}"))),
    ]);
    let over = overlap(f, 4, height)?;
    let position = |m: &F| -> Read<F> {
        Ok(F::object([
            ("position", text("absolute")),
            ("left", number(n(m, "x")?)),
            ("top", number(n(m, "y")?)),
            ("width", number(n(m, "width")?)),
            ("height", number(n(m, "height")?)),
        ]))
    };
    let mark = |key: &str| -> Read<F> {
        let m = sample(f, id, key)?;
        let glyph = format!("stepper-{key}");
        f.unique_glyph(&glyph, shape(&m, key)?)?;
        let mut style = position(&m)?;
        style.put("color", text(&symbol));
        Ok(F::object([
            ("name", text(key)),
            ("glyph", text(&glyph)),
            ("style", style),
        ]))
    };
    let mut minus = mark("minus")?;
    minus.put(
        "when",
        list([condition(
            &["!above:0"],
            shade(&ink("stepperSymbolDimmed", "minus")?),
        )]),
    );
    let mut line = position(&divider)?;
    line.put("background", text(&ink("stepperDivider", "divider")?));
    let line = F::object([("name", text("divider")), ("style", line)]);
    let bezel = F::object([
        ("name", text("bezel")),
        ("style", style),
        ("when", list([condition(&[IN_ROW], over)])),
        ("parts", list([minus, line, mark("plus")?])),
    ]);
    let title = label(
        "label",
        F::object([
            ("grow", number(1.)),
            ("shrink", number(1.)),
            ("minWidth", number(0.)),
        ]),
    );
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        (
            "style",
            F::object([("alignItems", text("center")), ("color", text("$label"))]),
        ),
        (
            "when",
            list([condition(
                &["slot:label"],
                F::object([("width", text("fill"))]),
            )]),
        ),
        ("parts", list([title, bezel])),
    ]);
    Ok(F::object([
        ("source", text("stepper")),
        ("defaults", F::object([("value", number(0.))])),
        (
            "open",
            list([
                gap(
                    &[],
                    "The minus and plus are our own drawing from plain geometry at the measured box and stroke; the symbols UIKit draws have their own ends",
                ),
                missing("The plus at the maximum"),
            ]),
        ),
        ("root", root),
    ]))
}
