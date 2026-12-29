use super::*;
pub(super) fn row(ticks: &F, before: bool) -> Read<F> {
    let height = value(ticks, "rowHeight")?;
    let width = value(ticks, "width")?;
    let major = value(ticks.at("major"), "height")?;
    let minor = value(ticks.at("minor"), "height")?;
    let (name, start, snap) = if before {
        ("before", 0., "round")
    } else {
        ("after", height - major, "round-half-down")
    };
    let right = F::object([
        ("times", text("to-end")),
        ("percent", number(100.)),
        ("plus", ticks.at("insetFromEnd").clone()),
        ("floor", F::Bool(true)),
    ]);
    let style = F::object([
        ("position", text("absolute")),
        ("pixelSnapping", text(snap)),
        ("width", number(width)),
        ("right", right),
        ("top", number(start + (major - minor) / 2.)),
        ("height", number(minor)),
        ("background", text("$levelMinor")),
    ]);
    let first = F::object([("percent", number(100.)), ("plus", number(-width))]);
    let lone = F::object([
        ("percent", number(50.)),
        ("plus", number(-width / 2.)),
        ("floor", F::Bool(true)),
    ]);
    let when = list([
        condition(&["first"], F::object([("right", first)])),
        condition(&["first", "last"], F::object([("right", lone)])),
        condition(
            &["major-tick"],
            F::object([
                ("top", number(start)),
                ("height", number(major)),
                ("background", text("$levelMajor")),
            ]),
        ),
    ]);
    let tick = F::object([
        ("name", text("tick")),
        ("repeat", text("tickMarks")),
        ("style", style),
        ("when", when),
    ]);
    let mut tests = TICKS.to_vec();
    tests.push(if before {
        "has:mark-before"
    } else {
        "has:mark-after"
    });
    Ok(F::object([
        ("name", text(name)),
        ("source", text("levelTicks")),
        ("only", words(&tests)),
        ("style", F::object([("height", number(height))])),
        ("parts", list([tick])),
    ]))
}
