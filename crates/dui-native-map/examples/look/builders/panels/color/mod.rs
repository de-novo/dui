//! Measured grid, opacity track and saved colors in the phone color panel.
use super::*;
mod opacity;
const ID: &str = "color-picker";

fn color(f: &impl Measurements, token: &str, key: &str) -> Read<F> {
    paint(f, token, ID, key, None)
}
fn ink(f: &impl Measurements) -> Read<F> {
    paint(f, "pickedInk", ID, "words.title", Some("color"))
}
fn block(name: &str, style: F, parts: F) -> F {
    F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ])
}
fn box_style(height: f64) -> F {
    F::object([
        ("position", text("relative")),
        ("height", number(height)),
        ("shrink", number(0.)),
    ])
}
fn percent(v: f64) -> F {
    F::object([("value", number(v)), ("unit", text("percent"))])
}
fn fill(angle: f64, stops: F) -> F {
    let gradient = F::object([
        ("kind", text("linearGradient")),
        ("angle", number(angle)),
        ("stops", stops),
    ]);
    F::object([
        ("kind", text("fillLayers")),
        ("layers", list([F::object([("paint", gradient)])])),
    ])
}
fn stop(color: F, start: f64, end: f64) -> F {
    F::object([
        ("color", color),
        ("start", percent(start)),
        ("end", percent(end)),
    ])
}
fn full() -> F {
    F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("right", number(0.)),
        ("bottom", number(0.)),
    ])
}

fn grid(f: &impl Measurements) -> Read<F> {
    let border = color(f, "pickedCell", "cellRing")?;
    let data = f.case(ID, &["scenes/light/measured"])?;
    let mut rows = Vec::new();
    for row in 0..10 {
        let mut stops = Vec::new();
        let share = 100. / 12.;
        for col in 0..12 {
            let cell = probe(&data, ID, &format!("cell.{row}.{col}"))?;
            stops.push(stop(
                cell.clone(),
                round(f64::from(col) * share),
                round(f64::from(col + 1) * share),
            ));
        }
        let style = F::object([
            ("height", number(if row % 2 == 0 { 31. } else { 30.67 })),
            ("shrink", number(0.)),
            ("fillLayers", fill(90., F::List(stops))),
        ]);
        rows.push(F::object([
            ("name", text("row")),
            ("source", text("measured")),
            ("style", style),
        ]));
    }
    let mut clip = full();
    clip.put("direction", text("column"));
    clip.put("overflow", text("hidden"));
    let cells = F::object([
        ("name", text("cells")),
        ("style", extend(clip, corners(8.5, 8.5))),
        ("parts", F::List(rows)),
    ]);
    let style = F::object([
        ("position", text("absolute")),
        ("right", number(-1.3)),
        ("top", number(-1.3)),
        ("width", number(33.6)),
        ("height", number(34.)),
        ("border", number(2.6)),
        ("borderColor", border),
        ("borderRadius", number(2.)),
        ("borderTopRightRadius", number(9.5)),
        ("boxShadow", text("0px 0px 8px 0px #00000017")),
    ]);
    let ring = F::object([
        ("name", text("ring")),
        ("source", text("measured")),
        ("only", words(&["!accent:any"])),
        ("style", style),
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("height", number(308.33)),
        ("marginStart", number(16.)),
        ("marginEnd", number(14.)),
        ("marginTop", number(15.)),
        ("shrink", number(0.)),
    ]);
    Ok(block("grid", style, list([cells, ring])))
}
fn kept(f: &impl Measurements) -> Read<F> {
    let half = fill(
        135.,
        list([
            stop(text("$pickedColor over #000000"), 0., 50.),
            stop(text("$pickedColor over #ffffff"), 50., 100.),
        ]),
    );
    let sign = sample(f, ID, "plus")?;
    let mut chosen = extend(
        F::object([
            ("position", text("absolute")),
            ("left", number(16.)),
            ("top", number(0.)),
            ("width", number(78.)),
            ("height", number(78.)),
        ]),
        corners(10.5, 10.5),
    );
    chosen.put("fillLayers", half);
    let mut parts = vec![F::object([("name", text("chosen")), ("style", chosen)])];
    let dot = |index, background| {
        F::object([
            ("position", text("absolute")),
            ("top", number(0.)),
            ("width", number(30.)),
            ("height", number(30.)),
            ("borderRadius", number(15.)),
            ("left", number(113. + 48. * index)),
            ("background", background),
        ])
    };
    for at in 0..5 {
        let style = dot(f64::from(at), sample(f, ID, &format!("offered.{at}"))?);
        parts.push(F::object([("name", text("offered")), ("style", style)]));
    }
    let mut add = dot(5., color(f, "pickedAdd", "add")?);
    add.put("color", paint(f, "pickedPlus", ID, "plus", Some("color"))?);
    let plus = placed(f, "color-plus", &sign, shape(&sign, "plus")?, 353., 529.33)?;
    parts.push(F::object([
        ("name", text("add")),
        ("style", add),
        ("parts", list([plus])),
    ]));
    let style = F::object([
        ("position", text("relative")),
        ("height", number(78.)),
        ("marginTop", number(22.)),
        ("shrink", number(0.)),
    ]);
    Ok(block("kept", style, F::List(parts)))
}
fn header(f: &impl Measurements) -> Read<F> {
    let sign = sample(f, ID, "cross")?;
    let p = sample(f, ID, "pipette")?;
    let path = concat!(
        "M19.37 0A3.96 3.96 0 0 1 19.37 7.92A3.96 3.96 0 0 1 19.37 0Z",
        "M15.5 2.5L21 7.5C19.5 8.3 18.3 8.4 17.5 9.4L13.96 5.75C15 5 14.9 3.9 15.5 2.5Z",
        "M13.65 5.54L17.61 9.83A1.67 1.67 0 0 1 15.15 12.09L11.19 7.8A1.67 1.67 0 0 1 13.65 5.54Z",
        "M11.9 8.1L15 11.3L6.04 20.42C4.6 21.8 3 21.9 2.2 22.4L1.25 22.9L0 21.67L.6 20.8C1.2 20 1.1 19.1 2.5 17.7Z",
        "M12.7 9.58L3.5 18.8A.9 .9 0 0 0 4.7 20L13.75 10.63Z",
    );
    f.glyph(
        "color-pipette",
        F::object([
            ("viewBox", text("0 0 23.33 23")),
            ("source", text("drawn")),
            ("d", text(path)),
        ]),
    )?;
    let bounds = F::object([
        ("position", text("absolute")),
        ("left", number(n(&p, "x")?)),
        ("top", number(n(&p, "y")?)),
        ("width", number(n(&p, "width")?)),
        ("height", number(n(&p, "height")?)),
        ("color", text("$tint")),
    ]);
    let pipette = F::object([
        ("name", text("pipette")),
        ("glyph", text("color-pipette")),
        ("style", bounds),
    ]);
    let font = F::object([
        ("position", text("absolute")),
        ("left", number(178.4)),
        ("top", number(16.7)),
        ("fontSize", number(17.)),
        ("lineHeight", number(22.)),
        ("fontWeight", number(600.)),
        ("letterSpacing", number(0.)),
        ("whiteSpace", text("nowrap")),
        ("color", ink(f)?),
    ]);
    let title = F::object([
        ("name", text("title")),
        ("text", text("Colors")),
        ("style", font),
    ]);
    let cross = placed(f, "color-cross-sign", &sign, shape(&sign, "cross")?, 0., 0.)?;
    Ok(block(
        "header",
        box_style(55.),
        list([pipette, title, cross]),
    ))
}
fn ways(f: &impl Measurements) -> Read<F> {
    let chosen = F::object([
        ("background", color(f, "pickedWay", "way")?),
        ("borderRadius", number(14.)),
    ]);
    let style = F::object([
        ("height", number(32.)),
        ("marginX", number(16.)),
        ("padding", number(2.)),
        ("gap", number(4.5)),
        ("borderRadius", number(16.)),
        ("shrink", number(0.)),
        ("background", color(f, "pickedWays", "ways")?),
    ]);
    let mut parts = Vec::new();
    for (i, label) in ["Grid", "Spectrum", "Sliders"].into_iter().enumerate() {
        let mut style = F::object([
            ("grow", number(1.)),
            ("shrink", number(1.)),
            ("flexBasis", number(0.)),
            ("height", text("fill")),
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
            ("fontSize", number(13.)),
            ("fontWeight", number(if i == 0 { 500. } else { 400. })),
            ("letterSpacing", number(0.)),
            ("whiteSpace", text("nowrap")),
            ("color", ink(f)?),
        ]);
        if i == 0 {
            style = extend(style, chosen.clone());
        } else {
            style.put("paddingEnd", number(1.));
        }
        parts.push(F::object([
            ("name", text("way")),
            ("text", text(label)),
            ("style", style),
        ]));
    }
    Ok(block("ways", style, F::List(parts)))
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    f.add(
        "pickedColor",
        F::object([
            ("light", text("#000000")),
            ("dark", text("#000000")),
            ("author", text("accentColor")),
            ("source", text("measured")),
        ]),
    )?;
    let mut style = sheets::wide(802., false);
    style.put("background", color(f, "pickedSheet", "sheet")?);
    let parts = list([
        header(f)?,
        ways(f)?,
        grid(f)?,
        opacity::build(f)?,
        F::object([
            ("name", text("line")),
            ("source", text("measured")),
            (
                "style",
                F::object([
                    ("height", number(0.33)),
                    ("marginX", number(16.)),
                    ("marginTop", number(18.)),
                    ("shrink", number(0.)),
                    ("background", color(f, "pickedLine", "line")?),
                ]),
            ),
        ]),
        kept(f)?,
    ]);
    let open = list([
        gap(
            &["accent:any"],
            "The ring around the place of the grid that has exactly the color of the application",
        ),
        gap(
            &[],
            "The colors that the user keeps in the panel, and the spectrum and the sliders behind its other two buttons",
        ),
        gap(
            &[],
            "The pipette is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves",
        ),
    ]);
    Ok(F::object([
        ("source", text("colorSheet")),
        ("defaults", F::object([("opacity", number(1.))])),
        ("open", open),
        ("root", block("panel", style, parts)),
    ]))
}
