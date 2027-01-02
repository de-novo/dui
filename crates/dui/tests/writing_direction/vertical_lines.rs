//! Lines of vertical text: their direction, upright characters and combined text.

use super::{document, document_measured, page};
use dui_layout::{DeterministicTextMeasurer, TextMeasure, TextMeasurer, TextStyle};

#[test]
fn vertical_writing_modes_turn_their_blocks_and_lines() {
    let page = page(
        concat!(
            r#"<div id="r" class="v" style="writing-mode:vertical-rl"><div id="r1" class="p">Ab</div><div id="r2" class="w">xy</div></div>"#,
            r#"<div id="l" class="v" style="writing-mode:vertical-lr"><div id="l1" class="p">Ab</div><div id="l2" class="w">xy</div></div>"#,
            r#"<div id="s" class="v" style="writing-mode:sideways-lr"><div id="s1" class="p">Ab</div><div id="s2" class="w">xy</div></div>"#,
            r#"<div id="t" class="v" style="writing-mode:vertical-rl;margin-left:7px;direction:rtl"><div id="t1" class="p">Ab</div></div>"#,
            r#"<div style="height:50px"><div id="a" style="writing-mode:vertical-rl">Ab cd</div></div><span id="h" style="display:inline-block">Ab cd</span>"#,
        ),
        ".v{height:120px}.p{padding-top:6px;padding-left:10px}.w{width:30px}",
    );
    // Chrome 159 rectangles. Blocks stack from the right in vertical-rl and from the left
    // in vertical-lr and sideways-lr; a width is the block size.
    assert_eq!(page.rect("r"), (0.0, 0.0, 60.0, 120.0));
    assert_eq!(page.rect("r1"), (30.0, 0.0, 30.0, 120.0));
    assert_eq!(page.rect("r2"), (0.0, 0.0, 30.0, 120.0));
    assert_eq!(page.rect("l1"), (0.0, 120.0, 30.0, 120.0));
    assert_eq!(page.rect("l2"), (30.0, 120.0, 30.0, 120.0));
    assert_eq!(page.rect("s1"), (0.0, 240.0, 30.0, 120.0));
    assert_eq!(page.rect("s2"), (30.0, 240.0, 30.0, 120.0));
    assert_eq!(page.rect("t"), (7.0, 360.0, 30.0, 120.0));
    assert_eq!(page.rect("t1"), (7.0, 360.0, 30.0, 120.0));
    // An auto inline size is fit-content: the line's length.
    let (_, _, width, height) = page.rect("a");
    assert_eq!((width, height), (20.0, page.rect("h").2));
    for id in ["r", "r1", "l1", "s1", "t1", "a"] {
        assert!(
            page.layout_unresolved(id).is_empty(),
            "{id}: {:?}",
            page.layout_unresolved(id)
        );
    }
    // The line of r1 is at its block-start, the right side, below the 6px padding at the
    // line start; its glyphs turn clockwise. In sideways-lr the line starts at the bottom
    // and turns the other way.
    let line = &page.text_lines("r1")[0];
    assert_eq!(line.turn, Some(dui_layout::GlyphTurn::Clockwise));
    assert_eq!((line.x, line.y, line.width), (10.0, 6.0, 20.0));
    let line = &page.text_lines("s1")[0];
    assert_eq!(line.turn, Some(dui_layout::GlyphTurn::CounterClockwise));
    assert_eq!(line.x, 10.0);
    assert!((line.y + line.height - 120.0).abs() < 0.01, "{line:?}");
    // In rtl the line starts at the bottom, past the padding at the top.
    let line = &page.text_lines("t1")[0];
    assert!((line.y + line.height - 120.0).abs() < 0.01, "{line:?}");
}

/// The deterministic measurer with the upright cell Chrome gives Arial at 16px, its ascent
/// and descent, 14 and 3 once rounded, and the 8.9px advance of its digits and of `a`.
pub(super) struct ArialCells(pub(super) DeterministicTextMeasurer);

impl TextMeasurer for ArialCells {
    fn measure(&mut self, text: &str, style: &TextStyle, limit: Option<f64>) -> TextMeasure {
        let mut measure = self.0.measure(text, style, limit);
        if limit.is_none() {
            measure.width = 8.9 * text.chars().count() as f64;
        }
        measure
    }

    fn upright_advance(&mut self, _ch: char, _style: &TextStyle) -> Option<f64> {
        Some(17.0)
    }

    fn first_available_font_metrics(&mut self, _style: &TextStyle) -> Option<(f64, f64)> {
        Some((14.484375, 3.390625))
    }

    fn shaped_font_metrics(&mut self, _text: &str, _style: &TextStyle) -> Option<(f64, f64)> {
        Some((14.484375, 3.390625))
    }
}

#[test]
fn upright_characters_take_cells_of_the_vertical_advance() {
    let html = concat!(
        "<!doctype html><html><head><style>body{margin:0;font:16px/24px Arial}",
        "div{writing-mode:vertical-rl;height:120px}</style></head><body>",
        r#"<div id="u" style="text-orientation:upright">Ab x</div>"#,
        r#"<div id="m">Ab 国x</div></body></html>"#,
    );
    let page = document_measured(
        html,
        None,
        &mut ArialCells(DeterministicTextMeasurer::default()),
    );
    // Chrome 159: each upright character of Arial 16px takes a 17px cell down the line.
    let cells: Vec<(String, f64, f64)> = page
        .text_lines("u")
        .iter()
        .map(|line| (line.text.clone(), line.y, line.height))
        .collect();
    let expected = [("A", 0.0), ("b", 17.0), (" ", 34.0), ("x", 51.0)];
    assert_eq!(cells.len(), expected.len(), "{cells:?}");
    for ((text, y, height), (want, top)) in cells.iter().zip(expected) {
        assert_eq!(text, want);
        assert!(
            (y - top).abs() < 1e-9 && (height - 17.0).abs() < 1e-9,
            "{cells:?}"
        );
    }
    // Chrome's cells span 4 to 21 across the 24px line: the font's 14px ascent and 3px
    // descent under 3px of leading on the right, its over side.
    for line in page.text_lines("u") {
        assert!((line.x + line.width / 2.0 - 12.5).abs() < 0.01, "{line:?}");
    }
    // With text-orientation mixed only the ideograph stands, after the sideways "Ab ".
    let lines = page.text_lines("m");
    let ideograph = lines.iter().find(|line| line.text == "国").expect("国");
    assert!((ideograph.height - 17.0).abs() < 0.01, "{ideograph:?}");
    assert!((ideograph.y - lines[0].height).abs() < 0.01, "{lines:?}");
    assert!(
        page.layout_unresolved("u").is_empty(),
        "{:?}",
        page.layout_unresolved("u")
    );
    // A measurer that does not know the vertical advance keeps the horizontal one and says so.
    let page = document(html, None);
    assert!(
        page.layout_unresolved("u")
            .iter()
            .any(|reason| reason.starts_with("verticalGlyphOrientation:")),
        "{:?}",
        page.layout_unresolved("u")
    );
}

#[test]
fn combined_text_is_set_across_one_cell_of_the_line() {
    let html = concat!(
        "<!doctype html><html><head><style>body{margin:0;font:16px/24px Arial}",
        "div{writing-mode:vertical-rl;height:120px}.c{text-combine-upright:all}</style></head>",
        r#"<body><div id="d"><span id="c" class="c">12</span>x<span id="e" class="c">1</span></div>"#,
        r#"<div id="f" class="c">ab</div><div id="g" style="text-combine-upright:digits 2">"#,
        r#"<span id="h">12</span></div></body></html>"#,
    );
    let page = document_measured(
        html,
        None,
        &mut ArialCells(DeterministicTextMeasurer::default()),
    );
    // Chrome 159: each combined box is one em down the line, the next text after it.
    let (_, y, _, height) = page.rect("c");
    assert_eq!((y, height), (0.0, 16.0));
    // Chrome's "x" is 8px; this measurer's is 8.9px, rounded up to Chrome's 1/64px.
    assert_eq!(page.rect("e").1, 16.0 + 8.90625);
    // "12" is 17.8px wide, more than 1.1em: squeezed to 17.6px, centred on the line's
    // text, which Chrome puts from 4 to 21 across the 24px line.
    let line = &page.text_lines("c")[0];
    assert_eq!(line.text, "12");
    assert_eq!(line.turn, None);
    let squeeze = line.squeeze.expect("squeezed");
    assert!((squeeze - 17.6 / 17.8).abs() < 1e-9, "{line:?}");
    assert!((line.width - 17.6).abs() < 1e-9, "{line:?}");
    let left = page.rect("c").0 + line.x;
    assert!((left - 3.7).abs() < 0.01, "{line:?}");
    // One digit fits, so it is centred unsqueezed.
    let line = &page.text_lines("e")[0];
    assert_eq!(line.squeeze, None);
    assert!((page.rect("e").0 + line.x - 8.05).abs() < 0.01, "{line:?}");
    assert!(
        page.layout_unresolved("c").is_empty(),
        "{:?}",
        page.layout_unresolved("c")
    );
    // Text straight in a block and `digits` are not combined here, and say so.
    for (id, reason) in [
        ("f", "combinedUprightText: only"),
        ("h", "combinedUprightText: `digits`"),
    ] {
        assert!(
            page.layout_unresolved(id)
                .iter()
                .any(|known| known.starts_with(reason)),
            "{id}: {:?}",
            page.layout_unresolved(id)
        );
    }
}
