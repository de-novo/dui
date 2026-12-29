//! Disabled sliders split the rail around a hollow knob. Unknown progress
//! shows the measured instant, retaining the explicit motion gaps.
use super::*;
use buttons::when;
use facts::call;
use surfaces::js_round;
fn paint(f: Js, id: &str, place: &str, tone: &str) -> Outcome {
    call(f, "paint", &[text(id), text(place), text(tone)])
}
fn defaults(key: &str, value: Js, look: Js) -> Js {
    spread(object([("defaults", object([(key, value)]))]), look)
}
fn share() -> Js {
    Js(3).field("rangeShare")
}
fn part(name: &str, only: Js, style: Js) -> Js {
    object([("name", text(name)), ("only", only), ("style", style)])
}
fn slider(f: Js) -> Outcome {
    let id = text("slider");
    let frame = call(f, "size", &[id])?;
    let rail = call(f, "drawable", &[id, text("SeekBar"), text("progress")])?;
    let line = call(f, "run", &[id, text("column"), text("$controlTrack")])?;
    let half = as_number(line.field("length")) / 2.;
    let middle = as_number(line.field("start")) + half;
    let across = |key| -> Result<f64, Js> {
        let sample = call(f, "run", &[text(key), text("across"), text("$accent")])?;
        let extra = if truth(numeric(as_number(sample.field("start")) % 1.)) {
            1.
        } else {
            0.
        };
        Ok(js_round((as_number(sample.field("length")) + extra) / 2.) * 2.)
    };
    let rest = across("slider")?;
    let pressed = across("slider-pressed")?;
    let knob = |size: f64| {
        object([
            ("top", numeric(middle - size / 2.)),
            ("marginStart", numeric(-size / 2.)),
            ("square", numeric(size)),
            ("borderRadius", numeric(size / 2.)),
        ])
    };
    let track = object([
        ("position", text("absolute")),
        ("top", line.field("start")),
        ("height", line.field("length")),
        ("borderRadius", numeric(half)),
    ]);
    let style = object([
        ("height", frame.field("height")),
        ("minHeight", frame.field("height")),
        ("width", text("fill")),
        ("minWidth", numeric(128.)),
        ("paddingX", rail.field("x")),
    ]);
    let base = |color| {
        spread(
            track,
            object([
                ("left", numeric(0.)),
                ("right", numeric(0.)),
                ("background", color),
            ]),
        )
    };
    let whole = part(
        "whole",
        list(&[text("disabled"), text("given:trackGap=none")]),
        base(text("$controlTrack")),
    );
    let normal = || list(&[text("!disabled")]);
    let active = object([
        ("name", text("track")),
        ("tintFill", boolean(true)),
        ("only", normal()),
        ("style", base(paint(f, "slider", "track", "$controlTrack")?)),
    ]);
    let split = || list(&[text("disabled"), text("!given:trackGap=none")]);
    let gap = |n| {
        object([
            ("times", text("value")),
            ("percent", numeric(100.)),
            ("plus", numeric(n)),
        ])
    };
    let before = part(
        "before",
        split(),
        spread(
            track,
            object([
                ("left", numeric(0.)),
                ("width", gap(-6.)),
                ("background", text("$controlTrack")),
            ]),
        ),
    );
    let after = part(
        "after",
        split(),
        spread(
            track,
            object([
                ("right", numeric(0.)),
                ("left", gap(6.)),
                ("background", text("$controlTrack")),
            ]),
        ),
    );
    let fill = part(
        "fill",
        normal(),
        spread(
            track,
            object([
                ("left", numeric(0.)),
                ("width", share()),
                ("background", paint(f, "slider", "fill", "$accent")?),
            ]),
        ),
    );
    let halo = views::apply(
        "view-halo",
        numeric(32.),
        object([
            ("top", numeric(middle - 16.)),
            ("left", share()),
            ("marginStart", numeric(-16.)),
        ]),
        NONE,
    )?;
    let tint = |value| views::apply("view-tinted", text("Thumb"), value, NONE);
    let thumb = spread(
        object([("position", text("absolute")), ("left", share())]),
        knob(rest),
    );
    put(
        thumb,
        "background",
        tint(paint(f, "slider", "thumb", "$accent")?)?,
    );
    let off = spread(
        knob(8.),
        object([
            ("background", text("#00000000")),
            ("border", numeric(2.)),
            ("borderColor", tint(text("$control"))?),
        ]),
    );
    let states = list(&[when(["disabled"], off), when(["pressed"], knob(pressed))]);
    let thumb = object([("name", text("thumb")), ("style", thumb), ("when", states)]);
    let parts = list(&[whole, active, before, after, fill, halo, thumb]);
    let area = object([
        ("name", text("area")),
        ("style", object([("grow", numeric(1.))])),
        ("parts", parts),
    ]);
    let root = object([
        ("name", text("root")),
        ("style", style),
        ("parts", list(&[area])),
    ]);
    let defaults = object([("value", numeric(0.)), ("maximum", numeric(100.))]);
    Ok(spread(
        object([("defaults", defaults)]),
        views::apply("view-look", root, NONE, NONE)?,
    ))
}
fn progress(f: Js) -> Outcome {
    let id = text("progress-bar");
    let moving = text("progress-bar-indeterminate");
    let height = call(f, "size", &[id])?.field("height");
    let line = call(f, "run", &[id, text("column"), text("$controlTrack")])?;
    let motion = call(f, "run", &[moving, text("column"), text("$accentFaint")])?;
    if (as_number(motion.field("length")) - 3.).abs() > 0.01 {
        return fail("the moving bar has another height");
    }
    let mut block = NONE;
    for sample in entries(call(f, "probe", &[moving, text("row")])?) {
        if as_number(at(sample, 1)) > 1.
            && truth(call(
                f,
                "shows",
                &[text("$accent"), at(sample, 2), text("light")],
            )?)
            && block == NONE
        {
            block = sample
        }
    }
    let width = as_number(call(f, "size", &[moving])?.field("width"));
    let percent = |index| {
        add(
            numeric(as_number(strict_get(block, numeric(index))) / width * 100.),
            text("%"),
        )
    };
    let h = line.field("length");
    let radius = numeric(as_number(h) / 2.);
    let bar = |name, only, w, color| {
        let style = object([
            ("position", text("absolute")),
            ("left", numeric(0.)),
            ("top", numeric(0.)),
            ("height", h),
            ("borderRadius", radius),
            ("width", w),
            ("background", color),
        ]);
        part(name, only, style)
    };
    let secondary = bar(
        "secondary",
        list(&[text("has:secondary")]),
        object([("times", text("secondary")), ("percent", numeric(1.))]),
        text("$accentFaint"),
    );
    put(secondary, "tintFill", boolean(true));
    let fill = bar(
        "fill",
        list(&[text("has:value"), text("!indeterminate")]),
        share(),
        paint(f, "progress-bar", "fill", "$accent")?,
    );
    let moving = part(
        "moving",
        list(&[text("indeterminate")]),
        object([
            ("position", text("absolute")),
            ("top", numeric(0.)),
            ("bottom", numeric(0.)),
            ("left", percent(0.)),
            ("width", percent(1.)),
            ("background", text("$accent")),
        ]),
    );
    let style = object([
        ("height", h),
        ("grow", numeric(1.)),
        ("borderRadius", radius),
        ("background", text("$controlTrack")),
        ("overflow", text("hidden")),
    ]);
    let thin = when(
        ["indeterminate"],
        object([
            ("height", numeric(3.2)),
            ("borderRadius", numeric(0.)),
            ("background", text("$accentFaint")),
        ]),
    );
    let track = object([
        ("name", text("track")),
        ("tintFill", boolean(true)),
        ("style", style),
        ("when", list(&[thin])),
        ("parts", list(&[secondary, fill, moving])),
    ]);
    let style = object([
        ("alignItems", text("center")),
        ("height", height),
        ("minHeight", height),
        ("width", text("fill")),
    ]);
    let root = object([
        ("name", text("box")),
        ("style", style),
        ("parts", list(&[track])),
    ]);
    let gap = object([
        ("if", list(&[text("indeterminate")])),
        (
            "what",
            text(
                "The blocks of an unknown progress move; the middle of their first round is drawn",
            ),
        ),
    ]);
    Ok(defaults(
        "maximum",
        numeric(100.),
        views::apply("view-look", root, list(&[gap]), NONE)?,
    ))
}
fn ring_id(form: &str) -> Js {
    text(&format!("progress-ring{form}-indeterminate"))
}
fn diameter(f: Js, id: Js) -> Outcome {
    Ok(call(f, "size", &[id])?.field("width"))
}
fn arc(f: Js, form: &str, only: &str) -> Outcome {
    let id = ring_id(form);
    let width = as_number(diameter(f, id)?);
    let probe = |key| call(f, "probe", &[id, text(key)]);
    let mut total = 0.;
    let mut longest = None;
    let mut previous = NONE;
    for run in entries(probe("row")?) {
        let color = string_value(at(run, 2));
        let suffix = color.get(7..).filter(|s| !s.is_empty()).unwrap_or("ff");
        let alpha = as_number(pair(port("parseInt"), text(suffix), numeric(16.))?);
        let length = as_number(at(run, 1)) * alpha / 255.;
        if longest.is_none_or(|(_, best, _)| length > best) {
            longest = Some((at(run, 0), length, previous))
        }
        total += length;
        previous = object([("length", numeric(length))]);
    }
    let Some((start, _, neighbor)) = longest else {
        return Err(single(
            port("typeError"),
            text("Reduce of empty array with no initial value"),
        )?);
    };
    let stroke = js_round(total * 8.) / 8.;
    let left =
        js_round((as_number(start) - as_number(strict_get(neighbor, text("length")))) * 4.) / 4.;
    let size = width - 2. * left;
    let end = (stroke / (size - stroke)).atan() / std::f64::consts::TAU;
    let turn = |v| numeric(js_round(v * 1e5) / 1e5);
    let style = object([
        ("position", text("absolute")),
        ("left", numeric(left)),
        ("top", numeric(left)),
        ("square", numeric(size)),
    ]);
    let arc = object([
        ("size", numeric(size)),
        ("stroke", numeric(stroke)),
        ("square", boolean(true)),
        ("from", turn(as_number(probe("from")?) + end)),
        ("to", turn(as_number(probe("to")?) - end)),
    ]);
    Ok(object([
        ("name", text("arc")),
        ("only", list(&[text(only)])),
        ("style", style),
        ("arc", arc),
    ]))
}
fn ring(f: Js) -> Outcome {
    let square = |form| -> Outcome { Ok(object([("square", diameter(f, ring_id(form))?)])) };
    let style = square("")?;
    put(style, "color", text("$accent"));
    let states = list(&[
        when(["size:small"], square("-small")?),
        when(["size:large"], square("-large")?),
    ]);
    let parts = list(&[
        arc(f, "", "!size:small|large")?,
        arc(f, "-small", "size:small")?,
        arc(f, "-large", "size:large")?,
    ]);
    let root = object([
        ("name", text("ring")),
        ("style", style),
        ("when", states),
        ("parts", parts),
    ]);
    views::apply(
        "view-look",
        root,
        list(&[text(
            "The turning and the changing length of the arc are motion; the middle of the first round is drawn",
        )]),
        NONE,
    )
}
fn rating(f: Js) -> Outcome {
    let size = |id| call(f, "size", &[text(id)]);
    let base = size("rating-bar")?;
    let small = size("rating-bar-small")?;
    let indicator = size("rating-bar-indicator")?;
    let unit = |v: Js| numeric(as_number(v.field("width")) / 5.);
    let sizes = |style: &dyn Fn(Js) -> Js| {
        [
            when(["size:small"], style(small)),
            when(["size:indicator"], style(indicator)),
        ]
    };
    let star = |name, color, disabled| {
        let style = object([
            ("square", unit(base)),
            ("shrink", numeric(0.)),
            ("color", color),
        ]);
        let [s, i] = sizes(&|v| object([("square", unit(v))]));
        let states = list(&[
            when(["disabled"], object([("color", text(disabled))])),
            s,
            i,
        ]);
        object([
            ("name", text(name)),
            ("style", style),
            ("when", states),
            ("glyph", text("star")),
            ("repeat", text("count")),
        ])
    };
    let filled = |v| object([("width", object([("times", text("level")), ("by", unit(v))]))]);
    paint(f, "rating-bar-disabled", "empty", "$controlFaintest")?;
    let empty = star(
        "star",
        paint(f, "rating-bar", "empty", "$controlDisabled")?,
        "$controlFaintest",
    );
    let full = star(
        "full",
        paint(f, "rating-bar", "full", "$accent")?,
        "$accentFaint",
    );
    let half = object([
        ("name", text("half")),
        (
            "style",
            object([("position", text("absolute")), ("inset", numeric(0.))]),
        ),
        ("glyph", text("starHalf")),
    ]);
    put(full, "parts", list(&[half]));
    let style = spread(
        object([
            ("position", text("absolute")),
            ("left", numeric(0.)),
            ("top", numeric(0.)),
            ("bottom", numeric(0.)),
            ("overflow", text("hidden")),
        ]),
        filled(base),
    );
    let overlay = part("filled", list(&[text("has:value")]), style);
    put(overlay, "when", list(&sizes(&filled)));
    put(overlay, "parts", list(&[full]));
    let height = |v: Js| object([("height", v.field("height"))]);
    let root = object([
        ("name", text("row")),
        ("style", height(base)),
        ("when", list(&sizes(&height))),
        ("parts", list(&[empty, overlay])),
    ]);
    Ok(defaults(
        "count",
        numeric(5.),
        views::apply("view-look", root, NONE, NONE)?,
    ))
}
pub(super) fn apply(op: &str, f: Js) -> Outcome {
    match op {
        "range-slider" => slider(f),
        "range-bar" => progress(f),
        "range-ring" => ring(f),
        "range-rating" => rating(f),
        _ => unreachable!(),
    }
}
