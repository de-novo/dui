use super::*;
const BESIDE: &str = "columns";
const OVER: &str = "columns-over";
const END: &str = "columns-end";
const PLAIN: &str = "columns-plain";
const AT_END: &str = "has:end-sidebar";
const BARE: &str = "has:plain-sidebar";
const SHOWN: &[&str] = &["slot:pane", "!has:hiddenSidebar"];
const BUTTON: &str = "!has:no-button";
fn pane(f: &impl Measurements) -> Read<F> {
    let shadow = rim(f, BESIDE, "column")?;
    let mut style = extend(
        F::object([
            ("position", text("relative")),
            ("direction", text("column")),
            ("width", number(320.)),
            ("shrink", number(0.)),
            ("marginX", number(10.)),
            ("marginBottom", number(15.)),
            ("paddingStart", number(10.)),
        ]),
        corners(21., 21.),
    );
    style.put("background", own(f, "columnGlass", BESIDE, "panel")?);
    style.put("boxShadow", shadow);
    let mut plain = extend(
        F::object([
            ("marginX", number(0.)),
            ("marginBottom", number(0.)),
            ("paddingStart", number(0.)),
            ("paddingEnd", number(0.)),
        ]),
        corners(0., 0.),
    );
    plain.put("background", text("#00000000"));
    plain.put("boxShadow", text("none"));
    let when = list([
        condition(
            &["slot:supplementary"],
            F::object([("width", number(280.))]),
        ),
        condition(
            &[AT_END],
            F::object([("paddingStart", number(0.)), ("paddingEnd", number(10.))]),
        ),
        condition(
            &["has:no-button"],
            F::object([("paddingStart", number(0.)), ("paddingEnd", number(0.))]),
        ),
        condition(
            &["has:over"],
            F::object([
                ("position", text("absolute")),
                ("zIndex", number(1.)),
                ("left", number(0.)),
                ("top", number(0.)),
                ("bottom", number(0.)),
                ("background", own(f, "columnGlassOver", OVER, "panel")?),
            ]),
        ),
        condition(
            &["has:over", AT_END],
            F::object([("left", text("auto")), ("right", number(0.))]),
        ),
        condition(&[BARE], plain),
    ]);
    Ok(F::object([
        ("name", text("sidebar")),
        ("only", words(SHOWN)),
        ("style", style),
        ("when", when),
        ("slot", text("pane")),
    ]))
}
fn line(f: &impl Measurements, name: &str, only: &[&str]) -> Read<F> {
    let style = F::object([
        ("position", text("relative")),
        ("width", number(0.)),
        ("shrink", number(0.)),
    ]);
    let hairline = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("bottom", number(0.)),
        ("width", number(0.5)),
        ("background", own(f, "columnLine", PLAIN, "line")?),
    ]);
    let part = F::object([("name", text("line")), ("style", hairline)]);
    Ok(F::object([
        ("name", text(name)),
        ("only", words(only)),
        ("style", style),
        ("parts", list([part])),
    ]))
}
fn toggle(f: &impl Measurements, surface: &F) -> Read<[F; 3]> {
    let inside = sample(f, BESIDE, "toggle")?;
    let bare = sample(f, PLAIN, "toggle")?;
    let alone = sample(f, "columns-hidden", "toggle")?;
    let mirrored = sample(f, END, "toggle")?;
    let mark = placed(
        f,
        "column-sidebar",
        &alone,
        sidebar::draw(&alone, false)?,
        10.,
        0.,
    )?;
    let x = n(&inside, "x")?;
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(x)),
        ("top", number(n(&inside, "y")?)),
        ("width", number(n(&inside, "width")?)),
        ("height", number(n(&inside, "height")?)),
        ("color", text("$label")),
    ]);
    let right = round(dimension(f, END, "width")? - n(&mirrored, "x")? - n(&mirrored, "width")?);
    let scale = F::object([("scale", F::object([("x", number(-1.)), ("y", number(1.))]))]);
    let flip = F::object([("kind", text("transforms")), ("operations", list([scale]))]);
    let when = list([
        condition(&["has:over"], F::object([("zIndex", number(1.))])),
        condition(
            &["slot:supplementary"],
            F::object([("left", number(round(x - 320. + 280.)))]),
        ),
        condition(
            &[AT_END],
            F::object([
                ("left", text("auto")),
                ("right", number(right)),
                ("transform", flip),
            ]),
        ),
    ]);
    let button = F::object([
        ("name", text("column-button")),
        (
            "only",
            words(&[SHOWN[0], SHOWN[1], BUTTON, "!has:plain-sidebar"]),
        ),
        ("glyph", text("column-sidebar")),
        ("style", style),
        ("when", when),
    ]);
    let disc = |name: &str, only: &[&str], left| {
        let mut style = extend(
            F::object([
                ("position", text("absolute")),
                ("top", number(0.)),
                ("width", surface.at("height").clone()),
                ("color", text("$barButton")),
            ]),
            surface.clone(),
        );
        style.put("left", number(left));
        F::object([
            ("name", text(name)),
            ("only", words(only)),
            ("style", style),
            ("parts", list([mark.clone()])),
        ])
    };
    let offset = round(n(&bare, "x")? - n(&alone, "x")? + 10.);
    Ok([
        button,
        disc("column-disc", &[SHOWN[0], SHOWN[1], BUTTON, BARE], offset),
        disc("sidebar-button", &["has:hiddenSidebar", BUTTON], 10.),
    ])
}
fn expand(f: &impl Measurements, surface: &F) -> Read<F> {
    let m = F::object([
        ("x", number(11.5)),
        ("y", number(12.)),
        ("width", number(20.5)),
        ("height", number(20.5)),
    ]);
    let glyph = mark_shape(&m, "apartArrows", "", 2.)?;
    let style = extend(
        F::object([
            ("position", text("absolute")),
            ("left", number(10.)),
            ("top", number(0.)),
            ("width", surface.at("height").clone()),
            ("color", text("$barButton")),
        ]),
        surface.clone(),
    );
    let part = placed(f, "column-expand", &m, glyph, 0., 0.)?;
    Ok(F::object([
        ("name", text("expand-button")),
        ("only", words(&["has:expand-button"])),
        ("style", style),
        ("parts", list([part])),
    ]))
}
fn dim(f: &impl Measurements) -> Read<F> {
    let data = f.case(OVER, &["scenes/light/measured", "scenes/dark/measured"])?;
    let sample = |scheme, base: f64| -> Read<F> {
        let mut colors = [[0.; 3]; 2];
        for (out, key) in colors.iter_mut().zip(["page", "title"]) {
            let value = data.at("scenes").at(scheme).at("measured").at(key);
            let hex = value
                .string("color")
                .or_else(|| value.text())
                .ok_or("Cannot read properties of undefined (reading 'color')")?;
            let [r, g, b, _] = channels(hex);
            *out = [r, g, b].map(f64::from);
        }
        Ok(text(&crate::marks::between(
            [[base; 3], [255. - base; 3]],
            colors,
        )))
    };
    f.add(
        "columnScrim",
        F::object([
            ("light", sample("light", 255.)?),
            ("dark", sample("dark", 0.)?),
            ("source", text("measured")),
        ]),
    )?;
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("right", number(0.)),
        ("bottom", number(0.)),
        ("background", text("$columnScrim")),
    ]);
    Ok(F::object([
        ("name", text("scrim")),
        ("only", words(&[SHOWN[0], SHOWN[1], "has:over"])),
        ("style", style),
    ]))
}
pub(crate) fn wide(f: &impl Measurements, glass: &F, catalyst: &F) -> Read<F> {
    let surface = glass.at("surface");
    let mut inspector = catalyst
        .at("root")
        .at("parts")
        .items()
        .iter()
        .find(|p| p.string("name") == Some("inspector"))
        .cloned()
        .unwrap_or_else(|| F::object([]));
    inspector.put("source", text("catalyst"));
    let mut parts = vec![
        pane(f)?,
        line(f, "first-line", &[SHOWN[0], SHOWN[1], BARE])?,
    ];
    let second = F::object([
        ("direction", text("column")),
        ("shrink", number(0.)),
        ("width", number(267.5)),
    ]);
    let when = list([condition(
        &["has:hiddenSidebar"],
        F::object([("width", number(320.))]),
    )]);
    parts.push(F::object([
        ("name", text("second")),
        ("only", words(&["slot:supplementary"])),
        ("style", second),
        ("when", when),
        ("slot", text("supplementary")),
    ]));
    parts.push(line(f, "second-line", &["slot:supplementary"])?);
    let page = F::object([
        ("name", text("page")),
        (
            "style",
            F::object([("direction", text("column")), ("grow", number(1.))]),
        ),
        ("slot", text("content")),
    ]);
    let content = F::object([
        ("position", text("relative")),
        ("direction", text("column")),
        ("grow", number(1.)),
        ("shrink", number(1.)),
    ]);
    parts.push(F::object([
        ("name", text("content")),
        ("style", content),
        ("parts", list([page, expand(f, surface)?])),
    ]));
    parts.push(inspector);
    parts.push(dim(f)?);
    parts.extend(toggle(f, surface)?);
    let open = list([
        gap(
            &["slot:pane"],
            "The blur of the glass behind the first column, and how a dark one lets the page through",
        ),
        gap(
            &["slot:pane"],
            "The page of the application behind the panel of the first column, where iOS goes on with it",
        ),
        gap(
            &["has:hiddenSidebar", AT_END],
            "The place of the button at the other side, which the pictures do not show",
        ),
        gap(
            &["slot:pane", "slot:supplementary"],
            "The title of the second column, which iOS puts two and a half points further to the start beside the first",
        ),
        gap(
            &["slot:trailing-pane"],
            "The inspector of an iPad: the look has the one of Mac Catalyst",
        ),
        gap(&["slot:title"], OLD),
    ]);
    let when = list([condition(
        &[AT_END],
        F::object([("direction", text("row-reverse"))]),
    )]);
    let root = F::object([
        ("name", text("view")),
        ("source", text("measured")),
        ("style", view()),
        ("when", when),
        ("parts", F::List(parts)),
    ]);
    Ok(F::object([
        ("source", text("split")),
        ("open", open),
        ("root", root),
    ]))
}
