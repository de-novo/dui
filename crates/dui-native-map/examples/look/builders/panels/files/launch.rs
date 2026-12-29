//! The document launch page behind a scaled sheet of recent files.
use super::*;
const SCALE: f64 = 386. / 402.;
const ALONE: f64 = 530.67;
const BUTTONS: f64 = 406.;
fn color(f: &impl Measurements, token: &str, key: &str) -> Read<F> {
    paint(f, token, LAUNCH, key, None)
}
fn glass(f: &impl Measurements) -> Read<F> {
    let data = f.case(LAUNCH, &["scenes/light/measured", "scenes/dark/measured"])?;
    let fill = |scheme: &str, share: f64| -> Read<F> {
        let read = |name: &str| -> Read<[u8; 4]> {
            let hex = data
                .at("scenes")
                .at(scheme)
                .at("measured")
                .string(name)
                .ok_or_else(|| format!("{LAUNCH} has no {name} in {scheme}"))?;
            Ok(channels(hex))
        };
        let page = read("page")?;
        let sheet = read("sheet")?;
        let mut out = String::from("#");
        for (seen, base) in sheet.into_iter().zip(page).take(3) {
            let v = nearest((f64::from(seen) - (1. - share) * f64::from(base)) / share).min(255.)
                as i32;
            if v < 0 {
                out.push_str(&format!("-{:x}", -v));
            } else {
                out.push_str(&format!("{v:02x}"));
            }
        }
        out.push_str(&crate::marks::byte(255. * share));
        Ok(text(&out))
    };
    f.add(
        "launchSheet",
        F::object([
            ("light", fill("light", 0.69)?),
            ("dark", fill("dark", 0.75)?),
            ("source", text("measured")),
        ]),
    )?;
    let blur = F::object([
        ("kind", text("blur")),
        (
            "radius",
            F::object([("value", number(4.)), ("unit", text("dp"))]),
        ),
    ]);
    let saturate = F::object([("kind", text("saturate")), ("amount", number(2.))]);
    Ok(F::object([
        ("kind", text("filters")),
        ("operations", list([blur, saturate])),
    ]))
}
fn offer(f: &impl Measurements) -> Read<F> {
    let mut button = extend(
        typography(F::object([
            ("fontWeight", number(500.)),
            ("width", number(280.)),
            ("height", number(50.)),
            ("shrink", number(0.)),
            ("marginBottom", number(12.)),
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
        ])),
        corners(25., 25.),
    );
    button.put("background", text("$launchPage"));
    button.put("color", color(f, "launchInk", "ink")?);
    button.put("boxShadow", text(FLOAT));
    let first = F::object([
        ("background", color(f, "launchAction", "action")?),
        (
            "color",
            paint(f, "launchActionInk", LAUNCH, "words.action", Some("color"))?,
        ),
    ]);
    let action = F::object([
        ("name", text("action")),
        ("repeat", text("slot:actions")),
        ("source", text("measured")),
        ("style", button),
        ("when", list([condition(&["first"], first)])),
        ("slot", text("item")),
    ]);
    let font = typography(F::object([
        ("fontSize", number(64.)),
        ("lineHeight", number(72.7)),
        ("fontWeight", number(600.)),
        ("letterSpacing", text("normal")),
        ("position", text("relative")),
        ("top", number(-12.)),
        ("color", text("$launchTitle")),
    ]));
    let title = F::object([
        ("name", text("title")),
        ("slot", text("title")),
        ("source", text("measured")),
        ("style", font),
    ]);
    let group = F::object([
        ("direction", text("column")),
        ("position", text("relative")),
        ("top", number(-4.)),
        ("marginTop", number(31.)),
        ("marginBottom", number(-12.)),
    ]);
    let actions = F::object([
        ("name", text("actions")),
        ("only", words(&["slot:actions"])),
        ("style", group),
        ("parts", list([action])),
    ]);
    let style = F::object([
        ("direction", text("column")),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("position", text("absolute")),
        ("left", number(0.)),
        ("right", number(0.)),
        ("top", number(36.)),
        ("bottom", number(BUTTONS)),
    ]);
    Ok(F::object([
        ("name", text("offer")),
        ("style", style),
        ("when", alone("bottom")),
        ("parts", list([title, actions])),
    ]))
}
fn alone(key: &str) -> F {
    list([condition(
        &["!slot:actions"],
        F::object([(key, number(ALONE))]),
    )])
}
fn sheet(f: &impl Measurements) -> Read<F> {
    let mut style = extend(
        F::object([
            ("position", text("absolute")),
            ("left", number(8.)),
            ("right", number(8.)),
            ("bottom", number(8.)),
            ("height", number(BUTTONS)),
        ]),
        corners(38.4, 62.5),
    );
    style.put("background", text("$launchSheet"));
    style.put("backdropBlur", glass(f)?);
    style.put("color", text("$launchTitle"));
    style.put("boxShadow", text(FLOAT));
    let lens = sample(f, LAUNCH, "magnifier")?;
    f.glyph("launch-magnifier", shape(&lens, "magnifier")?)?;
    let tool = |name: &str, right: f64, mark: F| -> Read<F> {
        let style = F::object([
            ("position", text("absolute")),
            ("top", number(15.4)),
            ("right", number(round(right))),
            ("width", number(42.25)),
            ("height", number(42.25)),
            ("borderRadius", number(round(42.25 / 2.))),
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
            ("background", color(f, "launchTool", "tool")?),
            ("color", color(f, "launchInk", "ink")?),
        ]);
        Ok(F::object([
            ("name", text(name)),
            ("source", text("measured")),
            ("style", style),
            ("parts", list([mark])),
        ]))
    };
    let mut parts = vec![
        tool("options", 15.4 + 42.25 + 11.5, more(f, SCALE)?)?,
        tool(
            "search",
            15.4,
            icon("magnifier", "launch-magnifier", &lens, 1.)?,
        )?,
    ];
    parts.extend(
        Page {
            id: LAUNCH,
            prefix: "launch",
            scale: SCALE,
        }
        .parts(
            f,
            F::object([("top", text("50%")), ("marginTop", number(-66.2))]),
        )?,
    );
    Ok(F::object([
        ("name", text("sheet")),
        ("source", text("measured")),
        ("style", style),
        ("when", alone("height")),
        ("parts", F::List(parts)),
    ]))
}
fn fills(name: &str, key: &str) -> F {
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("right", number(0.)),
        ("bottom", number(0.)),
    ]);
    F::object([
        ("name", text(name)),
        ("only", words(&[&format!("slot:{key}")])),
        ("style", style),
        ("slot", text(key)),
    ])
}
fn page(side: f64, top: f64, extra: F) -> F {
    let base = F::object([
        ("position", text("absolute")),
        ("left", number(side)),
        ("right", number(side)),
        ("top", number(top)),
        ("bottom", number(8.)),
    ]);
    extend(extend(base, corners(32., 32.)), extra)
}
pub(in super::super) fn build(f: &impl Measurements) -> Read<F> {
    own(f, "launchPage", LAUNCH, "page")?;
    apart(f, "launchTitle", LAUNCH, "words.title")?;
    let style = F::object([
        ("position", text("relative")),
        ("width", text("fill")),
        ("height", number(dimension(f, LAUNCH, "height")?)),
        ("overflow", text("hidden")),
        (
            "background",
            F::object([
                ("author", text("background")),
                ("else", color(f, "launchScreen", "window")?),
            ]),
        ),
    ]);
    let behind = F::object([
        ("name", text("behind")),
        ("only", words(&["!slot:background", "!styled:background"])),
        ("source", text("measured")),
        (
            "style",
            page(
                12.,
                67.,
                F::object([("background", color(f, "launchBehind", "beside")?)]),
            ),
        ),
    ]);
    let front = F::object([
        ("name", text("page")),
        ("source", text("measured")),
        (
            "style",
            page(
                36.,
                36.,
                F::object([
                    ("background", text("$launchPage")),
                    ("boxShadow", text(FLOAT)),
                ]),
            ),
        ),
    ]);
    let parts = list([
        fills("background", "background"),
        behind,
        fills("behind-page", "background-accessory"),
        front,
        offer(f)?,
        fills("over-page", "foreground-accessory"),
        sheet(f)?,
    ]);
    let root = F::object([
        ("name", text("screen")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]);
    let open = list([
        gap(&[], FILES),
        gap(&[], DRAWN),
        gap(
            &["!slot:title"],
            "The name of the application, which iOS writes where it gives no title",
        ),
        gap(
            &[],
            "The height of the sheet of files on a screen of another size",
        ),
        gap(
            &["slot:background-accessory|foreground-accessory"],
            "What iOS cuts of the views behind and in front of the page, which the simulated iPhone has not been measured with",
        ),
        gap(
            &[],
            "The glass material: the light on its edges, and how it goes beyond the strongest colors",
        ),
    ]);
    Ok(F::object([
        ("source", text("launchScreen")),
        ("open", open),
        ("root", root),
    ]))
}
