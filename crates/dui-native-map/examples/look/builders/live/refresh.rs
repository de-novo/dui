use super::*;

fn ticks(ring: &F, reach: f64) -> Read<F> {
    let bar = ring.at("bar");
    let left = round(reach + value(bar, "x")? - value(ring, "square")? / 2.);
    let first = value(ring, "first")?;
    let step = value(ring, "step")?;
    let turn = value(ring, "turn")?;
    let count = value(ring, "count")?;
    if count > u32::MAX as f64 {
        return Err("Invalid array length".into());
    }
    let mut parts = Vec::new();
    for index in 0..count as u32 {
        let at = f64::from(index);
        let opacity = first + at * step;
        // Filter before rounding and retain the angle of the original bar.
        if opacity <= 0. {
            continue;
        }
        let fade = round(opacity);
        let style = F::object([
            ("position", text("absolute")),
            ("left", number(left)),
            ("top", number(0.)),
            ("width", bar.at("width").clone()),
            ("height", bar.at("height").clone()),
            ("borderRadius", ring.at("cornerRadius").clone()),
            ("background", text(&format!("$loadingBar/{fade}"))),
            ("transformOriginX", text("50%")),
            ("transformOriginY", number(reach)),
            ("transform", F::object([("rotate", number(at * turn))])),
        ]);
        let dark = background(&format!("$loadingTint/{fade}"));
        parts.push(F::object([
            ("name", text("bar")),
            ("style", style),
            ("when", list([condition(&["scheme:dark"], dark)])),
        ]));
    }
    Ok(F::List(parts))
}

pub(in super::super) fn loading(f: &impl Measurements) -> Read<F> {
    let plain = f.case(
        "refresh-indicator-indeterminate",
        &["geometry/frame", "parts/ring"],
    )?;
    let titled = f.case(
        "refresh-indicator.titled-indeterminate",
        &["geometry/frame", "parts/ring", "parts/labels"],
    )?;
    let ring = plain.at("parts").at("ring");
    let reach = value(ring, "square")? / 2. - value(ring.at("bar"), "y")?;
    let mut color = ring.at("color").clone();
    color.put("source", text("measured"));
    f.add("loadingBar", color.clone())?;
    color.put("author", text("accentColor"));
    f.add("loadingTint", color)?;
    let top = |case: &F| -> Read<f64> {
        Ok(round(
            value(case.at("parts").at("ring").at("middle"), "y")? - reach,
        ))
    };
    let room = |case: &F| -> Read<F> {
        Ok(F::object([
            ("height", frame(case).at("height").clone()),
            ("paddingTop", number(top(case)?)),
        ]))
    };
    let when = list([
        condition(&["indeterminate"], room(&plain)?),
        condition(&["indeterminate", "slot:content"], room(&titled)?),
    ]);
    let only = words(&["indeterminate"]);
    let wheel = F::object([
        ("name", text("ring")),
        ("only", only.clone()),
        (
            "style",
            F::object([
                ("position", text("relative")),
                ("shrink", number(0.)),
                ("square", number(2. * reach)),
            ]),
        ),
        ("parts", ticks(ring, reach)?),
    ]);
    let label = titled
        .at("parts")
        .at("labels")
        .items()
        .first()
        .ok_or("Cannot read properties of undefined (reading 'font')")?;
    let margin = round(value(label.at("frame"), "y")? - top(&titled)? - 2. * reach);
    let style = F::object([
        ("whiteSpace", text("nowrap")),
        ("color", text("$label")),
        ("fontSize", label.at("font").at("pointSize").clone()),
        ("lineHeight", label.at("frame").at("height").clone()),
        ("marginTop", number(margin)),
    ]);
    let title = F::object([
        ("name", text("content")),
        ("only", only),
        ("style", style),
        ("slot", text("content")),
    ]);
    Ok(F::object([
        ("source", text("refresh")),
        (
            "open",
            list([limited(
                "indeterminate",
                "The turning of the bars is motion; the ring is drawn as it begins",
            )]),
        ),
        (
            "root",
            F::object([
                ("name", text("room")),
                ("source", text("measured")),
                (
                    "style",
                    F::object([
                        ("direction", text("column")),
                        ("alignItems", text("center")),
                        ("width", text("fill")),
                    ]),
                ),
                ("when", when),
                ("parts", list([wheel, title])),
            ]),
        ),
    ]))
}
