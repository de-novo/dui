use super::*;

enum Anchor {
    Start,
    Middle,
    End,
}
fn anchor(rows: &[&Row<'_>]) -> Read<Anchor> {
    let first = rows.first().ok_or("missing rolling label")?;
    let alignment = value(first.data, "alignment")?;
    let same = |key| -> Read<bool> {
        let reference = value(first.bounds(), key)?;
        for row in rows {
            if (value(row.bounds(), key)? - reference).abs() >= 0.1 {
                return Ok(false);
            }
        }
        Ok(true)
    };
    Ok(if alignment == 2. && same("width")? {
        Anchor::End
    } else if alignment == 1. {
        Anchor::Middle
    } else if same("x")? {
        Anchor::Start
    } else {
        Anchor::End
    })
}
fn room(numbers: &mut F, anchor: &Anchor, row: &Row<'_>, width: f64, selected: bool) -> Read<()> {
    let before = row.corners[0][0] + value(row.bounds(), "x")?;
    let after = width - before - value(row.bounds(), "width")?;
    let (left, right) = if selected {
        ("chosenBefore", "chosenAfter")
    } else {
        ("before", "after")
    };
    match anchor {
        Anchor::Start => numbers.put(left, number(round(before))),
        Anchor::End => numbers.put(right, number(round(after))),
        Anchor::Middle => {
            numbers.put(left, number(round((before - after).max(0.))));
            numbers.put(right, number(round((after - before).max(0.))));
        }
    }
    Ok(())
}
fn column(wheel: &Wheel<'_>, slot: &str, width: f64) -> Read<F> {
    let matches = |row: &&Row<'_>| {
        let date = row
            .data
            .string("text")
            .is_some_and(|s| s.bytes().any(|c| c.is_ascii_digit()));
        match slot {
            "weekday" => !date,
            "date" => date,
            _ => true,
        }
    };
    let rows = wheel.rolling.iter().filter(matches).collect::<Vec<_>>();
    let anchor = anchor(&rows)?;
    let selected = wheel
        .selected
        .iter()
        .find(matches)
        .ok_or("missing chosen label")?;
    let rolling = rows
        .iter()
        .find(|r| r.step == 0)
        .ok_or("missing center label")?;
    let mut numbers = F::object([(
        "index",
        if slot == "period" {
            F::object([("times", text("period"))])
        } else {
            number(SIDE.into())
        },
    )]);
    if matches!(slot, "hour" | "minute") {
        numbers.put("equal-digits", number(1.))
    }
    room(&mut numbers, &anchor, rolling, width, false)?;
    room(&mut numbers, &anchor, selected, width, true)?;
    let key = format!("{slot}-wheel");
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
    ]);
    let usage = F::object([
        ("kind", text("picker-wheel")),
        ("variant", text("column")),
        ("slots", F::object([("content", text(&key))])),
        ("numbers", numbers),
    ]);
    Ok(F::object([
        ("name", text(&key)),
        ("only", words(&[&format!("slot:{key}")])),
        ("style", style),
        ("use", usage),
    ]))
}

const MODES: [(&str, &[&str], &[&str]); 5] = [
    ("", &["slot:day-wheel"], &["month", "day", "year"]),
    (
        ".year-month",
        &["slot:month-wheel", "!slot:day-wheel"],
        &["month", "year"],
    ),
    (
        ".time",
        &["slot:hour-wheel", "!slot:date-wheel|hour-unit"],
        &["hour", "minute", "period"],
    ),
    (
        ".date-time",
        &["slot:date-wheel"],
        &["weekday+date", "hour", "minute", "period"],
    ),
    (".timer", &["slot:hour-unit"], &["hour", "minute"]),
];
pub(in super::super) fn columns(f: &impl Measurements) -> Read<F> {
    let base = f.case(BAND, &["geometry/frame", "parts/wheels"])?;
    let width = frame(&base).at("width").clone();
    let height = frame(&base).at("height").clone();
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("width", width.clone()),
        ("height", height.clone()),
    ]);
    let mut parts = vec![F::object([
        ("name", text("band")),
        ("style", style.clone()),
        ("use", F::object([("kind", text("picker-wheel"))])),
    ])];
    let timer = "date-picker.wheels.timer";
    let units = f.case(timer, &["geometry/frame", "parts/labels", "parts/wheels"])?;
    for (suffix, conditions, names) in MODES {
        let extra;
        let one = match suffix {
            "" => &base,
            ".timer" => &units,
            _ => {
                extra = f.case(
                    &format!("{BAND}{suffix}"),
                    &["geometry/frame", "parts/wheels"],
                )?;
                &extra
            }
        };
        let wheels = wheels(one)?;
        let mut columns = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let wheel = wheels.get(i).ok_or("missing date picker column")?;
            for part in name.split('+') {
                columns.push(column(wheel, part, value(frame(one), "width")?)?)
            }
        }
        parts.push(F::object([
            ("name", text(&format!("mode{}", suffix.replace('.', "-")))),
            ("only", words(conditions)),
            ("style", style.clone()),
            ("parts", F::List(columns)),
        ]));
    }
    for (slot, word) in [("hour-unit", "hours"), ("minute-unit", "min")] {
        let unit = units
            .at("parts")
            .at("labels")
            .items()
            .iter()
            .find(|v| v.string("text") == Some(word))
            .ok_or_else(|| format!("{timer} has no label {word}"))?;
        let frame = unit.at("frame");
        let font = unit.at("font");
        let style = F::object([
            ("position", text("absolute")),
            ("left", frame.at("x").clone()),
            ("top", frame.at("y").clone()),
            ("lineHeight", frame.at("height").clone()),
            ("fontSize", font.at("pointSize").clone()),
            (
                "fontWeight",
                weight(font.string("drawn").unwrap_or_default())?,
            ),
            ("color", text(&f.ink("dateUnit", unit.at("color"))?)),
        ]);
        parts.push(label(slot, style))
    }
    let style = F::object([
        ("position", text("relative")),
        ("width", width),
        ("height", height),
        ("shrink", number(0.)),
    ]);
    Ok(F::object([
        ("name", text("wheels")),
        ("only", words(&["variant:wheels"])),
        ("style", style),
        ("parts", F::List(parts)),
    ]))
}
