use super::*;
use crate::over;
fn position(row: &Row<'_>, style: &mut F, full: bool) -> Read<()> {
    let font = row.data.at("font");
    let line = (value(font, "ascender")? - value(font, "descender")?).ceil();
    let top = round(value(row.bounds(), "y")? + (value(row.bounds(), "height")? - line) / 2.);
    style.put("paddingTop", number(top));
    if full {
        style.put("lineHeight", number(line));
        style.put("fontSize", font.at("pointSize").clone());
    }
    Ok(())
}

fn seen(f: &impl Measurements, case: &F, step: i32, base: &str) -> Read<F> {
    let under = channels(base);
    let ink = over(channels(&f.ink_of_mac()?), under);
    let probe = probe(case, BAND, &format!("row.{step}"))?;
    let color = channels(probe.string("color").ok_or("missing row color")?);
    let mut index = 0;
    for i in 1..3 {
        if ink[i].abs_diff(under[i]) > ink[index].abs_diff(under[index]) {
            index = i
        }
    }
    let diff = |v: [u8; 4]| f64::from(v[index]) - f64::from(under[index]);
    Ok(number(round(diff(color) / diff(ink))))
}

fn row(f: &impl Measurements, case: &F, band: &F) -> Read<F> {
    let all = wheels(case)?;
    let first = all.first().ok_or("missing picker wheel")?;
    let rolling = first.rolling.first().ok_or("missing rolling row")?;
    let chosen = first.selected.first().ok_or("missing chosen row")?;
    let own = f.case("picker-wheel", &["geometry/frame", "parts/wheels"])?;
    let separate = wheels(&own)?;
    let single = separate.first().ok_or("missing picker wheel")?;
    let window = f.system_background()?;
    let mut style = F::object([
        ("display", text("none")),
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("width", frame(case).at("width").clone()),
        ("height", rolling.data.at("row").at("height").clone()),
        ("alignItems", text("start")),
        ("justifyContent", text("center")),
        ("whiteSpace", text("nowrap")),
        ("color", text("$label")),
        ("paddingStart", F::object([("times", text("before"))])),
        ("paddingEnd", F::object([("times", text("after"))])),
    ]);
    position(rolling, &mut style, true)?;
    style.put("transformOriginX", number(0.));
    style.put("transformOriginY", number(0.));
    let mut when = vec![
        condition(
            &["has:before", "!has:after"],
            F::object([("justifyContent", text("start"))]),
        ),
        condition(
            &["has:after", "!has:before"],
            F::object([("justifyContent", text("end"))]),
        ),
    ];
    for step in (-SIDE..=SIDE).filter(|n| *n != 0) {
        let transform = transform(&all, step)?;
        let row = F::object([
            ("display", text("flex")),
            ("opacity", seen(f, case, step, &window)?),
            ("transform", transform),
        ]);
        when.push(condition(&[&format!("from:index={step}")], row))
    }
    let mut flat = F::object([
        ("display", text("flex")),
        (
            "opacity",
            seen(
                f,
                case,
                0,
                band.string("color").ok_or("missing band color")?,
            )?,
        ),
        ("top", number(chosen.corners[0][1])),
        ("paddingStart", F::object([("times", text("chosenBefore"))])),
        ("paddingEnd", F::object([("times", text("chosenAfter"))])),
    ]);
    position(chosen, &mut flat, true)?;
    when.push(condition(&["from:index=0"], flat));
    let digits = F::object([(
        "fontFeatures",
        F::object([
            ("kind", text("fontFeatures")),
            (
                "settings",
                list([F::object([("tag", text("tnum")), ("value", number(1.))])]),
            ),
        ]),
    )]);
    when.push(condition(&["has:equal-digits"], digits));
    for (conditions, rows) in [
        (&["!variant:column"][..], &single.rolling),
        (&["!variant:column", "from:index=0"][..], &single.selected),
    ] {
        let mut style = F::object([]);
        position(rows.first().ok_or("missing picker row")?, &mut style, false)?;
        when.push(condition(conditions, style));
    }
    Ok(F::object([
        ("name", text("row")),
        ("style", style),
        ("when", F::List(when)),
        ("repeat", text("slot:content")),
        ("slot", text("item")),
    ]))
}

pub(in super::super) fn picker(f: &impl Measurements) -> Read<F> {
    let one = f.case(
        BAND,
        &["geometry/frame", "parts/wheels", "scenes/light/measured"],
    )?;
    let width = value(frame(&one), "width")?;
    let height = frame(&one).at("height").clone();
    let band = probe(&one, BAND, "band")?;
    let time = "date-picker.wheels.time";
    if band.string("color")
        != probe(
            &f.case(time, &["scenes/light/measured/band"])?,
            time,
            "band",
        )?
        .string("color")
    {
        return Err("the band differs between wheels".to_owned());
    }
    let x = round(value(band, "x")?);
    let y = round(value(band, "y")?);
    let h = round(value(band, "height")?);
    let band_style = F::object([
        ("position", text("absolute")),
        ("left", number(x)),
        ("right", number(x)),
        ("top", number(y)),
        ("height", number(h)),
        ("borderRadius", number(h / 2.)),
        (
            "background",
            text(&f.color_field("wheelBand", BAND, "band", "color")?),
        ),
    ]);
    let rows = F::object([
        ("position", text("absolute")),
        ("top", number(0.)),
        ("left", text("50%")),
        ("marginStart", number(-width / 2.)),
        ("width", number(width)),
        ("height", height.clone()),
    ]);
    let selection = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("top", number(y)),
        ("height", number(h)),
    ]);
    let parts = list([
        F::object([
            ("name", text("band")),
            ("only", words(&["!variant:column"])),
            ("style", band_style),
        ]),
        F::object([
            ("name", text("rows")),
            ("style", rows),
            ("parts", list([row(f, &one, band)?])),
        ]),
        F::object([
            ("name", text("selection")),
            ("style", selection),
            ("slot", text("selection")),
            ("stretch", F::Bool(true)),
        ]),
    ]);
    let style = F::object([
        ("height", height),
        ("width", text("fill")),
        ("overflow", text("hidden")),
    ]);
    let defaults = F::object([
        ("index", number(0.)),
        ("before", number(0.)),
        ("after", number(0.)),
        ("chosenBefore", number(0.)),
        ("chosenAfter", number(0.)),
    ]);
    let open = list([
        F::object([(
            "what",
            text(
                "The rows fade towards both ends of the wheel without steps; each row has the ink of its middle",
            ),
        )]),
        F::object([
            ("if", words(&["!has:index"])),
            ("what", text("The selected row is not known")),
        ]),
    ]);
    Ok(F::object([
        ("source", text("picker")),
        ("defaults", defaults),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("wheel")),
                ("source", text("measured")),
                ("style", style),
                ("parts", parts),
            ]),
        ),
    ]))
}
