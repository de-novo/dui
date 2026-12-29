//! The ways to choose a date: a dialog with one month, the page of months for a range, and the
//! fields of both to type into (`MaterialDatePicker`).
use super::*;
use windows::*;

const ONE: &str = "date-picker";
const RANGE: &str = "date-picker.range";
const RANGES: &str = "variant:range|range-input";
const NO_RANGES: &str = "!variant:range|range-input";
const TYPED: &str = "variant:input|range-input";
const NOT_TYPED: &str = "!variant:input|range-input";
const YEARS: &str = "variant:years";

/// What a design gives the picker: its ground, the colors of its texts and the kind of its
/// fields. `header` is the ground behind the title, if it has one of its own; it covers the
/// upper corners, so `corner` tells what they are. `arrow` is how far the arrows of the months
/// stand before the middle of their buttons.
pub(in super::super) struct Design {
    pub(in super::super) ground: &'static str,
    pub(in super::super) header: Option<&'static str>,
    /// The color of the title, and whether it is in capitals.
    pub(in super::super) title: (&'static str, bool),
    pub(in super::super) quiet: &'static str,
    pub(in super::super) weekday: &'static str,
    pub(in super::super) day: &'static str,
    pub(in super::super) year: &'static str,
    pub(in super::super) this_year: &'static str,
    pub(in super::super) bar: &'static str,
    pub(in super::super) line: &'static str,
    pub(in super::super) field: Option<&'static str>,
    pub(in super::super) corner: Option<f64>,
    pub(in super::super) arrow: f64,
    /// The highlights of the buttons at the month, and their corners.
    pub(in super::super) touched: (Inks, f64),
}
pub(super) fn material3() -> Design {
    let (quiet, ink, accent) = ("$onSurfaceVariant", "$onSurface", "$primary");
    Design {
        ground: "$surfaceContainerHigh",
        header: None,
        title: (quiet, false),
        quiet,
        weekday: ink,
        day: ink,
        year: quiet,
        this_year: accent,
        bar: "$secondaryContainer",
        line: ink,
        field: Some("outlined"),
        corner: None,
        arrow: 0.,
        touched: (inks(accent, [0.08, 0.09, 0.1], accent), ROUND),
    }
}
/// The button at the title has the highlight of the framework, which reaches 20dp around it.
const HEADER: f64 = 40.;
const COLUMNS: i32 = 7;
/// The share of a column, cut so that seven of them never need more than there is.
fn column() -> f64 {
    (1_000_000. / f64::from(COLUMNS)).floor() / 10000.
}

/// The circle of a chosen day. It stands in the middle of its cell.
fn mark(facts: Facts, id: &str) -> Outcome {
    Ok(facts.run(id, "row", "$primary")?.need("length"))
}

/// The days of a month in seven columns with the circle of a chosen day and the bar of a range.
/// The names of the numbers of the month begin with `prefix`.
fn days(window: &Window, design: &Design, cell: Js, circle: Js, prefix: &str) -> Outcome {
    let named = |name: &str| format!("{prefix}{name}");
    let (index, end) = (named("index"), named("range-end"));
    let high = as_number(cell);
    let room = (high - as_number(circle)) / 2.;
    window.ink("10", "$onPrimary")?;
    let chosen = js!({ background: "$primary", color: "$onPrimary" });
    let font = without(window.font("11", design.day, false)?, &["color"]);
    let start = js!({ times: named("firstWeekday"), percent: column() });
    let bar = js!({
        name: "bar",
        only: [format!("has:{end}"), format!("!before:{index}"), format!("!after:{end}")],
        style: {
            position: "absolute",
            top: room,
            height: circle,
            left: 0,
            right: 0,
            background: design.bar,
        },
        when: [
            on!([format!("current:{index}")], { left: "50%" }),
            on!([format!("current:{end}")], { right: "50%" }),
        ],
    });
    let number = js!({
        name: "number",
        style: { ..centred(), ..font, square: circle, borderRadius: ROUND, color: design.day },
        when: [
            rule(js!([format!("current:{index}")]), chosen),
            rule(js!([format!("has:{end}"), format!("current:{end}")]), chosen),
        ],
        text: "{n}",
    });
    Ok(js!({
        name: "days",
        style: { width: "fill", wrap: "wrap", alignContent: "start", height: high * 6. },
        parts: [
            {
                name: "day",
                style: { ..centred(), width: format!("{}%", shown(column())), height: cell },
                when: [on!(["first"], { marginStart: start })],
                repeat: named("days"),
                parts: [bar, number],
            },
        ],
    }))
}

/// The names of the days of a week, at the width of the days below them.
fn weekdays(window: &Window, design: &Design) -> Outcome {
    let frame = Frame::of(window.named("mtrl_calendar_days_of_week")?);
    let day = js!({
        name: "weekday",
        style: {
            ..centred(),
            width: format!("{}%", shown(column())),
            height: frame.height,
            ..window.font("W", design.weekday, false)?,
        },
    });
    let names = ["S", "M", "T", "W", "T", "F", "S"].map(text);
    Ok(js!({
        name: "weekdays",
        style: {
            position: "absolute",
            left: frame.x,
            right: frame.x,
            top: frame.y,
            height: frame.height,
        },
        parts: [
            { ..day, only: ["!slot:weekdays"], repeat: COLUMNS, texts: list(&names) },
            { ..day, only: ["slot:weekdays"], repeat: "slot:weekdays", slot: "item" },
        ],
    }))
}

/// The ground behind the title, over the whole width.
fn behind(window: &Window, color: Option<&str>) -> Outcome {
    let Some(color) = color else {
        return Ok(array());
    };
    let header = found(window.nodes()?, |one| {
        let id = one.need("id");
        !absent(id) && string_value(id).ends_with("header")
    });
    let height = header.need("frame").need("height");
    if as_number(height) >= number(window.frame, "height") {
        return fail(&format!("{} has no header", window.id));
    }
    let style = js!({
        position: "absolute",
        left: 0,
        right: 0,
        top: 0,
        height: height,
        background: color,
    });
    Ok(js!([{ name: "header", style: style }]))
}

/// The title and the chosen date, with the button that changes the way to choose it.
fn head(window: &Window, design: &Design, title: &str, headline: &str, fallback: &str) -> Outcome {
    let (ink, upper) = design.title;
    let toggle = window.named("mtrl_picker_header_toggle")?;
    let words = window.text(title, ink, NONE, upper)?;
    let button = |glyph, only: &str| {
        let one = window.picture("toggle", toggle, glyph, ink, Edge::Right, 0.);
        js!({ ..one, only: [only] })
    };
    let room = (number(toggle, "width") - HEADER) / 2.;
    let circle = Frame {
        x: numeric(number(toggle, "x") + room),
        y: numeric(number(toggle, "y") + room),
        width: numeric(HEADER),
        height: numeric(HEADER),
    };
    let colors = ["$rowHovered", "$rowPressed", "$rowFocused"].map(str::to_owned);
    let date = window.text(headline, ink, NONE, false)?;
    Ok(js!([
        window.highlight("toggle", circle, &colors, ROUND, Edge::Right),
        { ..words, name: "title", only: ["!slot:title"], text: title },
        { ..words, name: "title", only: ["slot:title"], slot: "title" },
        { ..date, name: "headline", slot: "headline", text: fallback },
        button("materialEdit", NOT_TYPED),
        button("materialCalendar", TYPED),
    ]))
}

/// The name of the month, which opens the list of the years.
fn month_name(window: &Window, design: &Design) -> Outcome {
    let name = window.named("month_navigation_fragment_toggle")?;
    let words = window.place("January 2025")?;
    let (gap, arrow) = (4., 24.);
    let (colors, corner) = &design.touched;
    let (left, x) = (number(words, "x"), number(name, "x"));
    let end = left + number(words, "width") + gap + arrow;
    let highlight = window.highlight("month", Frame::of(name), colors, *corner, Edge::Left);
    Ok(js!({
        name: "month-row",
        style: {
            alignItems: "center",
            gap: gap,
            position: "absolute",
            left: words.need("x"),
            top: name.need("y"),
            height: name.need("height"),
            color: design.quiet,
        },
        parts: [
            {
                ..highlight,
                style: {
                    position: "absolute",
                    top: 0,
                    bottom: 0,
                    left: x - left,
                    right: end - x - number(name, "width"),
                    borderRadius: *corner,
                },
            },
            {
                name: "month",
                style: window.font("January 2025", design.quiet, design.title.1)?,
                slot: "month",
            },
            { name: "years", style: { square: arrow }, glyph: "dropDown" },
        ],
    }))
}

/// The arrows and the name of the month over one month.
fn month(facts: Facts, window: &Window, design: &Design) -> Outcome {
    let grid = window.named("month_grid")?;
    let cell = window.view("MaterialTextView", 2)?.need("height");
    let previous = window.named("month_navigation_previous")?;
    let next = window.named("month_navigation_next")?;
    let (colors, corner) = &design.touched;
    window.touched("next", colors, design.ground)?;
    window.touched("month", colors, design.ground)?;
    let highlight =
        |name, frame| window.highlight(name, Frame::of(frame), colors, *corner, Edge::Right);
    let arrow = |name, frame, glyph| {
        window.picture(name, frame, glyph, design.quiet, Edge::Right, design.arrow)
    };
    Ok(js!([
        month_name(window, design)?,
        highlight("previous", previous),
        highlight("next", next),
        arrow("previous", previous, "materialChevronLeft"),
        arrow("next", next, "materialChevronRight"),
        weekdays(window, design)?,
        {
            name: "calendar",
            style: {
                position: "absolute",
                left: grid.need("x"),
                right: grid.need("x"),
                top: grid.need("y"),
            },
            parts: [days(window, design, cell, mark(facts, ONE)?, "")?],
        },
    ]))
}

/// The years in three columns, from the row of the chosen one on: a list over the calendar.
fn years(facts: Facts, window: &Window, design: &Design) -> Outcome {
    let list = window.named("mtrl_calendar_year_selector_frame")?;
    let year = |index| window.view("MaterialTextView", index);
    let (first, _, third, fourth) = (year(2)?, year(3)?, year(4)?, year(5)?);
    // The pixels at the round ends of the mark are painted partly.
    let run = facts.run("date-picker.years", "chosen", "$primary")?;
    let from = number(run, "start") - number(third, "x");
    let room = as_number(agrees(8, from, "the room around the mark of a year")?);
    let width = number(third, "width");
    agrees(
        width - 2. * room,
        number(run, "length") + 1.,
        "the width of the mark of a year",
    )?;
    let font = without(window.font("2023", design.year, false)?, &["color"]);
    let row = number(fourth, "y") - number(first, "y");
    let name = month_name(window, design)?;
    window.ink("2026", design.this_year)?;
    window.ink("2025", "$onPrimary")?;
    let number_of = js!({
        name: "number",
        style: {
            ..centred(),
            ..font,
            width: number(first, "width") - 2. * room,
            height: row - 2. * room,
            borderRadius: ROUND,
            color: design.year,
        },
        when: [
            on!(["has:today", "current:today"], {
                border: 1,
                borderColor: design.this_year,
                color: design.this_year,
            }),
            on!(["current:index"], { border: 0, background: "$primary", color: "$onPrimary" }),
        ],
        slot: "item",
    });
    Ok(js!([
        name,
        {
            name: "list",
            style: {
                position: "absolute",
                left: list.need("x"),
                width: number(third, "x") + width - number(first, "x"),
                top: list.need("y"),
                height: list.need("height"),
                overflow: "hidden",
                wrap: "wrap",
                alignContent: "start",
            },
            parts: [
                {
                    name: "year",
                    style: { ..centred(), width: first.need("width"), height: row },
                    repeat: "slot:years",
                    parts: [number_of],
                },
            ],
        },
    ]))
}

/// The months of a range below each other, from the first one on as far as the page reaches.
fn months(facts: Facts, window: &Window, design: &Design) -> Outcome {
    let first = window.view("MaterialCalendarGridView", 0)?;
    let second = window.view("MaterialCalendarGridView", 1)?;
    let list = window.named("mtrl_calendar_months")?;
    let line = window.view("View", 0)?;
    let words = window.place("January 2025")?;
    let cell = window.view("MaterialTextView", 2)?.need("height");
    let (left, top) = (number(list, "x"), number(list, "y"));
    let one = |prefix: &str, from: Js, only: Option<&str>| -> Outcome {
        let out = js!({ name: "calendar" });
        if let Some(only) = only {
            put(out, "only", js!([only]))
        }
        let rest = js!({
            style: { position: "absolute", left: 0, right: 0, top: from },
            parts: [
                {
                    name: "month",
                    style: {
                        position: "absolute",
                        left: number(words, "x") - left,
                        top: number(words, "y") - top,
                        ..window.font("January 2025", design.quiet, false)?,
                    },
                    slot: format!("{prefix}month"),
                },
                {
                    name: "rows",
                    style: { width: "fill", paddingTop: number(first, "y") - top },
                    parts: [days(window, design, cell, mark(facts, RANGE)?, prefix)?],
                },
            ],
        });
        Ok(js!({ ..out, ..rest }))
    };
    let below = number(second, "y") - number(first, "y");
    Ok(js!([
        weekdays(window, design)?,
        {
            name: "line",
            style: {
                position: "absolute",
                left: line.need("x"),
                right: line.need("x"),
                top: line.need("y"),
                height: line.need("height"),
                background: design.line,
            },
        },
        {
            name: "months",
            style: {
                position: "absolute",
                left: list.need("x"),
                right: list.need("x"),
                top: list.need("y"),
                bottom: 0,
                overflow: "hidden",
            },
            parts: [
                one("", numeric(0.), None)?,
                one("next-", numeric(below), Some("has:next-days"))?,
            ],
        },
    ]))
}

/// The fields to type the dates into.
fn fields(window: &Window, variant: Option<&str>, names: &[(&str, &str)]) -> Outcome {
    let out = array();
    for (index, &(label, slot)) in (0..).zip(names) {
        let frame = window.view("TextInputLayout", index)?;
        let field = js!({ kind: "text-field" });
        if let Some(variant) = variant {
            put(field, "variant", text(variant))
        }
        assign(
            field,
            js!({ slots: { text: slot }, texts: { label: label } }),
        );
        let place = js!({
            position: "absolute",
            left: frame.need("x"),
            right: frame.need("x"),
            top: frame.need("y"),
        });
        append(
            out,
            js!({
                name: "field",
                style: place,
                parts: [{ name: "box", style: { grow: 1 }, use: field }],
            }),
        )
    }
    Ok(out)
}

fn actions(window: &Window) -> Outcome {
    Ok(js!([
        ..window.action("cancel", "cancel_button", "Cancel", None, None)?,
        ..window.action("confirm", "confirm_button", "OK", Some("has:index"), None)?,
    ]))
}

pub(in super::super) fn date_picker(facts: Facts, design: &Design) -> Outcome {
    let one = &Window::new(facts, ONE)?;
    let input = &Window::new(facts, "date-picker.input")?;
    let chosen = &Window::new(facts, "date-picker.years")?;
    let range = &Window::new(facts, RANGE)?;
    let both = &Window::new(facts, "date-picker.range-input")?;
    let (header, ink) = (design.header, design.title.0);
    let page = both.view("FragmentContainerView", 0)?;
    let style = js!({
        width: one.frame.need("width"),
        height: one.frame.need("height"),
        ..ground(facts, ONE, design.ground, design.corner)?,
    });
    let when = js!([
        on!(["variant:input"], { height: input.frame.need("height") }),
        // The picker of a range is a page of a phone, not a window over it.
        on!([RANGES], {
            width: "fill",
            minWidth: range.frame.need("width"),
            height: "fill",
            minHeight: number(page, "y") + number(page, "height"),
            borderRadius: 0,
            elevation: 0,
        }),
    ]);
    let title = js!([
        ..behind(one, header)?,
        ..head(one, design, "Select Date", "Jan 10, 2025", "Selected date")?,
    ]);
    let list = js!([..years(facts, chosen, design)?, ..actions(chosen)?]);
    let calendar = js!([..month(facts, one, design)?, ..actions(one)?]);
    let field = js!([
        ..fields(input, design.field, &[("Date", "text")])?,
        ..actions(input)?,
    ]);
    let save = range.action(
        "confirm",
        "confirm_button",
        "Save",
        Some("has:index"),
        header.map(|_| ink),
    );
    let close = range.named("cancel_button")?;
    let headline = "Jan 10 – Jan 16, 2025";
    let page = js!([
        ..behind(range, header)?,
        range.picture("close", close, "materialClose", ink, Edge::Left, 0.),
        ..save?,
        ..head(
            range,
            design,
            "Select Range",
            headline,
            "Start date – End date"
        )?,
    ]);
    let ends = [("Start date", "text"), ("End date", "text-end")];
    Ok(js!({
        source: "measured",
        defaults: { firstWeekday: 0, days: 30 },
        open: [
            { if: ["!slot:month", NOT_TYPED], what: "The month to show is not known" },
            { if: ["variant:range"], what: "The months after the second one" },
        ],
        root: {
            name: "picker",
            style: style,
            when: when,
            parts: [
                ..formed(&[NO_RANGES], title),
                ..formed(&[YEARS], list),
                ..formed(&[NO_RANGES, NOT_TYPED, "!variant:years"], calendar),
                ..formed(&["variant:input"], field),
                ..formed(&[RANGES], page),
                ..formed(&["variant:range"], months(facts, range, design)?),
                ..formed(&["variant:range-input"], fields(both, design.field, &ends)?),
            ],
        },
    }))
}
