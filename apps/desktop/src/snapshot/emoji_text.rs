//! Emoji in text whose bold or slanted face is made up. Such text is drawn from the outlines of
//! its glyphs, and an emoji is a picture without one.
use super::zoomed_text::{DEVICE, declared, drawn_card, keyword, length, location};
use serde_json::{Value, json};

/// The black DejaVu Sans has faces such as U+1F600 of its own, but no rocket.
const TEXT: &str = "Up \u{1f680} now";
const ROW: u32 = 40;
const WIDTH: u32 = 160;
/// Font weight and style of each row.
const ROWS: [(u32, &str); 4] = [
    (400, "normal"),
    (600, "normal"),
    (700, "normal"),
    (400, "italic"),
];

fn page() -> Value {
    let row = |(index, (weight, style)): (usize, &(u32, &str))| {
        json!({
            "kind":"element", "id":format!("row{index}"), "tag":"div", "location":location(),
            "style":[
                keyword("display", "block"), keyword("fontFamily", "system-ui"),
                length("fontSize", 16), length("height", ROW), length("lineHeight", ROW),
                declared("fontWeight", json!({"kind":"number","value":weight})),
                keyword("fontStyle", style),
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
    for (row, (weight, style)) in ROWS.iter().enumerate() {
        let (emoji, text) = (count(row, colored), count(row, black));
        println!("{weight} {style}: {emoji} of the emoji, {text} of the text");
        assert!(
            emoji.abs_diff(plain) * 20 < plain,
            "{weight} {style}: {emoji}, not {plain}"
        );
        assert!(text > 1000, "{weight} {style}: {text} pixels of text");
    }
}
