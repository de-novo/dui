//! Use measured widget frames for wheel and calendar geometry.
use super::*;
use buttons::{centered, slot, when};
use facts::call;
fn center(extra: Js) -> Outcome {
    Ok(spread(centered()?, extra))
}
fn color(key: &str) -> Js {
    object([("color", text(key))])
}
fn result(defaults: Js, root: Js, gap: Js) -> Outcome {
    Ok(spread(
        object([("defaults", defaults)]),
        views::apply("view-look", root, gap, NONE)?,
    ))
}
fn missing(condition: &str, what: &str) -> Js {
    list(&[object([
        ("if", list(&[text(condition)])),
        ("what", text(what)),
    ])])
}
fn wheel(f: Js) -> Outcome {
    let id = text("picker-wheel");
    let size = call(f, "size", &[id])?;
    let height = size.field("height");
    let line = call(f, "run", &[id, text("column"), text("$control/0.875")])?;
    let last = as_number(add(line.field("start"), line.field("length"))) - 2.;
    let first = as_number(height) - last - 2.;
    let divider = |name, top| {
        let style = object([
            ("position", text("absolute")),
            ("left", numeric(0.)),
            ("right", numeric(0.)),
            ("top", numeric(top)),
            ("height", numeric(2.)),
            ("background", text("$control/0.875")),
        ]);
        object([("name", text(name)), ("style", style)])
    };
    let style = object([
        ("direction", text("column")),
        ("alignItems", text("center")),
        ("height", height),
        ("minWidth", size.field("width")),
        ("overflow", text("hidden")),
        ("color", call(f, "textColor", &[id, text("$textPrimary")])?),
    ]);
    let offset = object([
        ("times", text("index")),
        ("by", numeric(-60.)),
        ("plus", numeric((as_number(height) - 60.) / 2.)),
    ]);
    let states = list(&[
        when(["current"], color("$textPrimary")),
        when(["first"], object([("marginTop", offset)])),
    ]);
    let row_style = center(object([
        ("height", numeric(60.)),
        ("width", text("fill")),
        ("color", text("$textPrimary/0.4")),
    ]))?;
    let row = object([
        ("name", text("row")),
        ("type", text("body1")),
        ("style", row_style),
        ("when", states),
        ("repeat", text("slot:content")),
        ("parts", list(&[slot("item", NONE)?])),
    ]);
    let root = object([
        ("name", text("picker")),
        ("style", style),
        (
            "parts",
            list(&[row, divider("top", first), divider("bottom", last)]),
        ),
    ]);
    result(
        object([("index", numeric(0.))]),
        root,
        missing("!has:index", "The selected row is not known"),
    )
}
fn weekdays(step: Js) -> Outcome {
    let style = center(object([
        ("width", step),
        ("height", numeric(36.)),
        ("color", text("$textSecondary")),
    ]))?;
    let base = object([
        ("name", text("weekday")),
        ("type", text("caption")),
        ("style", style),
    ]);
    let plain = spread(
        base,
        object([
            ("only", list(&[text("!slot:weekdays")])),
            ("repeat", numeric(7.)),
            (
                "texts",
                list(&["S", "M", "T", "W", "T", "F", "S"].map(text)),
            ),
        ]),
    );
    let supplied = spread(
        base,
        object([
            ("only", list(&[text("slot:weekdays")])),
            ("repeat", text("slot:weekdays")),
            ("slot", text("item")),
        ]),
    );
    Ok(object([
        ("name", text("weekdays")),
        ("parts", list(&[plain, supplied])),
    ]))
}
fn days(step: Js) -> Outcome {
    let selected = when(
        ["current"],
        object([("background", text("$accent")), ("color", text("$inverse"))]),
    );
    let states = list(&[
        selected,
        when(["before:first-enabled"], color("$disabled")),
        when(["after:last-enabled"], color("$disabled")),
    ]);
    let bounds = center(object([
        ("square", numeric(40.)),
        ("borderRadius", numeric(20.)),
    ]))?;
    let number = object([
        ("name", text("number")),
        ("type", text("caption")),
        ("style", bounds),
        ("when", states),
        ("text", text("{n}")),
    ]);
    let margin = object([("times", text("firstWeekday")), ("by", step)]);
    let first = when(["first"], object([("marginStart", margin)]));
    let style = center(object([("width", step), ("height", numeric(40.))]))?;
    let day = object([
        ("name", text("day")),
        ("style", style),
        ("when", list(&[first])),
        ("repeat", text("days")),
        ("parts", list(&[number])),
    ]);
    Ok(object([
        ("name", text("days")),
        ("style", object([("wrap", text("wrap"))])),
        ("parts", list(&[day])),
    ]))
}
fn glyph(name: &str) -> Js {
    object([
        ("name", text("i")),
        ("style", object([("square", numeric(24.))])),
        ("glyph", text(name)),
    ])
}
fn n(v: Js, key: &str) -> f64 {
    as_number(v.field(key))
}
fn calendar(f: Js) -> Outcome {
    let id = text("calendar");
    let size = call(f, "size", &[id])?;
    let button = call(f, "view", &[id, text("ImageButton")])?;
    let chosen = call(f, "run", &[id, text("chosen"), text("$accent")])?;
    let step = (n(size, "width") - 40.) / 7.;
    if (n(chosen, "start") + n(chosen, "length") / 2. - 20. - 3.5 * step).abs() > 0.5 {
        return fail("the chosen day stands elsewhere");
    }
    let step = numeric(step);
    let arrow = |name, shape, edge, condition| -> Outcome {
        let style = center(object([
            ("position", text("absolute")),
            (edge, numeric(n(button, "x") - 20.)),
            ("top", numeric(n(button, "y") - 6.)),
            ("square", button.field("width")),
            ("color", text("$textPrimary")),
        ]))?;
        Ok(object([
            ("name", text(name)),
            ("only", list(&[text(condition)])),
            ("style", style),
            ("parts", list(&[glyph(shape)])),
        ]))
    };
    let prev = arrow("previous", "chevronLeft", "left", "!has:first-enabled")?;
    let next = arrow("next", "chevronRight", "right", "!has:last-enabled")?;
    let month = views::apply("view-text", text("month"), text("body2"), NONE)?;
    let row = object([
        ("name", text("month-row")),
        (
            "style",
            center(object([("height", numeric(56.)), ("width", text("fill"))]))?,
        ),
        ("parts", list(&[prev, month, next])),
    ]);
    let style = object([
        ("direction", text("column")),
        ("width", size.field("width")),
        ("height", size.field("height")),
        ("paddingX", numeric(20.)),
        ("paddingTop", numeric(6.)),
        ("color", text("$textPrimary")),
        ("fontExtentPadding", text("none")),
    ]);
    let root = object([
        ("name", id),
        ("style", style),
        ("parts", list(&[row, weekdays(step)?, days(step)?])),
    ]);
    result(
        object([("firstWeekday", numeric(0.)), ("days", numeric(30.))]),
        root,
        missing("!slot:month", "The month to show is not known"),
    )
}
fn position(frame: Js) -> Js {
    object([
        ("position", text("absolute")),
        ("left", frame.field("x")),
        ("top", frame.field("y")),
    ])
}
fn dimensions(f: Js, id: Js) -> Outcome {
    Ok(object([
        ("width", call(f, "size", &[id])?.field("width")),
        ("height", call(f, "size", &[id])?.field("height")),
    ]))
}
fn wheels(f: Js, id: Js, names: [&str; 3], date: bool) -> Outcome {
    let read = |index| call(f, "view", &[id, text("NumberPicker"), numeric(index)]);
    let placement = if date {
        let first = read(0.)?.field("x");
        let second = read(1.)?.field("x");
        let third = read(2.)?.field("x");
        let step = as_number(second) - as_number(first);
        if as_number(third) - as_number(second) != step {
            return fail("the wheels stand unevenly");
        }
        Some((first, numeric(step)))
    } else {
        None
    };
    let parts = array();
    for (index, name) in names.into_iter().enumerate() {
        let bounds = read(index as f64)?;
        let style = position(bounds);
        put(style, "width", bounds.field("width"));
        if let Some((first, step)) = placement {
            put(
                style,
                "left",
                object([
                    ("times", text(&format!("{name}-place"))),
                    ("by", step),
                    ("plus", first),
                ]),
            )
        }
        let only = list(&[text("variant:spinner")]);
        if name == "period" {
            append(only, text("slot:period"))
        }
        let index = object([("times", text(&format!("{name}-row")))]);
        let control = object([
            ("kind", text("picker-wheel")),
            ("numbers", object([("index", index)])),
            ("slots", object([("content", text(name))])),
        ]);
        let wheel = object([("name", text("wheel")), ("use", control)]);
        append(
            parts,
            object([
                ("name", text(&format!("{name}-wheel"))),
                ("only", only),
                ("style", style),
                ("parts", list(&[wheel])),
            ]),
        )
    }
    Ok(parts)
}
fn not_spinner() -> Js {
    list(&[text("!variant:spinner")])
}
fn label(f: Js, id: Js, index: f64) -> Outcome {
    Ok(call(f, "label", &[id, numeric(index)])?.field("frame"))
}
fn date(f: Js) -> Outcome {
    let id = text("date-picker");
    let spinner = text("date-picker.spinner");
    let width = call(f, "size", &[id])?.field("width");
    let header = strict_get(
        facts::node(f, id, text("LinearLayout"), numeric(1.))?,
        text("frame"),
    );
    let year = call(f, "label", &[id])?.field("frame");
    let date = label(f, id, 1.)?;
    let states = list(&[when(["variant:spinner"], dimensions(f, spinner)?)]);
    let parts = wheels(f, spinner, ["month", "day", "year"], true)?;
    let gap = n(date, "y") - n(year, "y") - n(year, "height");
    let style = object([
        ("direction", text("column")),
        ("height", header.field("height")),
        ("paddingTop", year.field("y")),
        ("paddingX", date.field("x")),
        ("gap", numeric(gap)),
        ("background", text("$header")),
        ("color", text("$onHeader")),
        ("fontExtentPadding", text("none")),
    ]);
    let year = views::apply(
        "view-text",
        text("year"),
        text("ampm"),
        color("$onHeaderFaint"),
    )?;
    let headline = views::apply("view-text", text("headline"), text("date"), NONE)?;
    append(
        parts,
        object([
            ("name", text("header")),
            ("only", not_spinner()),
            ("style", style),
            ("parts", list(&[year, headline])),
        ]),
    );
    let shared = list(
        &[
            "days",
            "firstWeekday",
            "index",
            "first-enabled",
            "last-enabled",
        ]
        .map(text),
    );
    let slots = object([("month", text("month")), ("weekdays", text("weekdays"))]);
    let control = object([
        ("kind", text("calendar")),
        ("shared", shared),
        ("slots", slots),
    ]);
    append(
        parts,
        object([
            ("name", text("month-view")),
            ("only", not_spinner()),
            ("use", control),
        ]),
    );
    let style = object([
        ("direction", text("column")),
        ("width", width),
        ("color", text("$textPrimary")),
    ]);
    let root = object([
        ("name", text("picker")),
        ("style", style),
        ("when", states),
        ("parts", parts),
    ]);
    result(
        object([
            ("month-place", numeric(0.)),
            ("day-place", numeric(1.)),
            ("year-place", numeric(2.)),
        ]),
        root,
        NONE,
    )
}
fn hours(parts: Js, inner: bool) -> Result<(), Js> {
    let (radius, kind, prefix) = if inner {
        (54., "caption", "inner-")
    } else {
        (90., "subhead", "")
    };
    for hour in 1..=12 {
        let turn = f64::from(hour) * std::f64::consts::PI / 6.;
        let place = |v: f64| numeric(112. + surfaces::js_round(v * radius * 100.) / 100. - 20.);
        let left = place(turn.sin());
        let top = place(-turn.cos());
        let shown = if inner { (12 + hour) % 24 } else { hour };
        let digits = if shown == 0 {
            "00".to_owned()
        } else {
            shown.to_string()
        };
        for selected in [false, true] {
            let only = array();
            if inner {
                append(only, text("variant:twenty-four"))
            }
            let (key, cond) = if selected {
                ("chosen-number", "is")
            } else {
                ("number", "!is")
            };
            append(only, text(&format!("{cond}:hour={shown}")));
            let style = center(object([
                ("position", text("absolute")),
                ("square", numeric(40.)),
                ("borderRadius", numeric(20.)),
                ("left", left),
                ("top", top),
            ]))?;
            if selected {
                put(style, "background", text("$accent"));
                put(style, "color", text("$inverse"))
            } else if inner {
                put(style, "color", text("$textSecondary"))
            }
            append(
                parts,
                object([
                    ("name", text(&format!("{prefix}{key}"))),
                    ("type", text(kind)),
                    ("only", only),
                    ("style", style),
                    ("text", text(&digits)),
                ]),
            );
        }
    }
    Ok(())
}
fn dial(f: Js, top: f64) -> Outcome {
    let paint = call(
        f,
        "paint",
        &[text("time-picker"), text("dial"), text("$dial")],
    )?;
    let style = object([
        ("square", numeric(224.)),
        ("alignSelf", text("center")),
        ("marginTop", numeric(top)),
        ("borderRadius", numeric(112.)),
        ("background", paint),
        ("fontExtentPadding", text("none")),
    ]);
    let rotate = object([("times", text("hour")), ("by", numeric(30.))]);
    let hand = object([
        ("position", text("absolute")),
        ("left", numeric(111.)),
        ("top", numeric(42.)),
        ("width", numeric(2.)),
        ("height", numeric(70.)),
        ("background", text("$accent")),
        ("transformOriginX", text("50%")),
        ("transformOriginY", text("100%")),
        ("transform", object([("rotate", rotate)])),
    ]);
    let hand = object([
        ("name", text("hand")),
        ("only", list(&[text("has:hour")])),
        ("style", hand),
    ]);
    let dot = object([
        ("position", text("absolute")),
        ("left", numeric(109.)),
        ("top", numeric(109.)),
        ("square", numeric(6.)),
        ("borderRadius", numeric(3.)),
        ("background", text("$accent")),
    ]);
    let parts = list(&[hand, object([("name", text("centre")), ("style", dot)])]);
    hours(parts, false)?;
    hours(parts, true)?;
    Ok(object([
        ("name", text("dial")),
        ("style", style),
        ("parts", parts),
        ("only", not_spinner()),
    ]))
}
fn clock_header(header: Js, am: Js, pm: Js, hour: Js, minute: Js, separator: Js) -> Outcome {
    let number = |name, frame: Js, extra| -> Outcome {
        let style = center(position(frame))?;
        put(style, "width", frame.field("width"));
        views::apply("view-text", text(name), text("time"), spread(style, extra))
    };
    let period = |name, at, other, words| {
        let style = position(at);
        put(style, "fontExtentPadding", text("none"));
        object([
            ("name", text(name)),
            ("type", text("ampm")),
            ("style", style),
            ("when", list(&[when([other], color("$onHeaderFaint"))])),
            ("text", text(words)),
        ])
    };
    let periods = list(&[
        period("am", am, "variant:pm", "AM"),
        period("pm", pm, "!variant:pm", "PM"),
    ]);
    let period = object([
        ("name", text("period")),
        ("only", list(&[text("!variant:twenty-four")])),
        ("parts", periods),
    ]);
    let hour = number("hour", hour, object([("justifyContent", text("end"))]))?;
    let minute = number("minute", minute, color("$onHeaderFaint"))?;
    let colon = object([
        ("name", text("separator")),
        ("type", text("time")),
        (
            "style",
            spread(position(separator), color("$onHeaderFaint")),
        ),
        ("text", text(":")),
    ]);
    let style = object([
        ("height", header.field("height")),
        ("background", text("$header")),
        ("color", text("$onHeader")),
    ]);
    Ok(object([
        ("name", text("header")),
        ("only", not_spinner()),
        ("style", style),
        ("parts", list(&[hour, colon, minute, period])),
    ]))
}
fn time(f: Js) -> Outcome {
    let id = text("time-picker");
    let size = call(f, "size", &[id])?;
    let view = |name| call(f, "view", &[id, text(name)]);
    let header = view("RelativeLayout")?;
    let area = view("RadialTimePickerView")?;
    let am = label(f, id, 3.)?;
    let pm = label(f, id, 4.)?;
    let hour = call(f, "view", &[id, text("NumericTextView"), numeric(0.)])?;
    let minute = call(f, "view", &[id, text("NumericTextView"), numeric(1.)])?;
    let separator = label(f, id, 1.)?;
    let keys = view("ImageButton")?;
    let spinner = text("time-picker.spinner");
    let between = call(f, "view", &[spinner, text("TextView")])?;
    let style = object([
        ("direction", text("column")),
        ("width", size.field("width")),
        ("height", size.field("height")),
        ("color", text("$textPrimary")),
    ]);
    let states = list(&[
        when(["variant:spinner"], dimensions(f, spinner)?),
        when(
            ["variant:spinner", "!slot:period"],
            dimensions(f, text("time-picker.spinner-twenty-four"))?,
        ),
    ]);
    let parts = wheels(f, spinner, ["hour", "minute", "period"], false)?;
    let divider = position(between);
    put(
        divider,
        "color",
        call(
            f,
            "textColor",
            &[spinner, text("$textTertiary"), numeric(1.)],
        )?,
    );
    append(
        parts,
        object([
            ("name", text("divider")),
            ("only", list(&[text("variant:spinner")])),
            ("type", text("body1")),
            ("style", divider),
            ("text", text(":")),
        ]),
    );
    append(
        parts,
        clock_header(header, am, pm, hour, minute, separator)?,
    );
    append(parts, dial(f, n(area, "y") - n(header, "height"))?);
    let keyboard = center(position(keys))?;
    put(keyboard, "square", keys.field("width"));
    put(keyboard, "color", text("$control"));
    append(
        parts,
        object([
            ("name", text("keyboard")),
            ("only", not_spinner()),
            ("style", keyboard),
            ("parts", list(&[glyph("keyboard")])),
        ]),
    );
    let root = object([
        ("name", text("picker")),
        ("style", style),
        ("when", states),
        ("parts", parts),
    ]);
    let gap = object([
        ("if", list(&[text("!has:hour"), text("!variant:spinner")])),
        ("what", text("The hand of the dial; the hour is not known")),
    ]);
    views::apply("view-look", root, list(&[gap]), NONE)
}
pub(super) fn apply(op: &str, f: Js) -> Outcome {
    match op {
        "picker-wheel" => wheel(f),
        "picker-calendar" => calendar(f),
        "picker-date" => date(f),
        "picker-time" => time(f),
        _ => unreachable!(),
    }
}
