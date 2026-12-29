//! AppKit lists both a view and its painted image for every palette item.
//! Read even-numbered entries and compare the pitches of two menu widths.
use super::*;
const PALETTE: &str = "menu-palette";
const PICTURES: &str = "menu-palette-pictures";
struct Room {
    start: f64,
    gap: f64,
    item: f64,
    asked: f64,
    given: f64,
    more: f64,
}
fn bounds(f: &impl Measurements, id: &str) -> Read<F> {
    let case = f.case(id, &["parts/corners"])?;
    case.at("parts")
        .at("corners")
        .items()
        .iter()
        .find(|v| {
            v.at("width").number().is_some_and(|w| w > 0.)
                && v.at("radius").number().is_some_and(|r| r < 10.)
        })
        .cloned()
        .ok_or_else(|| format!("missing palette box in {id}"))
}
fn room(f: &impl Measurements) -> Read<Room> {
    let count = |id| -> Read<f64> {
        Ok(f.case(id, &["parts/images"])?
            .at("parts")
            .at("images")
            .items()
            .len()
            .div_ceil(2) as f64)
    };
    let many = "menu-palette-many";
    let n = count(many)?;
    let w = width(f, many)?;
    let pitch = (w - width(f, PALETTE)?) / (n - count(PALETTE)?);
    let wide = "menu-palette-wide";
    let gap = nearest(
        value(&image(f, wide, 2)?, "x")?
            - value(&image(f, wide, 0)?, "x")?
            - value(&bounds(f, wide)?, "width")?,
    );
    let two = "menu-palette-two";
    let first = image(f, two, 0)?;
    let start =
        value(&first, "x")? + value(&first, "width")? / 2. - value(&bounds(f, two)?, "width")? / 2.;
    let tight = round(w - start - n * value(&bounds(f, many)?, "width")? - (n - 1.) * gap);
    let asked = round(w - start - n * pitch + gap);
    Ok(Room {
        start,
        gap,
        item: pitch - gap,
        asked,
        given: tight - asked,
        more: start - tight,
    })
}

pub(super) fn row(f: &impl Measurements) -> Read<F> {
    let r = room(f)?;
    let pad = (value(&geometry(f, PALETTE)?, "height")?
        - value(&geometry(f, MENU)?, "height")?
        - value(&bounds(f, PALETTE)?, "height")?)
        / 2.;
    let style = F::object([
        ("width", text("fill")),
        ("paddingStart", number(r.start)),
        ("paddingEnd", number(r.asked)),
        ("paddingY", number(pad)),
    ]);
    let flow = F::object([
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("minWidth", number(0.)),
        ("gap", number(r.gap)),
    ]);
    let items = F::object([
        ("name", text("items")),
        ("style", flow),
        ("slot", text("content")),
    ]);
    let end = F::object([
        ("name", text("end")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("width", text("100%")),
                ("maxWidth", number(r.given)),
                ("shrink", number(0.)),
            ]),
        ),
    ]);
    let wide = F::object([
        ("name", text("wide-end")),
        ("source", text("measured")),
        (
            "style",
            F::object([
                ("grow", number(1000.)),
                ("width", number(0.)),
                ("maxWidth", number(r.more)),
            ]),
        ),
    ]);
    let root = F::object([
        ("name", text("row")),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([items, end, wide])),
    ]);
    Ok(F::object([("source", text("menuPalette")), ("root", root)]))
}

pub(super) fn swatch(f: &impl Measurements) -> Read<F> {
    let d = value(&image(f, PALETTE, 0)?, "width")? + 1.;
    let item = room(f)?.item;
    let colors = bounds(f, PALETTE)?;
    let pictures = bounds(f, PICTURES)?;
    let picture = image(f, PICTURES, 0)?;
    let id = "menu-palette-chosen";
    let mark = sample(f, id, "mark")?;
    let chosen = image(f, id, 2)?;
    let origin = [value(&chosen, "x")? - 0.5, value(&chosen, "y")? - 0.5];
    let mut drawn = placed(
        f,
        "palette-check",
        &mark,
        shape(&mark, "check", "")?,
        origin,
    )?;
    drawn.put("color", text("#ffffff"));
    let style = F::object([
        ("position", text("relative")),
        ("grow", number(1.)),
        ("shrink", number(1.)),
        ("minWidth", number(0.)),
        ("width", number(item)),
        ("height", colors.at("height").clone()),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        ("borderRadius", colors.at("radius").clone()),
    ]);
    let when = list([
        condition(
            &["slot:icon"],
            F::object([
                ("width", number(value(&picture, "width")? + 8.)),
                ("height", pictures.at("height").clone()),
            ]),
        ),
        condition(
            &["slot:icon", "checked"],
            F::object([(
                "background",
                F::Text(f.color("paletteChosen", PICTURES, "ground")?),
            )]),
        ),
    ]);
    let author = F::object([("author", text("accentColor")), ("else", text("$label"))]);
    let circle = F::object([
        ("position", text("absolute")),
        ("width", number(d)),
        ("height", number(d)),
        ("left", text("50%")),
        ("top", text("50%")),
        ("marginStart", number(-d / 2.)),
        ("marginTop", number(-d / 2.)),
        ("borderRadius", number(d / 2.)),
        ("background", author),
        ("pixelSnapping", text("none")),
    ]);
    let inner = F::object([
        ("position", text("absolute")),
        ("inset", number(1.)),
        ("borderRadius", number(d / 2. - 1.)),
        ("background", text("#ffffff33")),
    ]);
    let inside = F::object([
        ("name", text("inside")),
        ("source", text("measured")),
        ("style", inner),
    ]);
    let check = F::object([
        ("name", text("check")),
        ("source", text("measured")),
        ("only", words(&["checked"])),
        ("glyph", text("palette-check")),
        ("style", drawn),
    ]);
    let disc = F::object([
        ("name", text("disc")),
        ("source", text("measured")),
        ("only", words(&["!slot:icon"])),
        ("style", circle),
        ("parts", list([inside, check])),
    ]);
    let (w, h) = (picture.at("width"), picture.at("height"));
    let center = F::object([
        ("width", w.clone()),
        ("height", h.clone()),
        ("shrink", number(0.)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
    ]);
    let disabled = condition(&["disabled"], F::object([("opacity", number(0.4))]));
    let icon = F::object([
        ("name", text("icon")),
        ("source", text("measured")),
        ("only", words(&["slot:icon"])),
        ("style", center),
        ("when", list([disabled])),
        ("fills", list([w.clone(), h.clone()])),
        ("slot", text("icon")),
    ]);
    let root = F::object([
        ("name", text("item")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", list([disc, icon])),
    ]);
    let open = list([F::object([
        ("if", words(&["checked", "!slot:icon"])),
        ("what", note("The check mark")),
    ])]);
    Ok(F::object([
        ("source", text("menuPalette")),
        ("open", open),
        ("root", root),
    ]))
}
