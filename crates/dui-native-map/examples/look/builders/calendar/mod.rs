//! Shared measurements of UICalendarView and inline UIDatePicker.
use super::*;
mod date;
mod days;
mod header;
mod marks;
pub(super) use date::picker;
pub(super) use marks::decoration;

const CALENDAR: &str = "calendar";
const INLINE: &str = "date-picker.inline";
const TIMED: &str = "date-picker.inline.date-time";
const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const COLUMN: f64 = 14.28;

struct Month {
    id: &'static str,
    case: F,
    limited: F,
    chosen: &'static str,
    plain: &'static str,
}
impl Month {
    fn read(f: &impl Measurements, id: &'static str) -> Read<Self> {
        let case = f.labeled_case(
            id,
            &[
                "geometry/frame",
                "scenes/light/measured",
                "scenes/dark/measured/selected",
            ],
            &[
                "January 2026",
                "SUN",
                "MON",
                "SAT",
                "2",
                "3",
                "8",
                "9",
                "14",
                "15",
            ],
        )?;
        let limited = f.labeled_case(&format!("{id}.limited"), &[], &["31"])?;
        let (chosen, plain) = if id == CALENDAR {
            ("15", "14")
        } else {
            ("2", "3")
        };
        Ok(Self {
            id,
            case,
            limited,
            chosen,
            plain,
        })
    }
    fn word(&self, name: &str) -> Read<&F> {
        find(&self.case, self.id, name)
    }
    fn bounds(&self, name: &str) -> Read<&F> {
        Ok(self.word(name)?.at("frame"))
    }
    fn width(&self) -> Read<f64> {
        value(frame(&self.case), "width")
    }
    fn height(&self) -> Read<f64> {
        value(frame(&self.case), "height")
    }
    fn row(&self) -> Read<f64> {
        row(&self.case, self.id)
    }
    fn probe(&self, key: &str) -> Read<&F> {
        probe(&self.case, self.id, key)
    }
}

fn find<'a>(one: &'a F, id: &str, name: &str) -> Read<&'a F> {
    one.at("parts")
        .at("labels")
        .items()
        .iter()
        .find(|word| word.string("text") == Some(name))
        .ok_or_else(|| format!("{id} has no label {name}"))
}
fn row(one: &F, id: &str) -> Read<f64> {
    let y = |key| value(find(one, id, key)?.at("frame"), "y");
    Ok(round(y("9")? - y("2")?))
}
fn n(v: &F, key: &str) -> Read<f64> {
    value(v, key).map(round)
}
fn add_font(style: &mut F, word: &F) -> Read<()> {
    let font = word.at("font");
    style.put("fontSize", font.at("pointSize").clone());
    style.put(
        "fontWeight",
        weight(font.string("drawn").unwrap_or_default())?,
    );
    Ok(())
}
fn type_style(f: &impl Measurements, style: &mut F, token: &str, word: &F) -> Read<()> {
    add_font(style, word)?;
    style.put("color", text(&f.ink(token, word.at("color"))?));
    Ok(())
}
fn open(keys: &[&str], message: &str) -> F {
    let mut entry = F::object([]);
    if !keys.is_empty() {
        entry.put("if", words(keys))
    }
    entry.put("what", text(message));
    entry
}
fn gap(keys: &[&str], message: &str) -> F {
    open(
        keys,
        &format!("{message}, which the UIKit host has not measured"),
    )
}
const TODAY: &str =
    "Today's number, which UIKit draws in the tint color: the model does not say which day it is";

pub(super) fn calendar(f: &impl Measurements) -> Read<F> {
    let month = Month::read(f, CALENDAR)?;
    let weekday = value(month.bounds("SUN")?, "y")?;
    let second = month.bounds("2")?;
    let grid =
        round(round(value(second, "y")? + value(second, "height")? / 2.) - month.row()? / 2.);
    let reason = "The ground of a chosen week in rows of another height";
    let open = list([
        open(&["!slot:month"], "The month to show is not known"),
        open(
            &[],
            "The chevrons are our own drawing from plain geometry at the measured box and stroke",
        ),
        open(&[], TODAY),
        gap(&[], "The rows of a calendar whose height the app sets"),
        gap(&["has:range-end", "has:decorated"], reason),
        gap(&["has:range-end", "is:rows=4"], reason),
        gap(&["has:range-end", "is:rows=6"], reason),
    ]);
    let style = F::object([
        ("direction", text("column")),
        ("width", text("fill")),
        ("height", number(month.height()?)),
    ]);
    let dots = f.case("calendar.dots", &["geometry/frame"])?;
    let mut when = vec![condition(
        &["has:decorated"],
        F::object([("height", frame(&dots).at("height").clone())]),
    )];
    for (design, family) in [
        ("rounded", "ui-rounded"),
        ("serif", "ui-serif"),
        ("monospaced", "ui-monospace"),
    ] {
        when.push(condition(
            &[&format!("has:{design}-font")],
            F::object([("fontFamily", text(family))]),
        ));
    }
    let parts = list([
        header::header(f, &month, weekday)?,
        header::weekdays(f, &month, round(grid - weekday))?,
        days::grid(f, &month)?,
    ]);
    let root = F::object([
        ("name", text("calendar")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("source", text("calendar")),
        (
            "defaults",
            F::object([("firstWeekday", number(0.)), ("rows", number(5.))]),
        ),
        ("open", open),
        ("root", root),
    ]))
}
