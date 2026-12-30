//! The ways to choose a date in the `compose` look: a calendar for one day or for a range, and
//! the fields to type the dates into (`DatePicker`, `DateRangePicker`), under one kind of head.
use super::*;

const RANGE: &str = "variant:range|range-input";
const INPUT: &str = "variant:input|range-input";
const PICKER: &str = "date-picker-compose";
const RANGE_PICKER: &str = "date-picker.range-compose";

const COLUMNS: i32 = 7;
/// The width of a column in percent of all, cut so that seven of them never need more.
fn column() -> f64 {
    (1e7 / f64::from(COLUMNS)).floor() / 1e5
}
/// A text also stands in the middle of the whole pixels it takes.
fn middled() -> Js {
    js!({ ..centred(), textAlign: "center" })
}
const ICON: i32 = 24;
/// The circle of a chosen day and the bar of a range in its cell, and the line under the head
/// (date-picker.range-compose-dark@2x, column 760; date-picker-compose-dark@2x, column 20).
const MARK: f64 = 40.;
const LINE: f64 = 1.;

/// The room beside the weeks, and over and under the name of a day in its cell.
const SIDE: f64 = 12.;
const MONTH: &str = "January 2025";
const NEXT_MONTH: &str = "February 2025";
/// How an empty field with the focus says a date is written, in the host's American English.
const DATE_PATTERN: &str = "MM/DD/YYYY";
/// The room over the arrows to the other months, under the line of the head.
const ABOVE: f64 = 8.;

/// Where a case has a text, a button or a day.
struct Places<'a> {
    look: Look<'a>,
    id: &'static str,
    frame: Js,
    buttons: Vec<Js>,
}
impl<'a> Places<'a> {
    fn new(look: Look<'a>, id: &'static str) -> Self {
        let described = look.case(id).need("parts").need("described");
        let buttons = each(described, "filter")
            .filter(|&one| equal(one.need("role"), text("Button")) && !truth(one.need("text")))
            .map(|one| one.need("frame"))
            .collect();
        Self {
            look,
            id,
            frame: look.whole(id),
            buttons,
        }
    }
    fn button(&self, at: usize) -> Js {
        self.buttons.get(at).copied().unwrap_or(NONE)
    }
    fn text(&self, words: &str) -> Outcome {
        Ok(self.look.saying(self.id, words)?.need("frame"))
    }
    /// The first day of the month.
    fn day(&self) -> Outcome {
        let found = self.look.described(self.id, |one| {
            let words = one.need("text");
            !absent(words) && {
                need(words, "includes");
                string_value(words).contains("January 1,")
            }
        })?;
        Ok(found.need("frame"))
    }
    fn typed(&self, words: &str) -> Result<Typed, Js> {
        self.look
            .styled(self.look.saying(self.id, words)?.need("style"))
    }
    fn paint(&self, name: &str) -> Outcome {
        self.look.color(PICKER, name)
    }
}

fn icon_button(name: &str, size: Js, glyph: &str, color: Js) -> Js {
    js!({
        name: name,
        style: { ..middled(), square: size, color: color },
        parts: [{ name: "i", style: { square: ICON }, glyph: glyph }],
    })
}

struct Head {
    only: String,
    height: f64,
    /// The titles of the picker, each with the condition it shows under.
    titles: &'static [(&'static str, &'static str)],
    gap: f64,
    dates: Js,
}
/// The head: the title, and under it the chosen dates with the button that changes the way to
/// choose them. Its line is part of its height.
fn head(place: &Places, head: Head, out: Js) -> Result<(), Js> {
    let Head {
        only,
        height,
        titles,
        gap,
        dates,
    } = head;
    let first = titles[0].0;
    let title = place.text(first)?;
    let toggle = place.button(0);
    let small = place.typed(first)?;
    let big = place.typed("Jan 10, 2025")?;
    let end = number(place.frame, "width") - number(toggle, "x") - number(toggle, "width");
    let words = array();
    for (words_of, when) in titles {
        let only = array();
        if !when.is_empty() {
            append(only, text(when))
        }
        append(only, text("!slot:title"));
        append(words, js!({ name: "words", only: only, text: *words_of }))
    }
    append(words, js!({ name: "own", slot: "title" }));
    let below = number(toggle, "y") - number(title, "y") - number(title, "height");
    let toggles = array();
    for (glyph, when) in [
        ("edit", format!("!{INPUT}")),
        ("composeCalendar", INPUT.to_owned()),
    ] {
        let one = icon_button(
            "toggle",
            toggle.need("width"),
            glyph,
            place.paint("navigation")?,
        );
        put(one, "only", js!([when, "!is:mode-toggle=0"]));
        append(toggles, one)
    }
    append(
        out,
        js!({
            name: "head",
            only: [only.as_str()],
            style: {
                direction: "column",
                height: height - LINE,
                paddingStart: title.need("x"),
                paddingEnd: end,
                paddingTop: title.need("y"),
            },
            parts: [
                {
                    name: "title",
                    type: small.kind,
                    style: {
                        ..small.style,
                        height: title.need("height"),
                        color: place.paint("title")?,
                    },
                    parts: words,
                },
                {
                    name: "dates",
                    style: {
                        alignItems: "center",
                        height: toggle.need("height"),
                        marginTop: below,
                    },
                    parts: [
                        {
                            name: "headline",
                            type: big.kind,
                            style: { ..big.style, gap: gap, color: place.paint("headline")? },
                            parts: dates,
                        },
                        { name: "space", style: { grow: 1 } },
                        ..toggles,
                    ],
                },
            ],
        }),
    );
    append(
        out,
        js!({
            name: "line",
            only: [only],
            style: { height: LINE, background: place.paint("divider")? },
        }),
    );
    Ok(())
}

/// The names of the numbers of a month: its days, the chosen one, the end of a range, the column
/// its first day is in, the present day and the days that the app does not allow. The parts of
/// its days, the mark and the bar behind it, have names of their own too: an app that dresses
/// a day by its state must not reach the same day of the other month.
#[derive(Clone, Copy)]
struct Names(&'static str);
impl Names {
    fn of(self, name: &str) -> String {
        format!("{}{name}", self.0)
    }
}

/// The bar of a range in the cell of a day: whole inside the range, half at its ends, and at
/// both ends of a week up to the edge of the calendar. The room beside a week is half of what
/// is between two days.
fn bar(color: Js, cell: f64, names: Names) -> Js {
    let (index, end) = (names.of("index"), names.of("range-end"));
    let first = names.of("firstWeekday");
    let outside = || middle_of(-50., cell / 2.);
    js!({
        name: names.of("bar"),
        only: [format!("has:{end}"), format!("!before:{index}"), format!("!after:{end}")],
        style: {
            position: "absolute",
            top: (cell - MARK) / 2.,
            height: MARK,
            left: 0,
            right: 0,
            background: color,
        },
        when: [
            on!([format!("column:{first}/7=0")], { left: outside() }),
            on!([format!("column:{first}/7={}", COLUMNS - 1)], { right: outside() }),
            on!([format!("current:{index}")], { left: "50%" }),
            on!([format!("current:{end}")], { right: "50%" }),
        ],
    })
}

/// The names of the days of a week and the days of a month in seven columns, which share the
/// width as `Arrangement.SpaceEvenly` does.
struct Columns {
    weekdays: Js,
    days: Js,
}
fn columns(place: &Places, height: Js, names: Names) -> Result<Columns, Js> {
    let paint = |name: &str| place.paint(name);
    let (index, end) = (names.of("index"), names.of("range-end"));
    let (first, today) = (names.of("firstWeekday"), names.of("today"));
    let closed = format!("current:{}", names.of("closed"));
    let Typed { kind, style, .. } = place.typed("W")?;
    let cell = || js!({ ..middled(), width: format!("{}%", shown(column())), height: height });
    let weekday_color = paint("weekday")?;
    let weekday = |more: Js| {
        js!({
            name: "weekday",
            type: kind,
            style: { ..cell(), ..style, color: weekday_color },
            ..more,
        })
    };
    let ends = || {
        [
            js!([format!("current:{index}")]),
            js!([format!("has:{end}"), format!("current:{end}")]),
        ]
    };
    let paints = js!([
        on!([format!("current:{today}")], {
            color: paint("today")?,
            border: LINE,
            borderColor: paint("todayBorder")?,
        }),
        on!([format!("has:{end}"), format!("after:{index}"), format!("before:{end}")], {
            color: paint("range")?,
        }),
        on!([closed.as_str()], { color: paint("disabledDay")? }),
    ]);
    for when in ends() {
        let style = js!({
            background: paint("selectedDayContainer")?,
            color: paint("selectedDay")?,
            border: 0,
        });
        append(paints, rule(when, style))
    }
    for when in ends() {
        let style = js!({
            background: paint("disabledSelectedDayContainer")?,
            color: paint("disabledSelectedDay")?,
        });
        append(paints, rule(js!([..when, closed.as_str()]), style))
    }
    let day = js!({
        name: "day",
        style: cell(),
        when: [on!(["first"], { marginStart: { times: first, percent: column() } })],
        repeat: names.of("days"),
        parts: [
            bar(paint("rangeContainer")?, as_number(height), names),
            {
                name: names.of("number"),
                type: kind,
                style: {
                    ..middled(),
                    ..style,
                    square: MARK,
                    borderRadius: MARK / 2.,
                    color: paint("day")?,
                },
                when: paints,
                text: "{n}",
            },
        ],
    });
    // Every column has as much room on both sides as half of what is between two of them, so the
    // rows grow by fourteen halves and the room beside them by one each.
    let beside = |at: &str| js!({ name: at, style: { grow: 1, flexBasis: 0 } });
    let evenly = |name: &str, style: Js, parts: Js| {
        js!({
            name: name,
            style: { width: "fill" },
            parts: [
                beside("start"),
                {
                    name: "rows",
                    style: {
                        grow: COLUMNS * 2,
                        flexBasis: f64::from(COLUMNS) * as_number(height),
                        minWidth: 0,
                        ..style,
                    },
                    parts: parts,
                },
                beside("end"),
            ],
        })
    };
    let given = js!({ only: ["slot:weekdays"], repeat: "slot:weekdays", slot: "item" });
    let own = js!({
        only: ["!slot:weekdays"],
        repeat: COLUMNS,
        texts: ["S", "M", "T", "W", "T", "F", "S"],
    });
    let rows = js!({
        wrap: "wrap",
        alignContent: "start",
        minHeight: as_number(height) * 6.,
    });
    Ok(Columns {
        weekdays: evenly("weekdays", fresh(), js!([weekday(own), weekday(given)])),
        days: evenly("days", rows, js!([day])),
    })
}

/// The calendar of one month, with the arrows to the others.
fn month(place: &Places, head_height: f64, out: Js) -> Result<(), Js> {
    let label = place.text(MONTH)?;
    let (previous, next) = (place.button(2), place.button(3));
    let cell = place.day()?.need("height");
    let Columns { weekdays, days } = columns(place, cell, Names(""))?;
    let Typed { kind, style, .. } = place.typed(MONTH)?;
    let only = || js!([format!("!{RANGE}"), format!("!{INPUT}")]);
    let end = number(place.frame, "width") - number(next, "x") - number(next, "width");
    let gap = number(next, "x") - number(previous, "x") - number(previous, "width");
    append(
        out,
        js!({
            name: "month-row",
            style: {
                alignItems: "center",
                height: number(place.text("S")?, "y") - SIDE - head_height,
                paddingStart: label.need("x"),
                paddingEnd: end,
                gap: gap,
            },
            parts: [
                {
                    name: "month",
                    type: kind,
                    style: { ..style, color: place.paint("subhead")? },
                    slot: "month",
                },
                { name: "years", style: { square: ICON }, glyph: "dropDown" },
                { name: "space", style: { grow: 1 } },
                icon_button(
                    "previous",
                    previous.need("width"),
                    "chevronLeft",
                    place.paint("navigation")?,
                ),
                icon_button("next", next.need("width"), "chevronRight", place.paint("navigation")?),
            ],
            only: only(),
        }),
    );
    append(
        out,
        js!({
            name: "calendar",
            style: { direction: "column", paddingX: SIDE },
            parts: [weekdays, days],
            only: only(),
        }),
    );
    Ok(())
}

/// The months of a range one below the other, as far as the picker reaches: it is as high as
/// the first one unless the application says otherwise. The second one is in its place from
/// the start of the list.
fn months(place: &Places, head_height: f64, out: Js) -> Result<(), Js> {
    let label = place.text(MONTH)?;
    let day = place.day()?;
    let cell = day.need("height");
    let Typed { kind, style, .. } = place.typed(MONTH)?;
    let top = head_height + as_number(cell);
    let label_y = number(label, "y");
    let below = number(day, "y") - label_y - number(label, "height");
    let month = |prefix: &'static str| -> Outcome {
        Ok(js!([
            {
                name: "month",
                type: kind,
                style: {
                    ..style,
                    color: place.paint("subhead")?,
                    paddingStart: label.need("x"),
                    paddingTop: label_y - top,
                    paddingBottom: below,
                },
                slot: format!("{prefix}month"),
            },
            {
                name: "calendar",
                style: { paddingX: SIDE },
                parts: [columns(place, cell, Names(prefix))?.days],
            },
        ]))
    };
    let next = js!({
        name: "next",
        only: ["has:next-days"],
        style: {
            position: "absolute",
            left: 0,
            right: 0,
            top: number(place.text(NEXT_MONTH)?, "y") - label_y,
            direction: "column",
        },
        parts: month("next-")?,
    });
    append(
        out,
        js!({
            name: "week",
            style: { paddingX: SIDE },
            parts: [columns(place, cell, Names(""))?.weekdays],
            only: ["variant:range"],
        }),
    );
    append(
        out,
        js!({
            name: "months",
            style: { direction: "column", grow: 1, overflow: "hidden" },
            parts: [..month("")?, next],
            only: ["variant:range"],
        }),
    );
    Ok(())
}

struct Field {
    words: &'static str,
    label: &'static str,
    slot: &'static str,
}
/// The outlined fields to type the dates into. The first takes the focus as soon as the picker
/// is there, and an empty one with the focus says how to write a date.
fn fields(place: &Places, head_height: f64, only: &str, names: &[Field]) -> Outcome {
    let (parts, mut boxes) = (array(), Vec::new());
    for (at, Field { words, label, slot }) in names.iter().enumerate() {
        boxes.push(place.text(words)?);
        let used = js!({
            kind: "text-field",
            variant: "outlined",
            slots: { text: *slot },
            numbers: { date: 1 },
        });
        if at == 0 {
            put(used, "state", js!(["focused"]));
            put(
                used,
                "texts",
                js!({ label: *label, placeholder: DATE_PATTERN }),
            )
        } else {
            put(used, "texts", js!({ label: *label }))
        }
        append(
            parts,
            js!({
                name: *slot,
                style: { grow: 1, flexBasis: 0, minWidth: 0 },
                use: used,
            }),
        )
    }
    let (first, last) = (boxes[0], boxes[boxes.len() - 1]);
    let gap = if boxes.len() > 1 {
        number(last, "x") - number(first, "x") - number(first, "width")
    } else {
        0.
    };
    Ok(js!({
        name: "fields",
        only: [only],
        style: {
            gap: gap,
            paddingX: first.need("x"),
            paddingTop: number(first, "y") - head_height,
            height: number(place.frame, "height") - head_height,
            alignItems: "start",
        },
        parts: parts,
    }))
}

pub(super) fn date_picker(look: Look) -> Outcome {
    let one = Places::new(look, PICKER);
    let range = Places::new(look, RANGE_PICKER);
    let input = Places::new(look, "date-picker.input-compose");
    let range_input = Places::new(look, "date-picker.range-input-compose");
    let (start, dash) = (range.text("Jan 10, 2025")?, range.text("-")?);
    // The head ends with its line, a row of the month above the names of the days.
    let one_height = number(one.button(2), "y") - ABOVE;
    let range_height = number(range.text("W")?, "y") - SIDE;
    // A picker is at least as wide as the dialog for it.
    let width = look.whole("dialog.date-picker-compose").need("width");
    let parts = array();
    let entered = |only: String, words: &str| js!({ name: "date", only: [only], slot: "headline", text: words });
    head(
        &one,
        Head {
            only: format!("!{RANGE}"),
            height: one_height,
            titles: &[("Select date", "")],
            gap: 0.,
            dates: js!([
                entered(format!("!{INPUT}"), "Selected date"),
                entered(INPUT.to_owned(), "Entered date"),
            ]),
        },
        parts,
    )?;
    head(
        &range,
        Head {
            only: RANGE.to_owned(),
            height: range_height,
            titles: &[
                ("Select dates", "!variant:input|range-input"),
                ("Enter dates", INPUT),
            ],
            gap: number(dash, "x") - number(start, "x") - number(start, "width"),
            dates: js!([
                { name: "start", slot: "headline", text: "Start date" },
                { name: "dash", style: { minWidth: dash.need("width") }, text: "-" },
                { name: "end", slot: "headline-end", text: "End date" },
            ]),
        },
        parts,
    )?;
    let (background, color) = (one.paint("container")?, one.paint("day")?);
    month(&one, one_height, parts)?;
    months(&range, range_height, parts)?;
    let day = |words, label, slot| Field { words, label, slot };
    let single = [day("01/10/2025", "Date", "text")];
    append(parts, fields(&input, one_height, "variant:input", &single)?);
    let both = [
        day("01/10/2025", "Start date", "text"),
        day("01/16/2025", "End date", "text-end"),
    ];
    append(
        parts,
        fields(&range_input, range_height, "variant:range-input", &both)?,
    );
    Ok(js!({
        source: "measured",
        defaults: { firstWeekday: 0, days: 30, index: -1 },
        open: [
            { if: ["!slot:month", format!("!{INPUT}")], what: "The month to show is not known" },
            { if: ["variant:range"], what: "The months after the second one" },
        ],
        root: {
            name: "picker",
            style: {
                direction: "column",
                width: "fill",
                minWidth: width,
                background: background,
                color: color,
            },
            parts: parts,
        },
    }))
}
