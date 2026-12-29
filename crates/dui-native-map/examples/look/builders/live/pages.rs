use super::*;

const PLAIN: &str = "page-indicator";
const PROGRESS: &str = "page-indicator.progress";

struct Dots {
    height: f64,
    size: f64,
    pitch: f64,
    wide: f64,
    around: f64,
}

fn measures(f: &impl Measurements) -> Read<Dots> {
    let plain = f.case(
        PLAIN,
        &[
            "geometry/frame",
            "given/background",
            "scenes/light/measured",
        ],
    )?;
    let first = probe(&plain, PLAIN, "dot.0")?;
    let second = probe(&plain, PLAIN, "dot.1")?;
    let third = probe(&plain, PLAIN, "dot.2")?;
    let progress = f.case(PROGRESS, &["scenes/light/measured"])?;
    let long = probe(&progress, PROGRESS, "dot.0")?;
    let after = probe(&progress, PROGRESS, "dot.1")?;
    let size = round(value(long, "height")?);
    let pitch = round(round(value(second, "x")?) - round(value(first, "x")?));
    if plain.at("given").string("background") != Some("#000000")
        || round(value(third, "x")?) - round(value(second, "x")?) != pitch
    {
        return Err("the page dots are not measured on black at one distance".into());
    }
    let share = first
        .string("color")
        .and_then(|color| color.get(1..3))
        .ok_or("Cannot read properties of undefined (reading 'slice')")?;
    let add = |name: &str, color: F| {
        f.add(
            name,
            F::object([
                ("light", color.clone()),
                ("dark", color),
                ("source", text("measured")),
            ]),
        )
    };
    add("pageDot", text(&format!("#ffffff{share}")))?;
    add("pageDotCurrent", second.at("color").clone())?;
    Ok(Dots {
        height: value(frame(&plain), "height")?,
        size,
        pitch,
        wide: round(round(value(after, "x")?) - round(value(long, "x")?) - pitch + size),
        around: round((value(frame(&plain), "width")? - 3. * pitch) / 2.),
    })
}

fn dot(d: &Dots, other: F) -> F {
    let Dots {
        size, pitch, wide, ..
    } = *d;
    let width = F::object([
        ("times", text("progress")),
        ("dp", number(round(wide - size))),
        ("plus", number(size)),
    ]);
    let progress = F::object([
        ("name", text("progress")),
        ("only", words(&["current", "has:progress"])),
        (
            "style",
            F::object([
                ("height", number(size)),
                ("borderRadius", number(size / 2.)),
                ("width", width),
                ("background", text("$pageDotCurrent")),
            ]),
        ),
    ]);
    let style = F::object([
        ("width", number(size)),
        ("height", number(size)),
        ("marginX", number(round((pitch - size) / 2.))),
        ("borderRadius", number(size / 2.)),
        ("background", text("$pageDot")),
    ]);
    let when = list([
        condition(&["variant:prominent"], F::object([("background", other)])),
        condition(&["current", "!has:progress"], background("$pageDotCurrent")),
        condition(
            &["current", "has:progress"],
            F::object([("width", number(wide))]),
        ),
    ]);
    F::object([
        ("name", text("dot")),
        ("only", words(&["!slot:content"])),
        ("repeat", text("count")),
        ("style", style),
        ("when", when),
        ("parts", list([progress])),
    ])
}

pub(in super::super) fn page_indicator(f: &impl Measurements) -> Read<F> {
    let d = measures(f)?;
    let pictures = f.case("page-indicator.pictures", &["parts/pictures"])?;
    let [first, second, ..] = pictures.at("parts").at("pictures").items() else {
        return Err("Cannot read properties of undefined (reading 'x')".into());
    };
    let gap = round((value(second, "x")? - value(first, "x")? - value(first, "width")?) / 2.);
    let read = |id: &str| {
        f.case(
            id,
            &[
                "given/background",
                "scenes/light/measured",
                "scenes/dark/measured",
            ],
        )
    };
    let cases = [
        read("page-indicator.prominent")?,
        read("page-indicator.prominent.on-white")?,
    ];
    let capsule = film(f, "pageCapsule", &cases, "behind", None)?;
    let other = film(f, "pageDotOnCapsule", &cases, "dot.2", Some("behind"))?;
    let picture = F::object([
        ("name", text("picture")),
        ("only", words(&["slot:content"])),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([("marginX", number(gap)), ("color", text("$pageDot"))]),
        ),
        (
            "when",
            list([
                condition(
                    &["variant:prominent"],
                    F::object([("color", other.clone())]),
                ),
                condition(
                    &["current"],
                    F::object([("color", text("$pageDotCurrent"))]),
                ),
            ]),
        ),
        ("slot", text("item")),
    ]);
    let under = F::object([
        ("name", text("capsule")),
        ("only", words(&["variant:prominent"])),
        (
            "style",
            F::object([
                ("position", text("absolute")),
                ("left", number(0.)),
                ("top", number(0.)),
                ("right", number(0.)),
                ("bottom", number(0.)),
                ("background", capsule),
                ("borderRadius", number(d.height / 2.)),
            ]),
        ),
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("height", number(d.height)),
        ("paddingX", number(d.around)),
    ]);
    let when = list([condition(
        &["slot:content"],
        F::object([
            ("height", text("auto")),
            ("paddingY", first.at("y").clone()),
        ]),
    )]);
    Ok(F::object([
        ("source", text("pageControl")),
        ("defaults", F::object([("index", number(0.))])),
        (
            "open",
            list([F::object([
                ("if", words(&["!has:count", "!slot:content"])),
                ("what", text("The number of pages is not known")),
            ])]),
        ),
        (
            "root",
            F::object([
                ("name", text("dots")),
                ("source", text("measured")),
                ("style", style),
                ("when", when),
                ("parts", list([under, dot(&d, other), picture])),
            ]),
        ),
    ]))
}

pub(in super::super) fn page_dot(f: &impl Measurements) -> Read<F> {
    let id = "page-indicator.picture-one";
    let case = f.case(id, &["parts/pictures", "scenes/light/measured/dot.1"])?;
    let picture = case
        .at("parts")
        .at("pictures")
        .items()
        .first()
        .ok_or("missing page picture")?;
    let size = number(round(value(picture, "width")?));
    let dot = probe(&case, id, "dot.1")?;
    let mark = crate::marks::Mark {
        width: round(value(dot, "width")?),
        height: round(value(dot, "height")?),
        area: 0.,
        left: 0.,
        right: 0.,
        top: 0.,
        bottom: 0.,
    };
    let glyph = mark.draw("disc", "", 0., [[0.; 2]; 2])?;
    f.glyph(
        "page-dot",
        F::object([
            ("viewBox", text(&glyph.view)),
            ("d", text(&glyph.path)),
            ("source", text("drawn")),
        ]),
    )?;
    let style = F::object([
        ("width", size.clone()),
        ("height", size),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
    ]);
    let disc = F::object([
        ("name", text("disc")),
        ("only", words(&["!slot:content"])),
        ("glyph", text("page-dot")),
        (
            "style",
            F::object([
                ("width", number(mark.width)),
                ("height", number(mark.height)),
            ]),
        ),
    ]);
    let content = F::object([
        ("name", text("content")),
        ("only", words(&["slot:content"])),
        ("slot", text("content")),
        (
            "style",
            F::object([
                ("width", text("fill")),
                ("height", text("fill")),
                ("alignItems", text("stretch")),
            ]),
        ),
    ]);
    Ok(F::object([
        ("source", text("pageControl")),
        (
            "root",
            F::object([
                ("name", text("dot")),
                ("source", text("measured")),
                ("style", style),
                ("parts", list([disc, content])),
            ]),
        ),
    ]))
}
