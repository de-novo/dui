use super::*;

// The two strokes meet at the measured edge. Each round cap contributes
// half a circle to the area the probe saw.
fn chevron(mark: &F, right: bool) -> Read<F> {
    let w = n(mark, "width")?;
    let h = n(mark, "height")?;
    let area = n(mark, "area")?;
    let tip = n(mark, if right { "rightY" } else { "leftY" })? - n(mark, "y")?;
    let path = |stroke: f64| {
        let half = stroke / 2.;
        let (base, end) = if right {
            (half, w - half)
        } else {
            (w - half, half)
        };
        [(base, half), (end, tip), (base, h - half)]
    };
    let mut stroke = 1.;
    for _ in 0..32 {
        let points = path(stroke);
        let len = points
            .windows(2)
            .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
            .sum::<f64>();
        stroke = (area - std::f64::consts::PI * stroke * stroke / 4.) / len;
    }
    if stroke.is_nan() || stroke <= 0. {
        return Err(format!("no stroke covers {area}"));
    }
    let [a, b, c] = path(stroke).map(|(x, y)| format!("{} {}", round(x), round(y)));
    Ok(F::object([
        ("viewBox", text(&format!("0 0 {w} {h}"))),
        ("d", text(&format!("M{a}L{b}L{c}"))),
        ("source", text("drawn")),
        ("stroke", number(round(stroke))),
    ]))
}

pub(super) fn header(f: &impl Measurements, m: &Month, height: f64) -> Read<F> {
    let title = m.word("January 2026")?;
    let frame = title.at("frame");
    let menu = m.probe("menu")?;
    f.glyph("calendarMenu", chevron(menu, true)?)?;
    let color = text(&f.color_field("tint", m.id, "menu", "color")?);
    let arrow = |name: &str, right: bool, limit: &str| -> Read<F> {
        let mark = m.probe(name)?;
        let key = format!("calendar-{name}");
        f.glyph(&key, chevron(mark, right)?)?;
        let width = n(mark, "width")?;
        let style = F::object([
            ("position", text("absolute")),
            ("top", number(n(mark, "y")?)),
            ("width", number(width)),
            ("height", number(n(mark, "height")?)),
            ("right", number(round(m.width()? - n(mark, "x")? - width))),
            ("color", color.clone()),
        ]);
        let off = f.color_field(
            "calendarArrowOff",
            &format!("{}.limited", m.id),
            name,
            "color",
        )?;
        let when = list([condition(&[limit], F::object([("color", text(&off))]))]);
        Ok(F::object([
            ("name", text(&key)),
            ("glyph", text(&key)),
            ("style", style),
            ("when", when),
        ]))
    };
    let gap = round(n(menu, "x")? - value(frame, "x")? - value(frame, "width")?);
    let style = F::object([
        ("position", text("absolute")),
        ("left", frame.at("x").clone()),
        ("top", frame.at("y").clone()),
        ("height", frame.at("height").clone()),
        ("alignItems", text("center")),
        ("gap", number(gap)),
    ]);
    let mut title_style = F::object([]);
    type_style(f, &mut title_style, "calendarTitle", title)?;
    let menu_style = F::object([
        ("width", number(n(menu, "width")?)),
        ("height", number(n(menu, "height")?)),
        ("color", color.clone()),
    ]);
    let parts = list([
        label("month", title_style),
        F::object([
            ("name", text("menu")),
            ("glyph", text("calendarMenu")),
            ("style", menu_style),
        ]),
    ]);
    let heading = F::object([("name", text("title")), ("style", style), ("parts", parts)]);
    let parts = list([
        heading,
        arrow("previous", false, "has:first-enabled")?,
        arrow("next", true, "has:last-enabled")?,
    ]);
    Ok(F::object([
        ("name", text("header")),
        ("style", F::object([("height", number(height))])),
        ("parts", parts),
    ]))
}
fn middle(frame: &F) -> Read<f64> {
    Ok(value(frame, "x")? + value(frame, "width")? / 2.)
}
fn margin(one: &F, id: &str, cell: f64) -> Read<f64> {
    let center = |name| middle(find(one, id, name)?.at("frame"));
    Ok(round(
        (value(frame(one), "width")? - (center("SAT")? - center("SUN")?) - cell) / 2.,
    ))
}
pub(super) fn weekdays(f: &impl Measurements, m: &Month, height: f64) -> Read<F> {
    let mut style = F::object([("height", number(height)), ("alignItems", text("start"))]);
    let width = if m.id == INLINE {
        let w = value(m.bounds("MON")?, "width")?;
        style.put("justifyContent", text("spaceBetween"));
        style.put("paddingX", number(margin(&m.case, m.id, w)?));
        number(w)
    } else {
        text("14.28%")
    };
    let sun = m.word("SUN")?;
    let mut day = F::object([
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("width", width.clone()),
        ("height", sun.at("frame").at("height").clone()),
        ("whiteSpace", text("nowrap")),
    ]);
    type_style(f, &mut day, "calendarWeekday", sun)?;
    let parts = list([
        F::object([
            ("name", text("weekday")),
            ("style", day.clone()),
            ("only", words(&["!slot:weekdays"])),
            ("repeat", number(7.)),
            ("texts", words(&DAYS)),
        ]),
        F::object([
            ("name", text("weekday")),
            ("style", day),
            ("only", words(&["slot:weekdays"])),
            ("repeat", text("slot:weekdays")),
            ("slot", text("item")),
        ]),
    ]);
    let mut result = F::object([
        ("name", text("weekdays")),
        ("style", style),
        ("parts", parts),
    ]);
    if let Some(cell) = width.number() {
        let id = "date-picker.inline.label";
        let one = f.labeled_case(id, &["geometry/frame"], &["SUN", "SAT"])?;
        result.put(
            "when",
            list([condition(
                &["slot:label"],
                F::object([("paddingX", number(margin(&one, id, cell)?))]),
            )]),
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_mark_cannot_define_a_stroke() {
        let mark = F::object([
            ("width", number(10.)),
            ("height", number(20.)),
            ("y", number(1.)),
            ("rightY", number(11.)),
            ("area", number(0.)),
        ]);
        assert_eq!(chevron(&mark, true), Err("no stroke covers 0".to_owned()));
    }
}
