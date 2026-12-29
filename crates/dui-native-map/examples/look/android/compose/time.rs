//! The ways to choose a time in the `compose` look: the dial (`TimePicker`), the two fields to
//! type into (`TimeInput`) and the two columns to scroll (`TimeScroll`). All three write the
//! hour, a colon and the minute in a row, and beside them the half of the day.
use super::dial::{Spot, Turn, selector};
use super::shapes::caret;
use super::*;

const HALF: &str = "!variant:twenty-four";
const FULL: &str = "variant:twenty-four";
/// The minutes are being chosen, not the hours.
const MINUTES: &str = "is:minute-dial=1";
const HOURS: &str = "!is:minute-dial=1";
/// The dial stands beside the time.
const WIDE: &str = "is:horizontal=1";

/// Corners the pictures show and `TimePickerDefaults` names only as shapes
/// (time-picker-compose-light@2x, time-scroll-compose-light@2x): of a field, of the chosen
/// half of the day, and of a column to scroll. The other half has round ends.
const FIELD_CORNER: i32 = 8;
const CHOSEN_CORNER: i32 = 12;
const COLUMN_CORNER: i32 = 16;

/// What the builders of the kinds read: a color of the kind, a text style, and where the row of
/// the time has its parts.
#[derive(Clone, Copy)]
struct Reader<'a> {
    look: Look<'a>,
    id: &'a str,
}
impl Reader<'_> {
    fn paint(self, name: &str) -> Outcome {
        self.look.color(self.id, name)
    }
    fn typed(self, words: &str) -> Result<Typed, Js> {
        let said = self.look.saying(self.id, words)?;
        self.look.styled(said.need("style"))
    }
    fn frame(self, words: &str) -> Outcome {
        Ok(self.look.saying(self.id, words)?.need("frame"))
    }
    fn line_height(self, words: &str) -> Outcome {
        let said = self.look.saying(self.id, words)?;
        Ok(said.need("style").need("lineHeight"))
    }
}

/// The box of the part of a role that comes after `at` others.
fn box_at(look: Look, id: &str, role: &str, at: u32) -> Outcome {
    let boxes = kept(look.parts(id, "described"), |one| {
        equal(one.need("role"), text(role))
    });
    let found = strict_get(boxes, numeric(f64::from(at)));
    if !truth(found) {
        return fail(&format!("{id} has no {role} {at}"));
    }
    Ok(found.need("frame"))
}

/// One half of the day. It is `chosen` under a condition.
fn half(read: Reader, name: &str, words: &str, area: Js, chosen: &str) -> Outcome {
    let (bold, other) = (read.typed("AM")?, read.typed("PM")?);
    Ok(js!({
        name: name,
        type: other.kind,
        style: {
            ..centred(),
            width: area.need("width"),
            height: area.need("height"),
            ..other.style,
            borderRadius: ROUND,
            background: read.paint("periodContainer")?,
            color: read.paint("periodContent")?,
        },
        when: [on!([chosen], {
            fontWeight: bold.style.need("fontWeight"),
            borderRadius: CHOSEN_CORNER,
            background: read.paint("periodSelectedContainer")?,
            color: read.paint("periodSelectedContent")?,
        })],
        text: words,
    }))
}
struct Halves {
    am: Js,
    pm: Js,
    parts: Js,
}
fn halves(read: Reader, id: &str) -> Result<Halves, Js> {
    let am = box_at(read.look, id, "Checkbox", 0)?;
    let pm = box_at(read.look, id, "Checkbox", 1)?;
    let parts = js!([
        half(read, "am", "AM", am, "!variant:pm")?,
        half(read, "pm", "PM", am, "variant:pm")?,
    ]);
    Ok(Halves { am, pm, parts })
}

/// The two halves of the day, one above the other, beside the minutes that end at `after`.
fn period(read: Reader, after: f64) -> Outcome {
    let Halves { am, pm, parts } = halves(read, read.id)?;
    let gap = number(pm, "y") - number(am, "y") - number(am, "height");
    Ok(js!({
        name: "period",
        only: [HALF],
        style: { direction: "column", gap: gap, marginStart: number(am, "x") - after },
        parts: parts,
    }))
}

/// The two halves of the day beside each other, under the time.
fn wide_time(read: Reader, id: &str, hour: Js, minute: Js) -> Outcome {
    let Halves { am, pm, parts } = halves(read, id)?;
    let above = box_at(read.look, id, "RadioButton", 0)?;
    let gap = number(pm, "x") - number(am, "x") - number(am, "width");
    let top = number(am, "y") - number(above, "y") - number(above, "height");
    Ok(js!({
        name: "display",
        style: { direction: "column" },
        parts: [
            {
                name: "time",
                parts: [
                    field(read, "hour", hour, "09")?,
                    colon(read, number(minute, "x") - number(hour, "width"))?,
                    field(read, "minute", minute, "30")?,
                ],
            },
            {
                name: "period",
                only: [HALF],
                style: { gap: gap, marginTop: top },
                parts: parts,
            },
        ],
        only: [WIDE],
    }))
}

/// The field of the hour or the minute, in two colors: one for the part being chosen.
fn field(read: Reader, name: &str, area: Js, words: &str) -> Outcome {
    let chosen = if name == "minute" { MINUTES } else { HOURS };
    let Typed { kind, style, .. } = read.typed(words)?;
    Ok(js!({
        name: name,
        type: kind,
        style: {
            ..centred(),
            width: area.need("width"),
            height: area.need("height"),
            ..style,
            borderRadius: FIELD_CORNER,
            background: read.paint("timeContainer")?,
            color: read.paint("timeContent")?,
        },
        when: [on!([chosen], {
            background: read.paint("timeSelectedContainer")?,
            color: read.paint("timeSelectedContent")?,
        })],
        slot: name,
    }))
}

/// The colon between the hour and the minute. Its line is not in the middle of the row: the
/// box ends as far under it as the line starts under the top.
fn colon(read: Reader, width: f64) -> Outcome {
    let Typed { kind, style, .. } = read.typed(":")?;
    let frame = read.frame(":")?;
    Ok(js!({
        name: "separator",
        type: kind,
        style: {
            ..centred(),
            width: width,
            height: number(frame, "height") + number(frame, "y") * 2.,
            ..style,
            color: read.paint("timeContent")?,
        },
        text: ":",
    }))
}

const STEPS: u32 = 12;
const TURN: f64 = 30.;

/// A number of the dial in its place.
struct Number {
    words: String,
    spot: Spot,
}
/// The numbers around the dial, measured from its corner.
fn ring(
    look: Look,
    id: &str,
    corner: (f64, f64),
    from: u32,
    words: impl Fn(u32) -> String,
) -> Result<Vec<Number>, Js> {
    (0..STEPS)
        .map(|at| {
            let area = box_at(look, id, "Button", from + at)?;
            Ok(Number {
                words: words(at),
                spot: Spot {
                    x: number(area, "x") - corner.0,
                    y: number(area, "y") - corner.1,
                    width: area.need("width"),
                },
            })
        })
        .collect()
}
/// The numbers in a color, under another name where the disc shows them.
fn labels(out: Js, all: &[Number], color: Js, only: &[&str], name: &str) {
    for Number { words, spot } in all {
        let one = js!({ name: name, type: "bodyLarge" });
        if !only.is_empty() {
            let only: Vec<_> = only.iter().map(|one| text(one)).collect();
            put(one, "only", list(&only))
        }
        append(
            out,
            js!({
                ..one,
                style: {
                    ..centred(),
                    position: "absolute",
                    left: spot.x,
                    top: spot.y,
                    square: spot.width,
                    color: color,
                },
                text: words.as_str(),
            }),
        )
    }
}

struct Dial {
    size: Js,
    top: f64,
    parts: Js,
}
/// The numbers and the selector of the dial for the hours of a half day, for those of a whole
/// day in two rings, and for the minutes.
fn faces(read: Reader) -> Result<Dial, Js> {
    let look = read.look;
    let full = "time-picker.twenty-four-compose";
    let minute = "time-picker-compose-minute30";
    let size = look.whole(full).need("width");
    let middle = as_number(size) / 2.;
    let place = |id: &str| -> Result<(f64, f64), Js> {
        let twelve = box_at(look, id, "Button", 0)?;
        let six = box_at(look, id, "Button", STEPS / 2)?;
        let bottom = number(twelve, "y") + number(six, "y") + number(six, "height");
        Ok((
            number(twelve, "x") + number(twelve, "width") / 2. - middle,
            bottom / 2. - middle,
        ))
    };
    let (content, chosen) = (
        read.paint("dialContent")?,
        read.paint("dialSelectedContent")?,
    );
    let ink = read.paint("selector")?;
    let corner = place(read.id)?;
    let hour = |at: u32| if at == 0 { STEPS } else { at }.to_string();
    let plain = ring(look, read.id, corner, 0, hour)?;
    let of_day = place(full)?;
    let outer = ring(look, full, of_day, 0, |at| at.to_string())?;
    let inner = ring(look, full, of_day, STEPS, |at| (at + STEPS).to_string())?;
    let steps = ring(look, minute, place(minute)?, 0, |at| (at * 5).to_string())?;
    let parts = array();
    let numbers = |all: &[Number], only: &[&str]| labels(parts, all, content, only, "label");
    // The selector over a ring of numbers.
    let select = |only: Js, all: &[Number], turn: Turn| {
        let under = array();
        labels(under, all, chosen, &[], "chosen-label");
        append(parts, selector(ink, only, size, all[0].spot, turn, under))
    };
    let by_hour = Turn::By("hour", TURN);
    numbers(&plain, &[HALF, HOURS]);
    select(js!([HALF, HOURS]), &plain, by_hour);
    numbers(&outer, &[FULL, HOURS]);
    numbers(&inner, &[FULL, HOURS]);
    let only = js!([FULL, HOURS]);
    for one in &inner {
        append(only, text(&format!("!is:hour={}", one.words)))
    }
    select(only, &outer, by_hour);
    let mut turn = 0.;
    for one in &inner {
        let only = js!([FULL, HOURS, format!("is:hour={}", one.words)]);
        select(only, &inner, Turn::Fixed(turn));
        turn += TURN
    }
    numbers(&steps, &[MINUTES]);
    select(js!([MINUTES]), &steps, Turn::By("minute", TURN / 5.));
    Ok(Dial {
        size,
        top: corner.1,
        parts,
    })
}

pub(super) fn picker(look: Look) -> Outcome {
    let id = "time-picker-compose";
    let sideways = "time-picker-compose-horizontal";
    let read = Reader { look, id };
    let hour = box_at(look, id, "RadioButton", 0)?;
    let minute = box_at(look, id, "RadioButton", 1)?;
    let Dial { size, top, parts } = faces(read)?;
    let (whole, wide) = (look.whole(id), look.whole(sideways));
    let end = number(minute, "x") + number(minute, "width");
    let beside = number(wide, "width") - end - as_number(size);
    Ok(js!({
        source: "measured",
        open: [{ if: ["!has:hour"], what: "The hand of the dial; the hour is not known" }],
        root: {
            name: "picker",
            style: {
                direction: "column",
                alignItems: "center",
                width: whole.need("width"),
                height: whole.need("height"),
            },
            when: [
                on!([FULL], { width: size }),
                on!([WIDE], {
                    direction: "row",
                    width: wide.need("width"),
                    height: wide.need("height"),
                    gap: beside,
                }),
            ],
            parts: [
                wide_time(read, sideways, hour, minute)?,
                {
                    name: "time",
                    only: [format!("!{WIDE}")],
                    parts: [
                        field(read, "hour", hour, "09")?,
                        colon(read, number(minute, "x") - number(hour, "width"))?,
                        field(read, "minute", minute, "30")?,
                        period(read, end)?,
                    ],
                },
                {
                    name: "dial",
                    style: {
                        square: size,
                        marginTop: top - number(hour, "height"),
                        borderRadius: ROUND,
                        background: read.paint("dial")?,
                    },
                    when: [on!([WIDE], { marginTop: 0 })],
                    parts: parts,
                },
            ],
        },
    }))
}

/// The fields stand on their labels: this is where the picture has them.
const LABEL_TOP: i32 = 7;
const BORDER: f64 = 2.;
/// The caret is before the hour, this far under the top of the field, and this high
/// (time-input-compose-light@2x, row 47).
const CARET: (f64, f64) = (15.5, 36.5);

fn typed(read: Reader, name: &str, area: Js, words: &str, caption: &str) -> Outcome {
    let one = field(read, name, area, words)?;
    let chosen = strict_get(one.need("when"), numeric(0.));
    restyled(
        chosen,
        js!({ border: BORDER, borderColor: read.paint("timeSelectedBorder")? }),
    );
    let (top, height) = CARET;
    let before = caret(
        read.paint("cursor")?,
        height,
        top - BORDER,
        chosen.need("if"),
    );
    Ok(js!({
        name: format!("{name}-column"),
        style: { direction: "column" },
        parts: [
            { ..without(one, &["slot"]), parts: [before, { name: "digits", slot: name }] },
            {
                name: "caption",
                type: "bodySmall",
                style: { color: "$onSurfaceVariant", marginTop: LABEL_TOP },
                text: caption,
            },
        ],
    }))
}

pub(super) fn input(look: Look) -> Outcome {
    let id = "time-input-compose";
    let read = Reader { look, id };
    let hour = box_at(look, id, "Button", 0)?;
    let minute = box_at(look, id, "RadioButton", 0)?;
    let start = number(minute, "x");
    Ok(js!({
        source: "measured",
        root: {
            name: "input",
            style: { alignItems: "start", height: look.whole(id).need("height") },
            parts: [
                typed(read, "hour", hour, "09", "Hour")?,
                colon(read, start - number(hour, "width"))?,
                typed(read, "minute", minute, "30", "Minute")?,
                period(read, start + number(minute, "width"))?,
            ],
        },
    }))
}

pub(super) fn scroll(look: Look) -> Outcome {
    let id = "time-scroll-compose";
    let read = Reader { look, id };
    let paint = |name: &str| look.paint(id, &["field", "colors", name]);
    let whole = look.whole(id);
    let full = look.whole("time-scroll.twenty-four-compose").need("width");
    let (hour, minute) = (read.frame("09")?, read.frame("30")?);
    // A column is as far from the text on one side as on the other.
    let column = number(hour, "x") * 2. + number(hour, "width");
    let gap = number(minute, "x") - number(hour, "x") - column;
    let line = |slot: &str, words: &str, top: Js, more: Js| -> Outcome {
        let Typed { kind, style, .. } = read.typed(words)?;
        Ok(js!({
            name: slot,
            type: kind,
            style: {
                ..centred(),
                position: "absolute",
                left: 0,
                right: 0,
                top: top,
                height: read.line_height(words)?,
                ..style,
                ..more,
            },
            slot: slot,
        }))
    };
    // The column cuts the value above, whose frame ends where its line does.
    let (above, below) = (read.frame("08")?, read.frame("10")?);
    let before = number(above, "y") + number(above, "height") - as_number(read.line_height("08")?);
    let scroll = |name: &str| -> Outcome {
        let chosen = js!({ color: paint("selectedContent")? });
        Ok(js!({
            name: format!("{name}-column"),
            style: {
                width: column,
                height: whole.need("height"),
                borderRadius: COLUMN_CORNER,
                background: paint("container")?,
                color: paint("content")?,
                overflow: "hidden",
            },
            parts: [
                line(&format!("{name}-before"), "08", numeric(before), NONE)?,
                line(name, "09", hour.need("y"), chosen)?,
                line(&format!("{name}-after"), "10", below.need("y"), NONE)?,
            ],
        }))
    };
    Ok(js!({
        source: "measured",
        open: [{
            if: ["!slot:hour-before"],
            what: "The values above and below the chosen ones",
        }],
        root: {
            name: "scroll",
            style: {
                alignItems: "start",
                width: whole.need("width"),
                height: whole.need("height"),
            },
            when: [on!([FULL], { width: full })],
            parts: [
                scroll("hour")?,
                colon(read, gap)?,
                scroll("minute")?,
                period(read, as_number(full))?,
            ],
        },
    }))
}

/// A column of numbers of its own (`ScrollField`), as high as the application makes it: the rows
/// run from its middle to both sides, and it cuts those at its ends.
pub(super) fn wheel(look: Look) -> Outcome {
    let id = "picker-wheel-compose";
    let read = Reader { look, id };
    let (above, chosen, below) = (read.frame("08")?, read.frame("09")?, read.frame("10")?);
    let row = read.line_height("08")?;
    let between = number(below, "y") - number(above, "y") - number(above, "height");
    if !equal(row, numeric(between)) {
        return fail("the rows of a scroll field are not a line high");
    }
    let small = read.typed("08")?;
    let big = read.typed("09")?;
    let large = get(look.base.need("text"), big.kind).need("style");
    let by = -as_number(row);
    Ok(js!({
        source: "measured",
        defaults: { index: 0 },
        open: [{ if: ["!has:index"], what: "The chosen number is not known" }],
        root: {
            name: "wheel",
            style: {
                minWidth: chosen.need("width"),
                height: "100%",
                borderRadius: COLUMN_CORNER,
                background: read.paint("container")?,
                color: read.paint("content")?,
                overflow: "hidden",
            },
            when: [on!(["disabled"], {
                background: read.paint("disabledContainer")?,
                color: read.paint("disabledContent")?,
            })],
            parts: [{
                name: "rows",
                style: {
                    direction: "column",
                    position: "absolute",
                    left: 0,
                    right: 0,
                    top: "50%",
                },
                parts: [{
                    name: "row",
                    type: small.kind,
                    style: { ..centred(), height: row, ..small.style },
                    when: [
                        on!(["first"], {
                            marginTop: { times: "index", by: by, plus: by / 2. },
                        }),
                        on!(["current"], {
                            ..large,
                            ..big.style,
                            color: read.paint("selectedContent")?,
                        }),
                        on!(["current", "disabled"], {
                            color: read.paint("disabledSelectedContent")?,
                        }),
                    ],
                    repeat: "slot:content",
                    parts: [{ name: "item", style: { shrink: 0 }, slot: "item" }],
                }],
            }],
        },
    }))
}
