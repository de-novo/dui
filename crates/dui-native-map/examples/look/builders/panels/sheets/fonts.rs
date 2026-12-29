//! The first screen of the measured system font list.
use super::*;
const ID: &str = "font-picker";
const FAMILIES: [&str; 12] = [
    "Academy Engraved LET",
    "Al Nile",
    "American Typewriter",
    "Apple Color Emoji",
    "Apple SD Gothic Neo",
    "Apple Symbols",
    "Arial",
    "Arial Hebrew",
    "Arial Rounded MT Bold",
    "Avenir",
    "Avenir Next",
    "Avenir Next Condensed",
];

fn microphone(m: &F) -> Read<F> {
    let w = n(m, "width")?;
    let h = n(m, "height")?;
    let mid = w / 2.;
    let bow = mid - 0.75;
    let base = round(h - 0.75);
    let path = format!(
        "M{} 3.2a2.45 2.45 0 0 1 4.9 0v6a2.45 2.45 0 0 1 -4.9 0ZM0.75 7.1v1.2a{1} {1} 0 0 0 {2} 0v-1.2M{3} {4}V{base}M{5} {base}h8",
        round(mid - 2.45),
        round(bow),
        round(2. * bow),
        round(mid),
        round(7.1 + 1.2 + bow),
        round(mid - 4.)
    );
    Ok(F::object([
        ("viewBox", text(&format!("0 0 {w} {h}"))),
        ("d", text(&path)),
        ("source", text("drawn")),
        ("stroke", number(1.5)),
    ]))
}
fn search(f: &impl Measurements) -> Read<F> {
    let glass = sample(f, ID, "magnifier")?;
    let speech = sample(f, ID, "microphone")?;
    let style = F::object([
        ("position", text("relative")),
        ("height", number(44.)),
        ("marginX", number(16.)),
        ("shrink", number(0.)),
        ("alignItems", text("center")),
        ("borderRadius", number(22.)),
        (
            "color",
            paint(f, "fontMark", ID, "magnifier", Some("color"))?,
        ),
        ("background", paint(f, "fontField", ID, "field", None)?),
        (
            "boxShadow",
            text(&format!(
                "{}, 0px 8px 32px 0px #00000010",
                rim(f, "fontFieldRim", ID, "field")?
            )),
        ),
    ]);
    let lens = placed(
        f,
        "font-magnifier",
        &glass,
        shape(&glass, "magnifier")?,
        16.,
        71.,
    )?;
    let prompt = typography(F::object([
        ("letterSpacing", number(0.2)),
        ("marginStart", number(39.6)),
        ("marginTop", number(1.)),
        (
            "color",
            paint(f, "fontPrompt", ID, "words.search", Some("color"))?,
        ),
    ]));
    let parts = list([
        lens,
        F::object([
            ("name", text("prompt")),
            ("text", text("Search")),
            ("style", prompt),
        ]),
        placed(
            f,
            "font-microphone",
            &speech,
            microphone(&speech)?,
            16.,
            71.,
        )?,
    ]);
    Ok(F::object([
        ("name", text("search")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]))
}
fn family((at, name): (usize, &str)) -> F {
    // Families with no Latin letters use the system face at their own baseline.
    let offset = match name {
        "Al Nile" => 2.6,
        "Apple Color Emoji" | "Arial Hebrew" => 2.4,
        _ => 0.,
    };
    let face = if offset == 0. {
        format!("\"{name}\", system-ui")
    } else {
        "system-ui".to_owned()
    };
    let mut style = typography(F::object([
        ("fontFamily", text(&face)),
        ("lineHeight", text("normal")),
        ("paddingTop", number(1.6 + offset)),
        ("height", number(if at == 0 { 52. } else { 53. })),
        ("shrink", number(0.)),
        ("marginX", number(16.)),
        ("alignItems", text("center")),
        ("color", text("$sheetInk")),
    ]));
    if at != 0 {
        style.put("borderTop", number(1.));
        style.put("borderColor", text("$fontLine"));
    }
    F::object([
        ("name", text("font")),
        ("source", text("measured")),
        ("text", text(name)),
        ("style", style),
    ])
}
pub(super) fn content(f: &impl Measurements) -> Read<[F; 3]> {
    let search = search(f)?;
    let style = typography(F::object([
        ("fontWeight", number(600.)),
        (
            "color",
            paint(f, "fontLetter", ID, "words.letter", Some("color"))?,
        ),
        ("marginStart", number(36.)),
        ("marginTop", number(43.4)),
        ("marginBottom", number(4.93)),
        ("shrink", number(0.)),
    ]));
    let letter = F::object([
        ("name", text("letter")),
        ("text", text("A")),
        ("source", text("measured")),
        ("style", style),
    ]);
    let mut style = extend(
        F::object([
            ("direction", text("column")),
            ("marginX", number(20.)),
            ("shrink", number(0.)),
        ]),
        corners(21.3, 21.3),
    );
    style.put("background", paint(f, "fontGroup", ID, "group", None)?);
    let rows = F::List(FAMILIES.into_iter().enumerate().map(family).collect());
    let fonts = F::object([
        ("name", text("fonts")),
        ("source", text("measured")),
        ("style", style),
        ("parts", rows),
    ]);
    Ok([search, letter, fonts])
}
