//! A shared text or link, application plates and action discs.
use super::*;
pub(super) mod marks;
use marks::sign;
const ID: &str = "share-sheet";
const LINK: &str = "share-sheet-link";
const IS_LINK: &str = "variant:link";
const X: f64 = 24.33;
const WIDTH: f64 = 70.;
const GAP: f64 = 18.33;

fn color(f: &impl Measurements, token: &str, key: &str) -> Read<F> {
    paint(f, token, ID, key, None)
}
fn line(f: &impl Measurements, y: f64) -> Read<F> {
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(X)),
        ("right", number(X)),
        ("top", number(y)),
        ("height", number(1.)),
        ("background", color(f, "shareLine", "line")?),
    ]);
    Ok(F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", style),
    ]))
}
fn card(f: &impl Measurements) -> Read<F> {
    let mut style = extend(
        F::object([
            ("position", text("absolute")),
            ("left", number(X)),
            ("top", number(X)),
            ("width", number(64.)),
            ("height", number(64.)),
        ]),
        corners(15.4, 15.4),
    );
    style.put("background", text("#ffffff"));
    style.put("color", paint(f, "shareMark", ID, "typed", Some("color"))?);
    style.put("overflow", text("hidden"));
    let picture = F::object([
        ("name", text("picture")),
        ("only", words(&["slot:image"])),
        (
            "style",
            F::object([
                ("width", text("fill")),
                ("height", text("fill")),
                ("alignItems", text("center")),
                ("justifyContent", text("center")),
            ]),
        ),
        ("slot", text("image")),
    ]);
    let typed = F::object([
        ("name", text("text")),
        ("only", words(&["!slot:image", "!variant:link"])),
        (
            "parts",
            list([sign(f, "typed", X, X)?, sign(f, "cursor", X, X)?]),
        ),
    ]);
    let link = F::object([
        ("name", text("link")),
        ("only", words(&["!slot:image", IS_LINK])),
        ("parts", list([sign(f, "compass", X, X)?])),
    ]);
    Ok(F::object([
        ("name", text("card")),
        ("style", style),
        ("parts", list([picture, typed, link])),
    ]))
}
fn shared(f: &impl Measurements) -> Read<F> {
    let card = card(f)?;
    let row = |name: &str, ink: F| {
        let mut style = F::object([
            ("fontSize", number(15.)),
            ("lineHeight", number(20.)),
            ("letterSpacing", number(0.)),
            ("whiteSpace", text("nowrap")),
        ]);
        if name == "title" {
            style.put("fontWeight", number(600.));
        }
        style.put("color", ink);
        F::object([
            ("name", text(name)),
            ("only", words(&[&format!("slot:{name}")])),
            ("style", style),
            ("slot", text(name)),
        ])
    };
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(103.33)),
        ("right", number(X)),
        ("top", number(X + 0.33)),
        ("height", number(64.)),
        ("direction", text("column")),
        ("justifyContent", text("center")),
    ]);
    let when = list([condition(
        &["slot:title"],
        F::object([("paddingBottom", number(2.))]),
    )]);
    let parts = list([
        row("title", text("$shareInk")),
        row(
            "label",
            paint(f, "shareSecond", ID, "words.label", Some("color"))?,
        ),
    ]);
    let labels = F::object([
        ("name", text("words")),
        ("style", style),
        ("when", when),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("name", text("shared")),
        ("source", text("measured")),
        ("parts", list([card, labels])),
    ]))
}

fn item(at: f64, name: &str, top: f64, picture: F, label: &str, gap: f64) -> F {
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(round(X + at * (WIDTH + GAP)))),
        ("top", number(top)),
        ("width", number(WIDTH)),
        ("direction", text("column")),
        ("alignItems", text("center")),
    ]);
    let font = F::object([
        ("fontSize", number(12.)),
        ("lineHeight", number(16.)),
        ("letterSpacing", number(0.12)),
        ("textAlign", text("center")),
        ("color", text("$shareInk")),
        ("marginTop", number(gap)),
        ("width", number(74.)),
        ("shrink", number(0.)),
    ]);
    let title = F::object([
        ("name", text("name")),
        ("text", text(label)),
        ("style", font),
    ]);
    F::object([
        ("name", text(name)),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([picture, title])),
    ])
}
fn applications(f: &impl Measurements) -> Read<[F; 2]> {
    let top = 120.33;
    let plate = |parts| {
        let mut style = extend(
            F::object([
                ("position", text("relative")),
                ("width", number(68.)),
                ("height", number(68.)),
                ("shrink", number(0.)),
            ]),
            corners(14.8, 14.8),
        );
        style.put("background", text("#ffffff"));
        style.put("boxShadow", text("0px 0px 16px 0px #00000010"));
        F::object([("name", text("plate")), ("style", style), ("parts", parts)])
    };
    let mark = sample(f, ID, "more")?;
    let h = n(&mark, "height")?;
    let w = n(&mark, "width")?;
    let x = n(&mark, "x")? - (X + WIDTH + GAP + 1.);
    let y = round(n(&mark, "y")? - top);
    let dots = list([0., 1., 2.].map(|at| {
        let style = F::object([
            ("position", text("absolute")),
            ("left", number(round(x + at * (w - h) / 2.))),
            ("top", number(y)),
            ("width", number(h)),
            ("height", number(h)),
            ("borderRadius", number(h / 2.)),
            ("background", mark.at("color").clone()),
        ]);
        F::object([("name", text("dot")), ("style", style)])
    }));
    Ok([
        item(0., "application", top, plate(list([])), "Reminders", 7.3),
        item(1., "more", top, plate(dots), "More", 7.3),
    ])
}
fn actions(f: &impl Measurements) -> Read<[F; 3]> {
    let top = 244.33;
    let axis = F::object([("alignment", number(0.5))]);
    let center = F::object([("x", axis.clone()), ("y", axis)]);
    let stop = |color, percent| {
        F::object([
            ("color", color),
            (
                "start",
                F::object([("value", number(percent)), ("unit", text("percent"))]),
            ),
        ])
    };
    let stops = list([
        stop(color(f, "shareDiscMiddle", "discMiddle")?, 30.),
        stop(color(f, "shareDisc", "disc")?, 100.),
    ]);
    let glow = F::object([
        ("kind", text("radialGradient")),
        ("shape", text("circle")),
        ("extent", text("closestSide")),
        ("center", center),
        ("stops", stops),
    ]);
    let layers = F::object([
        ("kind", text("fillLayers")),
        ("layers", list([F::object([("paint", glow)])])),
    ]);
    let style = F::object([
        ("position", text("relative")),
        ("width", number(WIDTH)),
        ("height", number(WIDTH)),
        ("shrink", number(0.)),
        ("borderRadius", number(WIDTH / 2.)),
        ("fillLayers", layers),
        ("color", text("$shareInk")),
    ]);
    let action = |at, name, key, label| -> Read<F> {
        let picture = sign(f, key, X + at * (WIDTH + GAP), top)?;
        let disc = F::object([
            ("name", text("disc")),
            ("style", style.clone()),
            ("parts", list([picture])),
        ]);
        Ok(item(at, name, top, disc, label, 5.3))
    };
    let copy = action(0., "copy", "pages", "Copy")?;
    let mut save = action(1., "save", "folder", "Save to Files")?;
    save.put("only", words(&["!variant:link"]));
    let mut read = action(1., "read", "glasses", "Add to Reading List")?;
    read.put("only", words(&[IS_LINK]));
    Ok([copy, save, read])
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    apart(f, "shareInk", ID, "words.copy")?;
    let mut style = extend(
        F::object([
            ("position", text("relative")),
            ("width", text("fill")),
            ("height", number(366.66)),
        ]),
        corners(38., 62.),
    );
    style.put("background", color(f, "shareSheet", "sheet")?);
    style.put("boxShadow", text(&rim(f, "shareRim", ID, "rim")?));
    let mut parts = vec![shared(f)?, line(f, 104.33)?];
    parts.extend(applications(f)?);
    parts.push(line(f, 227.33)?);
    parts.extend(actions(f)?);
    let open = list([
        gap(
            &[],
            "The pictures of applications are their own artwork; which of them stand in the row depends on the device",
        ),
        gap(
            &[IS_LINK, "!slot:title"],
            "The title and the picture that iOS loads from the page of a link",
        ),
        gap(
            &["slot:activities"],
            "Where iOS places the actions of the application among its own",
        ),
        gap(
            &[],
            "The glass material: its blur and its shadow; one measured fill is drawn, with the light along its edge",
        ),
        gap(
            &[],
            "Every mark is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves",
        ),
    ]);
    Ok(F::object([
        ("source", text("shareSheet")),
        ("open", open),
        (
            "root",
            F::object([
                ("name", text("sheet")),
                ("source", text("measured")),
                ("style", style),
                ("parts", F::List(parts)),
            ]),
        ),
    ]))
}
