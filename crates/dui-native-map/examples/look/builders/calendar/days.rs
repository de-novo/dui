use super::*;

pub(super) fn disc(f: &impl Measurements, m: &Month, width: f64) -> Read<F> {
    let chosen = m.word(m.chosen)?;
    let limited = find(&m.limited, &format!("{}.limited", m.id), "31")?;
    let off = F::object([(
        "color",
        text(&f.ink("calendarDayOff", limited.at("color"))?),
    )]);
    let mut style = F::object([
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
    ]);
    if m.id == CALENDAR {
        style.put("position", text("relative"));
    }
    style.put("width", number(width));
    style.put("height", number(width));
    style.put("borderRadius", number(width / 2.));
    type_style(f, &mut style, "calendarDay", m.word(m.plain)?)?;
    let mut selected = F::object([]);
    add_font(&mut selected, chosen)?;
    selected.put("color", marks::accent(f, "calendarChosen", chosen)?);
    selected.put("background", marks::disc(f, m.probe("selected")?)?);
    let when = list([
        condition(&["before:first-enabled"], off.clone()),
        condition(&["after:last-enabled"], off),
        condition(&["current", "!has:range-end"], selected),
    ]);
    Ok(F::object([
        ("name", text("disc")),
        ("style", style),
        ("when", when),
        ("text", text("{n}")),
    ]))
}

pub(super) fn grid(f: &impl Measurements, m: &Month) -> Read<F> {
    let width = n(m.probe("selected")?, "width")?;
    let mut heights = Vec::new();
    for (keys, id) in [
        (&["is:rows=4"][..], "calendar.four-rows"),
        (&["is:rows=6"], "calendar.six-rows"),
        (&["has:decorated"], "calendar.dots"),
        (&["has:decorated", "is:rows=6"], "calendar.dots-six"),
    ] {
        let one = f.labeled_case(id, &[], &["9", "2"])?;
        heights.push(condition(
            keys,
            F::object([("height", number(row(&one, id)?))]),
        ));
    }
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("width", text("14.28%")),
        ("height", number(m.row()?)),
    ]);
    let cell = F::object([("style", style.clone()), ("when", F::List(heights.clone()))]);
    let mut disc = disc(f, m, width)?;
    let week = marks::Week::read(f)?;
    let before = week.around(f, cell.clone(), "before")?;
    let ground = week.ground(f, None)?;
    let mut when = disc.at("when").items().to_vec();
    when.push(week.number(f)?);
    let (w, h) = marks::room(f)?;
    when.push(condition(
        &["has:decorated"],
        F::object([("marginBottom", number(h))]),
    ));
    disc.put("when", F::List(when));
    let mut decoration = slot(
        "decoration-{n}",
        F::object([
            ("position", text("absolute")),
            ("left", text("50%")),
            ("marginStart", number(-w / 2.)),
            ("bottom", number(0.)),
        ]),
    );
    decoration.put("name", text("decoration"));
    heights.push(condition(
        &["first", "!slot:before"],
        F::object([(
            "marginStart",
            F::object([("times", text("firstWeekday")), ("percent", number(COLUMN))]),
        )]),
    ));
    let day = F::object([
        ("name", text("day")),
        ("style", style),
        ("when", F::List(heights)),
        ("repeat", text("days")),
        ("parts", list([ground, disc, decoration])),
    ]);
    let parts = list([before, day, week.around(f, cell, "after")?]);
    Ok(F::object([
        ("name", text("days")),
        ("style", F::object([("wrap", text("wrap"))])),
        ("parts", parts),
    ]))
}
