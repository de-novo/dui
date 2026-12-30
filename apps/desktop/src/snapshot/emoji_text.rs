//! Emoji in text that is drawn from the outlines of its glyphs. An emoji is a picture without one.
use super::zoomed_text::{DEVICE, declared, drawn_card, keyword, length, location};
use serde_json::{Value, json};

/// The black DejaVu Sans has faces such as U+1F600 of its own, but no rocket.
const TEXT: &str = "Up \u{1f680} now";
const ROW: u32 = 40;
const WIDTH: u32 = 160;
/// Font family, weight and style of each row, and what makes dui draw it from outlines. Whether a
/// bold or slanted face has to be made up differs between computers; the rest does not.
const ROWS: [(&str, u32, &str, Option<(&str, &str)>); 8] = [
    ("system-ui", 400, "normal", None),
    // `-webkit-font-smoothing: antialiased`, as in the header of AstroWind.
    (
        "system-ui",
        400,
        "normal",
        Some(("glyphSmoothing", "grayscale")),
    ),
    (
        "system-ui",
        700,
        "normal",
        Some(("glyphSmoothing", "grayscale")),
    ),
    ("system-ui", 400, "normal", Some(("glyphPlacement", "free"))),
    (
        "system-ui",
        400,
        "normal",
        Some(("glyphPlacement", "subpixel")),
    ),
    ("sans-serif", 600, "normal", None),
    ("sans-serif", 700, "normal", None),
    ("sans-serif", 400, "italic", None),
];

fn page() -> Value {
    let row = |(index, (family, weight, style, drawn)): (
        usize,
        &(&str, u32, &str, Option<(&str, &str)>),
    )| {
        let mut element = json!({
            "kind":"element", "id":format!("row{index}"), "tag":"div", "location":location(),
            "style":[
                keyword("display", "block"), keyword("fontFamily", family),
                length("fontSize", 16), length("height", ROW), length("lineHeight", ROW),
                declared("fontWeight", json!({"kind":"number","value":weight})),
                keyword("fontStyle", style),
            ],
            "children":[{"kind":"text","id":format!("row{index}/text"),"location":location(),
                "parts":[{"kind":"literal","value":TEXT}]}]
        });
        if let (Some((property, value)), Some(style)) = (drawn, element["style"].as_array_mut()) {
            style.push(keyword(property, value));
        }
        element
    };
    json!({
        "schemaVersion":1, "extractor":{"name":"test","version":"0"},
        "files":[{"path":"app.tsx","language":"typescript","sha256":"0".repeat(64)}],
        "components":[{"id":"Page","name":"Page","location":location(),"root":{
            "kind":"element", "id":"page", "tag":"main", "location":location(),
            "style":[keyword("display", "block")],
            "children":ROWS.iter().enumerate().map(row).collect::<Vec<_>>(),
        }}]
    })
}

#[test]
fn an_emoji_is_drawn_in_text_of_every_weight_and_slant() {
    let picture = drawn_card(page(), (WIDTH, ROW * ROWS.len() as u32), 1.0);
    let row_height = ROW * DEVICE as u32;
    let count = |row: usize, wanted: fn([u8; 4]) -> bool| {
        let top = row as u32 * row_height;
        (top..top + row_height)
            .flat_map(|y| (0..picture.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| wanted(picture.get_pixel(x, y).0))
            .count()
    };
    let colored = |[r, g, b, _]: [u8; 4]| r.max(g).max(b) - r.min(g).min(b) > 100;
    let black = |[r, g, b, _]: [u8; 4]| r.max(g).max(b) < 40;
    let plain = count(0, colored);
    assert!(
        plain > 1000,
        "{plain} pixels: is a color emoji font installed?"
    );
    let mut wrong = Vec::new();
    for (row, of) in ROWS.iter().enumerate() {
        let (emoji, text) = (count(row, colored), count(row, black));
        let line = format!("{of:?}: {emoji} of the emoji, {text} of the text");
        println!("{line}");
        if emoji.abs_diff(plain) * 20 >= plain || text <= 1000 {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{plain} in plain text, but {wrong:#?}");
}
