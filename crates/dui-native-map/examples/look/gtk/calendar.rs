//! GTK distributes remaining pixels across columns. Adwaita centers each
//! day within a fixed pitch measured from the first two weekday labels.
use super::*;
use parts::*;
const ID: &str = "calendar";
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

fn step(f: Js, gtk: bool, button: Js, name: &'static str, glyph: &'static str) -> Reply {
    let style = object([("alignItems", t("center")), ("justifyContent", t("center"))]);
    let out = part(name, style);
    if gtk {
        let ink = |token, inactive| facts::ink(f, t(ID), t("image"), t(token), n(0.), n(inactive));
        style.write("width", button.field("width"));
        style.write("height", button.field("height"));
        style.write("color", ink("$text", 0.)?);
        out.write(
            "when",
            list([condition(
                "inactive",
                object([("color", ink("$dimText", 1.)?)]),
            )]),
        );
    } else {
        style.write("square", button.field("width"))
    }
    let mark = part("mark", object([("square", n(16.))]));
    mark.write("glyph", t(glyph));
    out.write("parts", list([mark]));
    Ok(out)
}
fn calendar(f: Js, gtk: bool) -> Reply {
    let one = case(f, t(ID))?;
    let size = one.field("geometry").field("frame");
    let head = frame(f, ID, "header", 0)?;
    let button = frame(f, ID, "button", 0)?;
    let months = frame(f, ID, "stack", 0)?;
    let labels: Vec<_> = one
        .field("parts")
        .field("nodes")
        .items()
        .filter(|p| p.field("name").text() == "label")
        .map(|p| p.field("frame"))
        .collect();
    let label = |i: usize| labels.get(i).copied().unwrap_or(Js::UNDEFINED);
    let sun = label(2);
    let cell = Js::object();
    if gtk {
        cell.write("display", t("flex"))
    }
    merge(
        cell,
        object([("alignItems", t("center")), ("justifyContent", t("center"))]),
    );
    let (week, days, first) = if gtk {
        let tracks = Js::array();
        for p in labels.iter().skip(2).take(7) {
            push(
                tracks,
                object([("value", p.field("width")), ("unit", t("px"))]),
            )
        }
        let grid = object([
            ("display", t("grid")),
            (
                "gridTemplateColumns",
                object([("kind", t("tracks")), ("tracks", tracks)]),
            ),
        ]);
        cell.write("height", required(sun, t("height"))?);
        (
            grid,
            grid,
            object([(
                "gridColumnStart",
                object([("times", t("firstWeekday")), ("by", n(1.)), ("plus", n(1.))]),
            )]),
        )
    } else {
        let pitch = required(label(3), t("x"))?.n() - required(sun, t("x"))?.n();
        let rows = required(label(9), t("y"))?.n() - y(sun);
        let mx = (pitch - sun.field("width").n()) / 2.;
        let my = (rows - sun.field("height").n()) / 2.;
        merge(
            cell,
            object([
                ("width", sun.field("width")),
                ("height", sun.field("height")),
                ("marginX", n(mx)),
                ("marginY", n(my)),
            ]),
        );
        let week = object([
            ("width", n(7. * pitch)),
            ("marginStart", n(x(sun) - 1. - mx)),
        ]);
        let days = week.copy();
        week.write(
            "marginTop",
            n(y(sun) - y(head) - head.field("height").n() - my),
        );
        days.write("wrap", t("wrap"));
        (
            week,
            days,
            object([(
                "marginStart",
                object([
                    ("times", t("firstWeekday")),
                    ("by", n(pitch)),
                    ("plus", n(mx)),
                ]),
            )]),
        )
    };
    let paint = |key, color| facts::paint(f, ID, key, t(color), Js::UNDEFINED);
    let ink = |color, index| facts::ink(f, t(ID), t("label"), t(color), n(index), n(0.));
    let edge = if gtk { "$line" } else { "$border" };
    let tabular = object([
        ("kind", t("fontFeatures")),
        (
            "settings",
            list([object([("tag", t("tnum")), ("value", n(1.))])]),
        ),
    ]);
    let style = object([
        ("direction", t("column")),
        ("width", size.field("width")),
        ("minHeight", size.field("height")),
        ("border", n(1.)),
        ("borderColor", paint("edge", edge)?),
        ("background", paint("view", "$view")?),
        ("color", ink(if gtk { "$viewText" } else { "$text" }, 0.)?),
        ("fontFeatures", tabular),
    ]);
    let line = if gtk {
        paint("line", edge)?
    } else {
        facts::paint(
            f,
            ID,
            "headerLine",
            t(edge),
            object([("ground", t("$view"))]),
        )?
    };
    let header = part(
        "head",
        object([
            ("alignItems", t(if gtk { "start" } else { "center" })),
            ("justifyContent", t("spaceBetween")),
            ("height", head.field("height")),
            ("borderBottom", n(1.)),
            ("borderBottomColor", line),
        ]),
    );
    let group = |name, slot, source| -> Reply {
        let g = object([("name", t(name))]);
        if slot == "year" {
            g.write("only", list([t("slot:year")]))
        }
        g.write("style", object([("alignItems", t("center"))]));
        let prev = step(f, gtk, button, "previous", "left")?;
        let title = part(
            slot,
            object([
                ("width", required(source, t("width"))?),
                ("justifyContent", t("center")),
                ("whiteSpace", t("nowrap")),
            ]),
        );
        title.write("slot", t(slot));
        g.write(
            "parts",
            list([prev, title, step(f, gtk, button, "next", "right")?]),
        );
        Ok(g)
    };
    header.write(
        "parts",
        list([
            group("months", "month", months)?,
            group("years", "year", label(1))?,
        ]),
    );
    let weekdays = part("weekdays", week);
    weekdays.write(
        "parts",
        list([object([
            ("name", t("weekday")),
            ("style", cell),
            ("repeat", n(7.)),
            ("texts", list(DAYS.map(t))),
        ])]),
    );
    let around = |slot| -> Reply {
        let s = cell.copy();
        s.write(
            "color",
            ink(if gtk { "$viewText/0.3" } else { "$text/0.3" }, 9.)?,
        );
        Ok(object([
            ("name", t(slot)),
            ("style", s),
            ("repeat", Js::str(&format!("slot:{slot}"))),
            ("slot", t("item")),
        ]))
    };
    let before = around("before")?;
    let current = cell.copy();
    current.write(
        "borderRadius",
        facts::radius(f, t(ID), t("currentRadius"), f.field("radiusScale"))?,
    );
    let day = part("day", current);
    day.write(
        "when",
        list([
            object([
                ("if", list([t("first"), t("!slot:before")])),
                ("style", first),
            ]),
            condition(
                "current",
                object([
                    ("background", paint("current", "$accent")?),
                    ("color", t("$onAccent")),
                ]),
            ),
        ]),
    );
    day.write("repeat", t("days"));
    day.write("text", t("{n}"));
    let body = part("days", days);
    body.write("parts", list([before, day, around("after")?]));
    let root = object([
        ("name", t("box")),
        ("type", t("body")),
        ("style", style),
        ("parts", list([header, weekdays, body])),
    ]);
    let gap = |state, what| object([("if", list([t(state)])), ("what", t(what))]);
    let entry = measured(
        root,
        list([
            gap("!slot:month", "The month to show is not known"),
            gap(
                "!slot:before|after",
                "The days of the months before and after",
            ),
        ]),
    );
    entry.write(
        "defaults",
        object([("firstWeekday", n(0.)), ("days", n(30.))]),
    );
    Ok(entry)
}
pub(super) fn build_calendar(f: Js, gtk: bool) -> Reply {
    calendar(f, gtk)
}
