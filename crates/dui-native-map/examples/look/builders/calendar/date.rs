use super::*;

const INLINE_STYLE: &str = "variant:inline";
const WHEELS: &str = "variant:wheels";
const SPACING: f64 = 8.;

fn inline_days(f: &impl Measurements, m: &Month, height: f64) -> Read<F> {
    let center = |key| -> Read<f64> {
        let frame = m.bounds(key)?;
        Ok(value(frame, "x")? + value(frame, "width")? / 2.)
    };
    let cell = center("9")? - center("8")?;
    if (cell - m.row()?).abs() > 0.01 {
        return Err("the days of a month are not square".into());
    }
    let id = "date-picker.inline.six-rows";
    let small = f.case(id, &["scenes/dark/measured/selected"])?;
    let mut discs = Vec::new();
    for (one, id, condition) in [(&m.case, INLINE, "!is:rows=6"), (&small, id, "is:rows=6")] {
        let selected = one
            .at("scenes")
            .at("dark")
            .at("measured")
            .field("selected")
            .ok_or_else(|| format!("{id} has no selected in dark"))?;
        let mut disc = days::disc(f, m, n(selected, "width")?)?;
        disc.put("only", words(&[condition]));
        if id != INLINE {
            disc.put("name", text("disc-small"));
        }
        discs.push(disc);
    }
    let column = (10000. * cell / m.width()?).floor() / 100.;
    let style = F::object([
        ("wrap", text("wrap")),
        ("width", text("fill")),
        ("aspectRatio", number(7. / 5.)),
        ("marginBottom", number(round(height - 5. * cell))),
        ("alignContent", text("start")),
    ]);
    let day = F::object([
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("width", text(&format!("{column}%"))),
        ("height", text("20%")),
    ]);
    let when = list([
        condition(&["is:rows=6"], F::object([("height", text("16.66%"))])),
        condition(
            &["first"],
            F::object([(
                "marginStart",
                F::object([("times", text("firstWeekday")), ("percent", number(column))]),
            )]),
        ),
    ]);
    let parts = list([F::object([
        ("name", text("day")),
        ("style", day),
        ("when", when),
        ("repeat", text("days")),
        ("parts", F::List(discs)),
    ])]);
    Ok(F::object([
        ("name", text("days")),
        ("style", style),
        ("parts", parts),
    ]))
}

struct Clock {
    case: F,
}
impl Clock {
    fn capsule(&self, f: &impl Measurements, key: &str) -> Read<F> {
        let word = find(&self.case, TIMED, "9:41 AM")?;
        let mark = probe(&self.case, TIMED, "time")?;
        let height = n(mark, "height")?;
        let padding = round(value(word.at("frame"), "x")? - n(mark, "x")?);
        let mut style = F::object([
            ("height", number(height)),
            ("borderRadius", number(height / 2.)),
            ("paddingX", number(padding)),
            ("alignItems", text("center")),
            ("whiteSpace", text("nowrap")),
            ("shrink", number(0.)),
            ("fontSize", word.at("font").at("pointSize").clone()),
            ("fontWeight", number(400.)),
        ]);
        if key == "time" {
            let settings = list([F::object([("tag", text("tnum")), ("value", number(1.))])]);
            style.put(
                "fontFeatures",
                F::object([("kind", text("fontFeatures")), ("settings", settings)]),
            );
        }
        style.put("color", text(&f.ink("dateText", word.at("color"))?));
        style.put(
            "background",
            text(&f.color_field("dateCapsule", TIMED, "time", "color")?),
        );
        Ok(slot(key, style))
    }
    fn row(&self, f: &impl Measurements, under: f64) -> Read<F> {
        let bounds = frame(&self.case);
        let word = find(&self.case, TIMED, "Time")?;
        let place = word.at("frame");
        let mark = probe(&self.case, TIMED, "time")?;
        let end = round(value(bounds, "width")? - n(mark, "x")? - n(mark, "width")?);
        let style = F::object([
            ("height", number(value(bounds, "height")? - under)),
            ("alignItems", text("start")),
            ("justifyContent", text("spaceBetween")),
            ("marginTop", number(0.)),
            ("paddingStart", place.at("x").clone()),
            ("paddingEnd", number(end)),
            ("marginBottom", number(0.)),
        ]);
        let mut font = F::object([]);
        type_style(f, &mut font, "dateWord", word)?;
        font.put("lineHeight", place.at("height").clone());
        font.put("marginTop", number(round(value(place, "y")? - under)));
        font.put("whiteSpace", text("nowrap"));
        let parts = list([
            F::object([
                ("name", text("time-word")),
                ("style", font),
                ("text", text("Time")),
            ]),
            F::object([
                ("name", text("time-place")),
                (
                    "style",
                    F::object([("marginTop", number(round(n(mark, "y")? - under)))]),
                ),
                ("parts", list([self.capsule(f, "time")?])),
            ]),
        ]);
        Ok(F::object([
            ("name", text("time-row")),
            ("only", words(&["slot:month", "slot:time"])),
            ("style", style),
            ("parts", parts),
        ]))
    }
}

pub(in super::super) fn picker(f: &impl Measurements) -> Read<F> {
    let m = Month::read(f, INLINE)?;
    let width = m.width()?;
    let height = m.height()?;
    let names = value(m.bounds("SUN")?, "y")?;
    let second = m.bounds("2")?;
    let grid = round(value(second, "y")? + value(second, "height")? / 2. - m.row()? / 2.);
    let id = "date-picker.inline.time";
    let one = f.case(id, &["geometry/frame", "scenes/light/measured/time"])?;
    let alone = probe(&one, id, "time")?;
    let clock = Clock {
        case: f.labeled_case(
            TIMED,
            &["geometry/frame", "scenes/light/measured/time"],
            &["Time", "9:41 AM"],
        )?,
    };
    let parts = list([
        header::header(f, &m, names)?,
        header::weekdays(f, &m, round(grid - names))?,
        inline_days(f, &m, round(height - grid))?,
        clock.row(f, height)?,
    ]);
    let when = list([condition(
        &["slot:label"],
        F::object([("width", text("fill"))]),
    )]);
    let month = F::object([
        ("name", text("month")),
        ("only", words(&[INLINE_STYLE, "slot:month"])),
        (
            "style",
            F::object([("direction", text("column")), ("width", number(width))]),
        ),
        ("when", when),
        ("parts", parts),
    ]);
    let style = F::object([
        ("width", number(width)),
        ("height", frame(&one).at("height").clone()),
        ("justifyContent", text("end")),
        ("alignItems", text("start")),
        ("paddingTop", number(n(alone, "y")?)),
        (
            "paddingEnd",
            number(round(width - n(alone, "x")? - n(alone, "width")?)),
        ),
    ]);
    let time = F::object([
        ("name", text("time-alone")),
        ("only", words(&[INLINE_STYLE, "!slot:month"])),
        ("style", style),
        ("parts", list([clock.capsule(f, "time")?])),
    ]);
    let wheels = wheels::columns(f)?;
    let compact = F::object([
        ("name", text("compact")),
        ("only", words(&["!variant:inline", "!variant:wheels"])),
        (
            "style",
            F::object([("gap", number(SPACING)), ("shrink", number(0.))]),
        ),
        (
            "parts",
            list([clock.capsule(f, "date")?, clock.capsule(f, "time")?]),
        ),
    ]);
    let label = F::object([
        ("name", text("label")),
        ("only", words(&["!variant:inline"])),
        ("style", F::object([("whiteSpace", text("nowrap"))])),
        ("slot", text("label")),
    ]);
    let when = list([condition(
        &["slot:label"],
        F::object([
            ("width", text("fill")),
            ("justifyContent", text("spaceBetween")),
            ("gap", number(SPACING)),
        ]),
    )]);
    let root = F::object([
        ("name", text("picker")),
        ("source", text("measured")),
        (
            "style",
            F::object([("alignItems", text("center")), ("color", text("$label"))]),
        ),
        ("when", when),
        ("parts", list([label, month, time, wheels, compact])),
    ]);
    let open = list([
        open(
            &["!slot:month|time|date|month-wheel|hour-wheel"],
            "The date to show is not known",
        ),
        open(
            &["variant:compact"],
            "Mac Catalyst draws the compact style as a Mac's text field: the date and the time have the capsule the inline style has around its time, and the space between them is the system's spacing",
        ),
        open(
            &[WHEELS],
            "UIKit places the wheels by the widths of their texts, which are measured in English",
        ),
        open(&[INLINE_STYLE], TODAY),
        gap(&[WHEELS], "The paler ink of the values outside the limits"),
    ]);
    Ok(F::object([
        ("source", text("datePicker")),
        (
            "defaults",
            F::object([
                ("firstWeekday", number(0.)),
                ("rows", number(5.)),
                ("period", number(0.)),
            ]),
        ),
        ("open", open),
        ("root", root),
    ]))
}
