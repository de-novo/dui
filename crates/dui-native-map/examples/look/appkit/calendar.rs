//! The date picker as a month with its days.
use super::*;

// A month is seven columns between equal margins, and six rows of days under its head.
const COLUMN: f64 = 18.5;
const ROW: f64 = 18.;
const MARGIN: f64 = 4.;
const MONTH: &str = "calendar";
const DISABLED: &str = "calendar-disabled";

fn cell_style() -> F {
    obj! { alignItems: "center", justifyContent: "end", width: COLUMN, height: ROW, paddingEnd: 2 }
}

/// The box behind the chosen day, or behind each day of a range, whose ends in a row are round.
fn chosen(f: &Facts) -> Read<[F; 2]> {
    let seen = f.probe(MONTH, "chosen")?;
    let (own, radius) = (place(&seen)?, radius_of(&seen)?);
    let start = obj! { borderTopLeftRadius: radius, borderBottomLeftRadius: radius };
    let end = obj! { borderTopRightRadius: radius, borderBottomRightRadius: radius };
    let common = obj! {
        position: "absolute", left: 0, top: round((ROW - own.height) / 2.), height: own.height,
        background: "$unemphasizedSelectedContent",
    };
    // The second of January 2026 is a Friday, the sixth day of its row.
    let left = round(own.x - MARGIN - 5. * COLUMN);
    let day = obj! { _: &common, left: left, width: own.width, borderRadius: radius };
    Ok([
        obj! { name: "chosen", source: "measured", only: ["current", "!has:range-end"], style: day },
        obj! {
            name: "range",
            source: "measured",
            only: ["has:range-end", "!before:index", "!after:range-end"],
            style: obj! { _: common, width: COLUMN },
            when: [
                rule(["current"], start.clone()),
                rule(["column:firstWeekday/7=0"], start),
                rule(["!before:range-end"], end.clone()),
                rule(["column:firstWeekday/7=6"], end),
            ],
        },
    ])
}

/// The days of the month, after those of the month before and before those of the next.
fn days(f: &Facts) -> Read<F> {
    let pale = || obj! { color: "$tertiaryLabel" };
    let around = |slot: &str, limit: &str| {
        obj! {
            name: slot,
            style: obj! { _: cell_style(), _: pale() },
            when: [rule([format!("has:{limit}")], obj! { color: "$quaternaryLabel" })],
            repeat: format!("slot:{slot}"),
            slot: "item",
        }
    };
    let first = obj! { marginStart: obj! { times: "firstWeekday", by: COLUMN } };
    let number = obj! { name: "number", style: obj! { position: "relative" }, text: "{n}" };
    let day = obj! {
        name: "day",
        style: obj! { _: cell_style(), position: "relative" },
        when: [
            rule(["first", "!slot:before"], first),
            rule(["before:first-enabled"], pale()),
            rule(["after:last-enabled"], pale()),
        ],
        repeat: "days",
        parts: arr![Each(chosen(f)?), number],
    };
    Ok(obj! {
        name: "days",
        style: obj! { wrap: "wrap", width: 7. * COLUMN, marginStart: MARGIN },
        parts: [around("before", "first-enabled"), day, around("after", "last-enabled")],
    })
}

/// The name of the month, and the arrows to the other months around the dot for today.
fn head(f: &Facts) -> Read<[F; 4]> {
    let color = f.color_of("calendarArrow", MONTH, "previous")?;
    let pale = f.color_of("calendarArrowDisabled", DISABLED, "previous")?;
    let part = |name: &str, shape: &str, direction: &str| {
        let m = f.probe(MONTH, name)?;
        let (own, glyph) = (place(&m)?, format!("month-{name}"));
        f.draw(&glyph, mark(&m, shape, direction)?)?;
        let style = obj! {
            position: "absolute", left: own.x, top: own.y, width: own.width, height: own.height, color: &color,
        };
        let when = [rule(["disabled"], obj! { color: &pale })];
        Ok::<_, String>(
            obj! { name: name, source: "measured", glyph: &glyph, style: style, when: when },
        )
    };
    let year = place(&f.probe(MONTH, "year")?)?;
    let font = cell(f, MONTH)?.at("font");
    let ascender = font.n("ascender")?;
    let head = obj! {
        name: "head",
        style: obj! {
            alignItems: "center", fontWeight: 700, paddingStart: 2.5, marginTop: round(year.y + year.height - ascender),
            height: round(ascender - font.n("descender")?),
        },
        when: [rule(["disabled"], obj! { color: "$disabledControlText" })],
        parts: [words("month", "month")],
    };
    Ok([
        head,
        part("previous", "triangle", "left")?,
        part("today", "disc", "")?,
        part("next", "triangle", "right")?,
    ])
}

/// A month: its head, the names of the weekdays over a line, and six weeks of days.
pub(super) fn calendar(f: &Facts) -> Read<F> {
    let size = cell(f, MONTH)?.at("cellSize");
    let line = place(&f.probe(MONTH, "line")?)?;
    // The dark frame lies half a point further in than the light one.
    let inset = |side: &str, scheme: &str| f.probe_in(MONTH, side, scheme)?.n("inset");
    for (suffix, id) in [("", MONTH), ("Disabled", DISABLED)] {
        let [light, dark] = SCHEMES.map(|scheme| f.probe_in(id, "bottomEdge", scheme));
        let (light, dark) = (light?, dark?);
        for (token, key) in [("calendarBottom", "color"), ("calendarFoot", "inside")] {
            let colors = [light.s(key)?.to_owned(), dark.s(key)?.to_owned()];
            f.add_pair(&format!("{token}{suffix}"), &colors, "measured")?;
        }
    }
    let edge =
        |token: &str, id: &str| Ok::<_, String>(hairline(&f.color_of(token, id, "leftEdge")?));
    let pale = obj! {
        background: f.color("calendarFillDisabled", DISABLED, "fill")?, boxShadow: edge("calendarEdgeDisabled", DISABLED)?,
    };
    let page = obj! {
        name: "page",
        style: obj! {
            position: "absolute", inset: inset("leftEdge", "light")?, background: f.color("calendarFill", MONTH, "fill")?,
            boxShadow: edge("calendarEdge", MONTH)?,
        },
        when: [
            rule(["scheme:dark"], obj! { inset: inset("leftEdge", "dark")? }),
            rule(["disabled"], pale),
        ],
    };
    let within = |scheme: &str| {
        let side = inset("leftEdge", scheme)?;
        Ok::<_, String>(obj! { left: side, right: side, bottom: inset("bottomEdge", scheme)? })
    };
    let paint = |suffix: &str| {
        obj! {
            background: format!("$calendarBottom{suffix}"), boxShadow: format!("0px -0.5px 0px 0px $calendarFoot{suffix}"),
        }
    };
    let foot = obj! {
        name: "foot",
        style: obj! { position: "absolute", _: within("light")?, height: 0.5, _: paint("") },
        when: [rule(["scheme:dark"], within("dark")?), rule(["disabled"], paint("Disabled"))],
    };
    let small = obj! { fontSize: 10, lineHeight: "normal" };
    let weekday = obj! { _: cell_style(), height: 13, fontWeight: 700, color: "$secondaryLabel" };
    let weekday = |only: &str| obj! { name: "weekday", style: &weekday, only: [only] };
    let weekdays = obj! {
        name: "weekdays",
        style: obj! { _: &small, position: "absolute", left: MARGIN, top: 23, width: 7. * COLUMN },
        parts: [
            obj! { _: weekday("slot:weekdays"), repeat: "slot:weekdays", slot: "item" },
            obj! { _: weekday("!slot:weekdays"), repeat: 7, texts: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] },
        ],
    };
    let line_style = obj! {
        position: "absolute", left: line.x, top: line.y, width: line.width, height: line.height,
        background: f.color_of("calendarLine", MONTH, "line")?,
    };
    let weeks = obj! { _: small, position: "absolute", left: 0, top: line.y + line.height };
    Ok(obj! {
        source: "datePicker",
        defaults: obj! { firstWeekday: 0 },
        open: [
            obj! { if: ["!slot:month"], what: "The month to show is not known" },
            obj! { if: ["variant:clock"], what: "The clock beside the month" },
            obj! { if: ["has:range-end"], what: "The days of the next month in a range that goes on there" },
            obj! { if: ["has:today"], what: "The blue number of today, which the host's fixed dates never show" },
        ],
        root: obj! {
            name: "month",
            source: "measured",
            style: obj! {
                position: "relative", direction: "column", width: size.n("width")?, height: size.n("height")?, color: "$label",
            },
            parts: arr![
                page,
                foot,
                Each(head(f)?),
                weekdays,
                obj! { name: "line", style: line_style },
                obj! { name: "weeks", style: weeks, parts: [days(f)?] },
            ],
        },
    })
}
