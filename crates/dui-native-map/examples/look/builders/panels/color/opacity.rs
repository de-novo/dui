//! A clipped checkerboard behind the alpha gradient.
use super::*;
fn board() -> F {
    let mut path = String::new();
    for row in 0..3 {
        for at in 0..40 {
            path.push_str(&format!(
                "M{} {}h12v12h-12Z",
                (at * 2 + row % 2) * 12,
                row * 12
            ));
        }
    }
    F::object([
        ("viewBox", text("0 0 960 36")),
        ("d", text(&path)),
        ("source", text("drawn")),
    ])
}
fn track(f: &impl Measurements) -> Read<F> {
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("width", number(960.)),
        ("height", number(36.)),
        ("color", color(f, "pickedBoard", "square")?),
    ]);
    let squares = F::object([
        ("name", text("squares")),
        ("glyph", text("color-board")),
        ("style", style),
    ]);
    let mut fade = full();
    let stops = list([
        F::object([
            ("color", text("$pickedColor/opaque/0")),
            ("start", percent(0.)),
        ]),
        F::object([
            ("color", text("$pickedColor/opaque")),
            ("start", percent(100.)),
        ]),
    ]);
    fade.put("fillLayers", fill(90., stops));
    let fade = F::object([("name", text("fade")), ("style", fade)]);
    let mut clip = full();
    clip.put("overflow", text("hidden"));
    clip.put("borderRadius", number(17.));
    let board = F::object([
        ("name", text("board")),
        ("style", clip),
        ("parts", list([squares, fade])),
    ]);
    let edge = (34. - 34.67) / 2.;
    let left = F::object([
        ("times", text("opacity")),
        ("percent", number(100.)),
        ("dp", number(-34.)),
        ("plus", number(edge)),
    ]);
    let handle = F::object([
        ("position", text("absolute")),
        ("left", left),
        ("top", number(edge)),
        ("width", number(34.67)),
        ("height", number(34.67)),
        ("borderRadius", number(34.67 / 2.)),
        ("border", number(3.)),
        ("borderColor", text("#ffffff")),
    ]);
    let knob = F::object([("name", text("knob")), ("style", handle)]);
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(16.)),
        ("right", number(108.)),
        ("top", number(39.67)),
        ("height", number(34.)),
    ]);
    Ok(F::object([
        ("name", text("track")),
        ("style", style),
        ("parts", list([board, knob])),
    ]))
}
pub(super) fn build(f: &impl Measurements) -> Read<F> {
    f.glyph("color-board", board())?;
    let title = F::object([
        ("position", text("absolute")),
        ("left", number(16.)),
        ("top", number(16.2)),
        ("fontSize", number(13.)),
        ("lineHeight", number(18.)),
        ("fontWeight", number(600.)),
        ("letterSpacing", number(0.)),
        ("whiteSpace", text("nowrap")),
        (
            "color",
            paint(f, "pickedHeading", ID, "words.heading", Some("color"))?,
        ),
    ]);
    let heading = F::object([
        ("name", text("heading")),
        ("text", text("OPACITY")),
        ("style", title),
    ]);
    let track = track(f)?;
    let frame = extend(
        F::object([
            ("position", text("absolute")),
            ("right", number(16.)),
            ("top", number(38.67)),
            ("width", number(76.)),
            ("height", number(36.)),
        ]),
        corners(9.4, 9.4),
    );
    let style = extend(
        frame,
        F::object([
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
            ("fontSize", number(17.)),
            ("lineHeight", text("normal")),
            ("fontWeight", number(500.)),
            ("letterSpacing", number(0.)),
            ("whiteSpace", text("nowrap")),
            ("color", ink(f)?),
            ("background", color(f, "pickedField", "field")?),
        ]),
    );
    let field = F::object([
        ("name", text("field")),
        ("text", text("{opacity}%")),
        ("style", style),
    ]);
    Ok(F::object([
        ("name", text("opacity")),
        ("source", text("measured")),
        ("only", words(&["!has:opaque"])),
        ("style", box_style(78.67)),
        ("parts", list([heading, track, field])),
    ]))
}
