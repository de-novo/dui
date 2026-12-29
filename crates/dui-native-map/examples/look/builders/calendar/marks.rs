use super::*;
const WEEK: &str = "calendar.week";
const RANGE: &str = "has:range-end";
const IN_WEEK: &[&str] = &[RANGE, "!before:index", "!after:range-end"];

pub(super) fn disc(f: &impl Measurements, seen: &F) -> Read<F> {
    let (mut tint, window) = f.system_tint()?;
    let base = channels(&window).map(f64::from);
    let color = channels(tint.string("light").unwrap_or_default()).map(f64::from);
    let pixel = channels(seen.string("color").unwrap_or_default()).map(f64::from);
    let mut at = 0;
    for i in [1, 2] {
        if (color[i] - base[i]).abs() > (color[at] - base[at]).abs() {
            at = i;
        }
    }
    let opacity = round((pixel[at] - base[at]) / (color[at] - base[at]));
    tint.put("source", text("elementColors"));
    f.add("steadyTint", tint)?;
    Ok(text(&format!("$steadyTint/{opacity}")))
}
pub(super) fn accent(f: &impl Measurements, key: &str, word: &F) -> Read<F> {
    let mut token = word.at("color").clone();
    token.put("source", text("measured"));
    token.put("author", text("accentColor"));
    f.add(key, token)?;
    Ok(text(&format!("${key}")))
}

pub(super) struct Week {
    case: F,
}
impl Week {
    pub(super) fn read(f: &impl Measurements) -> Read<Self> {
        Ok(Self {
            case: f.labeled_case(WEEK, &["scenes/light/measured"], &["11", "28"])?,
        })
    }
    pub(super) fn ground(&self, f: &impl Measurements, slot: Option<&str>) -> Read<F> {
        let side = probe(&self.case, WEEK, "week")?;
        let corner = probe(&self.case, WEEK, "week.corner")?;
        let height = n(corner, "height")?;
        let x = n(side, "x")?;
        let inset = round(n(corner, "x")? - x);
        let depth = round(value(corner.at("at"), "y")? + 0.25 - n(corner, "y")?);
        let radius = round(inset + depth + (2. * inset * depth).sqrt());
        let style = F::object([
            ("position", text("absolute")),
            ("left", number(0.)),
            ("right", number(0.)),
            ("top", text("50%")),
            ("marginTop", number(-height / 2.)),
            ("height", number(height)),
            ("borderRadius", number(radius)),
            ("background", disc(f, side)?),
        ]);
        let left = |key| condition(&[key], F::object([("left", number(x))]));
        let right = |key| condition(&[key], F::object([("right", number(x))]));
        let (only, when) = match slot {
            Some("before") => (words(&[RANGE, "is:index=-1"]), list([left("first")])),
            Some(_) => (
                words(&[RANGE, "!less:range-end=days"]),
                list([right("last")]),
            ),
            None => (
                words(IN_WEEK),
                list([
                    left("column:firstWeekday/7=0"),
                    right("column:firstWeekday/7=6"),
                ]),
            ),
        };
        Ok(F::object([
            ("name", text("week")),
            ("only", only),
            ("style", style),
            ("when", when),
        ]))
    }
    pub(super) fn number(&self, f: &impl Measurements) -> Read<F> {
        let day = find(&self.case, WEEK, "11")?;
        let mut style = F::object([]);
        add_font(&mut style, day)?;
        style.put("color", accent(f, "calendarWeek", day)?);
        Ok(condition(IN_WEEK, style))
    }
    pub(super) fn around(&self, f: &impl Measurements, mut cell: F, slot: &str) -> Read<F> {
        let ground = self.ground(f, Some(slot))?;
        let mut style = F::object([("position", text("relative"))]);
        type_style(
            f,
            &mut style,
            "calendarAround",
            find(&self.case, WEEK, "28")?,
        )?;
        let weight = weight(
            find(&self.case, WEEK, "11")?
                .at("font")
                .string("drawn")
                .unwrap_or_default(),
        )?;
        let when = list([F::object([
            ("if", ground.at("only").clone()),
            ("style", F::object([("fontWeight", weight)])),
        ])]);
        let number = F::object([
            ("name", text("number")),
            ("style", style),
            ("when", when),
            ("slot", text("item")),
        ]);
        cell.put("name", text(slot));
        cell.put("repeat", text(&format!("slot:{slot}")));
        cell.put("parts", list([ground, number]));
        Ok(cell)
    }
}
pub(super) fn room(f: &impl Measurements) -> Read<(f64, f64)> {
    let id = "calendar.views";
    let one = f.case(id, &["scenes/light/measured/room"])?;
    let room = probe(&one, id, "room")?;
    Ok((n(room, "width")?, n(room, "height")?))
}
pub(in super::super) fn decoration(f: &impl Measurements) -> Read<F> {
    let id = "calendar.dots";
    let dots = f.case(id, &["scenes/light/measured"])?;
    let color = text(&f.decoration_color()?);
    let (width, height) = room(f)?;
    let style = F::object([
        ("width", number(width)),
        ("height", number(height)),
        ("overflow", text("hidden")),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("color", color.clone()),
    ]);
    let dot = |mut base: F, size: &str| -> Read<F> {
        let w = n(probe(&dots, id, &format!("dot.{size}"))?, "width")?;
        base.put("width", number(w));
        base.put("height", number(w));
        base.put("borderRadius", number(w / 2.));
        Ok(base)
    };
    let when = list([
        condition(&["variant:small"], dot(F::object([]), "small")?),
        condition(&["variant:large"], dot(F::object([]), "large")?),
    ]);
    let parts = list([
        F::object([
            ("name", text("dot")),
            ("only", words(&["!slot:icon|content"])),
            (
                "style",
                dot(
                    F::object([("shrink", number(0.)), ("background", color)]),
                    "medium",
                )?,
            ),
            ("when", when),
        ]),
        slot("icon", F::object([("shrink", number(0.))])),
        slot(
            "content",
            F::object([("shrink", number(0.)), ("color", text("$label"))]),
        ),
    ]);
    let root = F::object([
        ("name", text("decoration")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]);
    let open = list([gap(
        &["slot:icon", "variant:small|medium|large"],
        "A system image as a decoration, whose size UIKit takes from the size of the decoration",
    )]);
    Ok(F::object([
        ("source", text("calendar")),
        ("open", open),
        ("root", root),
    ]))
}
