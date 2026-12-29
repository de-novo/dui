//! Media buttons paint an outline below the face. The seek thumb includes
//! the partially painted leading sample adjacent to the panel.
use super::*;
use buttons::centered;
use facts::call;
const ID: &str = "media-controls";
fn mark(name: &str, only: Option<&str>) -> Js {
    let square = || object([("position", text("absolute")), ("square", numeric(32.))]);
    let layer = |key: &str, tone: &str, suffix: &str| {
        let style = square();
        put(style, "color", text(tone));
        object([
            ("name", text(key)),
            ("style", style),
            ("glyph", text(&format!("{name}{suffix}"))),
        ])
    };
    let item = object([
        ("name", text(name)),
        ("only", NONE),
        ("style", square()),
        (
            "parts",
            list(&[
                layer("edge", "$mediaEdge", "Edge"),
                layer("face", "#ffffff", ""),
            ]),
        ),
    ]);
    let place = object([("name", text("place"))]);
    if let Some(condition) = only {
        put(place, "only", list(&[text(condition)]))
    }
    put(place, "style", object([("square", numeric(32.))]));
    put(place, "parts", list(&[item]));
    place
}
fn buttons(button: Js) -> Outcome {
    let cell = |name: &str| -> Outcome {
        let parts = if name == "play" {
            list(&[
                mark("play", Some("!checked")),
                mark("pause", Some("checked")),
            ])
        } else {
            list(&[mark(name, None)])
        };
        let style = spread(
            centered()?,
            object([
                ("width", button.field("width")),
                ("height", button.field("height")),
            ]),
        );
        Ok(object([
            ("name", text(name)),
            ("style", style),
            ("parts", parts),
        ]))
    };
    let style = centered()?;
    put(style, "paddingTop", button.field("y"));
    let parts = list(&[
        cell("previous")?,
        cell("rewind")?,
        cell("play")?,
        cell("forward")?,
        cell("next")?,
    ]);
    Ok(object([
        ("name", text("buttons")),
        ("style", style),
        ("parts", parts),
    ]))
}
fn seek(f: Js) -> Outcome {
    call(f, "view", &[text(ID), text("SeekBar")])
}
fn time(f: Js, name: &str, index: f64) -> Outcome {
    let width = call(f, "view", &[text(ID), text("TextView"), numeric(index)])?.field("width");
    let frame = call(f, "label", &[text(ID), numeric(index)])?.field("frame");
    let above = as_number(frame.field("y")) - as_number(seek(f)?.field("y"));
    let side = numeric((as_number(width) - as_number(frame.field("width"))) / 2.);
    let style = object([
        ("alignSelf", text("start")),
        ("padding", list(&[numeric(above), side, numeric(0.), side])),
        ("fontWeight", numeric(700.)),
    ]);
    Ok(object([
        ("name", text(name)),
        ("type", text("body1")),
        ("style", style),
        ("slot", text(name)),
        ("text", text("00:00")),
    ]))
}
fn knob(f: Js) -> Result<(Js, Js), Js> {
    let samples = call(f, "probe", &[text(ID), text("knob")])?;
    let mut visible = Vec::new();
    for sample in entries(samples) {
        if !truth(call(
            f,
            "shows",
            &[text("$mediaPanel"), at(sample, 2), text("light")],
        )?) {
            visible.push(sample)
        }
    }
    let start = strict_get(visible.first().copied().unwrap_or(NONE), numeric(0.));
    let size = visible
        .into_iter()
        .fold(numeric(0.), |sum, sample| add(sum, at(sample, 1)));
    Ok((start, size))
}
fn track(f: Js) -> Outcome {
    let seek = seek(f)?;
    let line = call(
        f,
        "drawable",
        &[text(ID), text("SeekBar"), text("progress")],
    )?;
    let (start, length) = knob(f)?;
    let bar = call(f, "run", &[text(ID), text("bar"), text("$accent")])?;
    let side = as_number(line.field("x")) - as_number(seek.field("x"));
    let top = |pos| numeric(as_number(pos) - as_number(seek.field("y")));
    let height = bar.field("length");
    let strip = object([
        ("position", text("absolute")),
        ("top", top(bar.field("start"))),
        ("height", height),
        ("borderRadius", numeric(as_number(height) / 2.)),
        ("left", numeric(0.)),
    ]);
    let style = object([
        ("grow", numeric(1.)),
        ("height", seek.field("height")),
        ("paddingX", numeric(side)),
    ]);
    let ground = object([("ground", text("$mediaPanel"))]);
    let paint = call(
        f,
        "paint",
        &[text(ID), text("track"), text("$controlTrack"), ground],
    )?;
    let amount = || object([("times", text("value")), ("percent", numeric(100.))]);
    let track = spread(
        strip,
        object([("right", numeric(0.)), ("background", paint)]),
    );
    let fill = spread(
        strip,
        object([("width", amount()), ("background", text("$accent"))]),
    );
    let radius = as_number(length) / 2.;
    let thumb = object([
        ("position", text("absolute")),
        ("left", amount()),
        ("top", top(start)),
        ("marginStart", numeric(-radius)),
        ("square", length),
        ("borderRadius", numeric(radius)),
        ("background", text("$accent")),
    ]);
    let part = |name, style| object([("name", text(name)), ("style", style)]);
    let items = list(&[
        part("track", track),
        part("fill", fill),
        part("thumb", thumb),
    ]);
    let area = part("area", object([("grow", numeric(1.))]));
    put(area, "parts", items);
    Ok(object([
        ("name", text("seek")),
        ("style", style),
        ("parts", list(&[area])),
    ]))
}
pub(super) fn panel(f: Js) -> Outcome {
    let id = text(ID);
    let button = call(f, "view", &[id, text("ImageButton")])?;
    let style = object([
        ("direction", text("column")),
        ("width", text("fill")),
        (
            "background",
            call(f, "paint", &[id, text("panel"), text("$mediaPanel")])?,
        ),
        ("color", call(f, "textColor", &[id, text("$mediaText")])?),
    ]);
    let keys = buttons(button)?;
    let timeline = list(&[time(f, "elapsed", 0.)?, track(f)?, time(f, "total", 1.)?]);
    let time = object([("name", text("time")), ("parts", timeline)]);
    let root = object([
        ("name", text("panel")),
        ("style", style),
        ("parts", list(&[keys, time])),
    ]);
    let defaults = object([("defaults", object([("value", numeric(0.))]))]);
    Ok(spread(
        defaults,
        views::apply("view-look", root, NONE, NONE)?,
    ))
}
