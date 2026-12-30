//! Emoji in text whose bold or slanted face is made up. Such text is drawn from the outlines of
//! its glyphs, and an emoji is a picture without one.
use super::zoomed_text::{DEVICE, declared, drawn_card, keyword, length, location};
use serde_json::{Value, json};

/// The black DejaVu Sans has faces such as U+1F600 of its own, but no rocket.
const TEXT: &str = "Up \u{1f680} now";
const ROW: u32 = 40;
const WIDTH: u32 = 160;
/// Font family, weight and style of each row, and where its glyphs stand. Which computer has a
/// bold or slanted face of its own differs; glyphs that stand free come from outlines on all.
const ROWS: [(&str, u32, &str, &str); 7] = [
    ("system-ui", 400, "normal", "auto"),
    ("system-ui", 400, "normal", "free"),
    ("system-ui", 700, "normal", "free"),
    ("system-ui", 700, "normal", "auto"),
    ("sans-serif", 600, "normal", "auto"),
    ("sans-serif", 700, "normal", "auto"),
    ("sans-serif", 400, "italic", "auto"),
];

fn page() -> Value {
    let row = |(index, (family, weight, style, place)): (usize, &(&str, u32, &str, &str))| {
        json!({
            "kind":"element", "id":format!("row{index}"), "tag":"div", "location":location(),
            "style":[
                keyword("display", "block"), keyword("fontFamily", family),
                length("fontSize", 16), length("height", ROW), length("lineHeight", ROW),
                declared("fontWeight", json!({"kind":"number","value":weight})),
                keyword("fontStyle", style), keyword("glyphPlacement", place),
            ],
            "children":[{"kind":"text","id":format!("row{index}/text"),"location":location(),
                "parts":[{"kind":"literal","value":TEXT}]}]
        })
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
