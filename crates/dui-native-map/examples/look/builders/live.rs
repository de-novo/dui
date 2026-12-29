//! Measured UIKit indicators. The cursor uses active ink in both window states.
use super::*;

fn note(what: &str) -> F {
    F::object([("what", text(what))])
}
fn limited(test: &str, what: &str) -> F {
    F::object([("if", words(&[test])), ("what", text(what))])
}
fn background(color: &str) -> F {
    F::object([("background", text(color))])
}

pub(super) fn cursor(f: &impl Measurements) -> Read<F> {
    let id = "text-cursor";
    let case = f.case(
        id,
        &[
            "geometry/frame",
            "scenes/light/measured/ink",
            "scenes/dark/measured/ink",
        ],
    )?;
    let ink = |scheme: &str| {
        case.at("scenes")
            .at(scheme)
            .at("measured")
            .field("ink")
            .ok_or_else(|| format!("{id} has no ink in {scheme}"))
    };
    let light = ink("light")?;
    let dark = ink("dark")?;
    f.add(
        "cursor",
        F::object([
            ("light", light.at("color").clone()),
            ("dark", dark.at("color").clone()),
            ("source", text("measured")),
            ("author", text("accentColor")),
        ]),
    )?;
    let width = value(light, "width")?;
    let mut style = F::object([
        ("justifyContent", text("center")),
        ("alignItems", text("stretch")),
    ]);
    for (key, item) in frame(&case).pairs() {
        style.put(key, item.clone());
    }
    let bar = F::object([
        ("name", text("bar")),
        (
            "style",
            F::object([
                ("width", number(width)),
                ("borderRadius", number(width / 2.)),
                ("background", text("$cursor")),
            ]),
        ),
    ]);
    Ok(F::object([
        ("source", text("textCursor")),
        (
            "open",
            list([
                note(
                    "The height follows the text beside the cursor; that of a line in the font of the body is drawn",
                ),
                note("The blinking is motion"),
            ]),
        ),
        (
            "root",
            F::object([
                ("name", text("cursor")),
                ("source", text("measured")),
                ("style", style),
                ("parts", list([bar])),
            ]),
        ),
    ]))
}

fn indicator_color(f: &impl Measurements, suffix: &str, token: &str) -> Read<F> {
    let read = |ground: &str| {
        f.case(
            &format!("scrollbar{suffix}.on-{ground}"),
            &[
                "given/background",
                "scenes/light/measured/bar",
                "scenes/dark/measured/bar",
            ],
        )
    };
    let cases = [read("black")?, read("white")?];
    film(f, token, &cases, "bar", None)
}

// Derive the translucent foreground on two measured grounds. A page dot
// lies on the capsule itself, which differs for the two color schemes.
fn film(
    f: &impl Measurements,
    token: &str,
    cases: &[F; 2],
    name: &str,
    under: Option<&str>,
) -> Read<F> {
    let rgb = |s: &str| {
        let [r, g, b, _] = channels(s);
        [r, g, b].map(f64::from)
    };
    let sample = |scheme: &str| -> Read<F> {
        let [Some(first), Some(second)] = cases.each_ref().map(|c| {
            under
                .and_then(|key| c.at("scenes").at(scheme).at("measured").string(key))
                .or_else(|| c.at("given").string("background"))
                .map(rgb)
        }) else {
            return Err("Cannot read properties of undefined (reading 'slice')".into());
        };
        let grounds = [first, second];
        let [Some(a), Some(b)] = cases.each_ref().map(|c| {
            let bar = c.at("scenes").at(scheme).at("measured").at(name);
            bar.string("color").or_else(|| bar.text()).map(rgb)
        }) else {
            return Err("Cannot read properties of undefined (reading 'color')".into());
        };
        Ok(text(&crate::marks::between(grounds, [a, b])))
    };
    f.add(
        token,
        F::object([
            ("light", sample("light")?),
            ("dark", sample("dark")?),
            ("source", text("measured")),
        ]),
    )?;
    Ok(text(&format!("${token}")))
}

pub(super) fn scrollbar(f: &impl Measurements) -> Read<F> {
    let view = f.case(
        "scrollbar.on-white",
        &["geometry/frame", "parts/indicators"],
    )?;
    let long = f.case("scrollbar.long", &["parts/indicators"])?;
    let first = |case: &F| {
        case.at("parts")
            .at("indicators")
            .items()
            .first()
            .cloned()
            .ok_or("missing scroll indicator")
    };
    let indicator = first(&view)?;
    let rect = indicator.at("frame");
    let y = value(rect, "y")?;
    let right = round(value(frame(&view), "width")? - value(rect, "x")? - value(rect, "width")?);
    let style = F::object([
        ("position", text("absolute")),
        ("right", number(right)),
        ("top", number(y)),
        ("width", rect.at("width").clone()),
        ("minHeight", first(&long)?.at("frame").at("height").clone()),
        (
            "height",
            F::object([
                ("times", text("extent")),
                ("percent", number(100.)),
                ("dp", number(-2. * y)),
            ]),
        ),
        ("borderRadius", indicator.at("cornerRadius").clone()),
        ("background", indicator_color(f, "", "scrollIndicator")?),
    ]);
    let variant = |name: &str, token: &str| -> Read<F> {
        let color = indicator_color(f, &format!(".{name}"), token)?;
        Ok(condition(
            &[&format!("variant:{name}")],
            F::object([("background", color)]),
        ))
    };
    let bar = F::object([
        ("name", text("indicator")),
        ("source", text("measured")),
        ("only", words(&["has:extent"])),
        ("style", style),
        (
            "when",
            list([
                variant("black", "scrollIndicatorBlack")?,
                variant("white", "scrollIndicatorWhite")?,
            ]),
        ),
    ]);
    Ok(F::object([
        ("source", text("scrollView")),
        (
            "open",
            list([
                limited(
                    "has:extent",
                    "Where the indicator stands follows the scroll position; it fades away when nothing scrolls",
                ),
                limited(
                    "has:extent",
                    "The indicator along the bottom of a page that is wider than its view",
                ),
            ]),
        ),
        (
            "root",
            F::object([
                ("name", text("view")),
                (
                    "style",
                    F::object([
                        ("position", text("relative")),
                        ("direction", text("column")),
                        ("width", text("fill")),
                    ]),
                ),
                ("parts", list([slot("content", column()), bar])),
            ]),
        ),
    ]))
}

mod refresh;
pub(super) use refresh::loading;

mod pages;
pub(super) use pages::{page_dot, page_indicator};
