//! Boxes inside vertical lines and blocks, against the rectangles Chrome 161 gives.

use super::vertical_lines::ArialCells;
use super::*;

/// The text measurer of the scenes: a character is as wide as an Arial digit at 16px.
fn vertical(body: &str) -> Page {
    let html = format!(
        "<!doctype html><html><head><style>body{{margin:0;font:16px/24px Arial}}</style></head>\
         <body>{body}</body></html>"
    );
    let mut cells = ArialCells(DeterministicTextMeasurer::default());
    document_measured(&html, None, &mut cells)
}

type Rect = (f64, f64, f64, f64);

/// Chrome's edges are multiples of a 64th of a pixel.
fn assert_rects(page: &Page, expected: &[(&str, Rect)]) {
    for (id, want) in expected {
        let found = page.rect(id);
        let near = |found: f64, want: f64| (found - want).abs() < 0.04;
        assert!(
            near(found.0, want.0)
                && near(found.1, want.1)
                && near(found.2, want.2)
                && near(found.3, want.3),
            "{id}: {found:?}, Chrome {want:?}"
        );
        let reasons = page.layout_unresolved(id);
        assert!(reasons.is_empty(), "{id}: {reasons:?}");
    }
}

#[test]
fn a_writing_mode_of_its_own_places_boxes_in_the_physical_frame() {
    // A horizontal box in a vertical one is as wide as its content, its percentages are of the
    // physical sizes, and a vertical box inside it is turned again.
    let page = vertical(concat!(
        r#"<div id="r" style="writing-mode:vertical-rl;width:150px;height:100px"><div id="r1" style="writing-mode:horizontal-tb;padding:3px 0 0 6px"><div id="r2" style="height:20px"></div></div><div id="r3" style="width:30px"></div></div>"#,
        r#"<div id="l" style="writing-mode:vertical-lr;width:150px;height:100px"><div id="l1" style="writing-mode:horizontal-tb;width:40%;height:50%"><div id="l2" style="width:50%;height:10px;margin-left:5px"></div></div><div id="l3" style="width:30px"></div></div>"#,
        r#"<div id="v" style="writing-mode:vertical-rl;height:100px;width:90px"><div id="v1" style="width:10px"></div><div id="v2" style="writing-mode:vertical-lr;width:60px"><div id="v3" style="width:20px"></div><div id="v4" style="width:15px;height:30px"></div></div></div>"#,
        r#"<div id="d" style="writing-mode:vertical-rl;width:120px;height:80px"><div id="d1" style="writing-mode:horizontal-tb;width:70px"><div id="d2" style="height:9px"></div><div id="d3" style="writing-mode:vertical-lr;height:40px"><div id="d4" style="width:12px"></div></div></div></div>"#,
    ));
    assert_rects(
        &page,
        &[
            ("r1", (144.0, 0.0, 6.0, 23.0)),
            ("r2", (150.0, 3.0, 0.0, 20.0)),
            ("r3", (114.0, 0.0, 30.0, 100.0)),
            ("l1", (0.0, 100.0, 60.0, 50.0)),
            ("l2", (5.0, 100.0, 30.0, 10.0)),
            ("l3", (60.0, 100.0, 30.0, 100.0)),
            ("v1", (80.0, 200.0, 10.0, 100.0)),
            ("v2", (20.0, 200.0, 60.0, 100.0)),
            ("v3", (20.0, 200.0, 20.0, 100.0)),
            ("v4", (40.0, 200.0, 15.0, 30.0)),
            ("d1", (50.0, 300.0, 70.0, 49.0)),
            ("d2", (50.0, 300.0, 70.0, 9.0)),
            ("d3", (50.0, 309.0, 12.0, 40.0)),
            ("d4", (50.0, 309.0, 12.0, 40.0)),
        ],
    );
}

#[test]
fn replaced_elements_keep_their_physical_natural_size() {
    // The auto size is the natural one; a percentage height is of the length of the line and a
    // percentage width of the width of the container, or auto when that has none.
    let page = vertical(concat!(
        r#"<div id="r" style="writing-mode:vertical-rl;width:160px;height:140px"><canvas id="n" width="70" height="30" style="display:block"></canvas><canvas id="h" width="70" height="30" style="display:block;height:50%"></canvas><canvas id="w" width="70" height="30" style="display:block;width:25%"></canvas></div>"#,
        r#"<div id="a" style="writing-mode:vertical-rl;height:100px"><canvas id="p" width="50" height="40" style="display:block;width:50%"></canvas></div>"#,
    ));
    assert_rects(
        &page,
        &[
            ("n", (90.0, 0.0, 70.0, 30.0)),
            ("h", (-73.328125, 0.0, 163.328125, 70.0)),
            ("w", (-113.328125, 0.0, 40.0, 17.140625)),
            ("a", (0.0, 140.0, 50.0, 100.0)),
            ("p", (0.0, 140.0, 50.0, 40.0)),
        ],
    );
}

#[test]
fn atomic_boxes_of_a_vertical_lr_line_align_to_its_right() {
    // `top` is the over side of the line, which is on the right in vertical-lr too.
    let page = vertical(concat!(
        r#"<div id="r" style="writing-mode:vertical-rl;height:140px;line-height:40px"><span id="rs" style="padding:3px 2px 5px 4px;border-style:solid;border-width:2px 0 2px 3px">12</span></div>"#,
        r#"<div id="l" style="writing-mode:vertical-lr;height:140px;line-height:40px"><span id="ls" style="padding:3px 2px 5px 4px;border-style:solid;border-width:2px 0 2px 3px">12</span></div>"#,
        r#"<div id="u" style="writing-mode:vertical-lr;height:140px">1<i id="ub" style="display:inline-block;width:10px;height:14px;vertical-align:top"></i><i id="uc" style="display:inline-block;width:10px;height:14px;vertical-align:bottom"></i></div>"#,
    ));
    assert_rects(
        &page,
        &[
            ("r", (0.0, 0.0, 40.0, 140.0)),
            ("l", (0.0, 140.0, 40.0, 140.0)),
            ("ub", (14.0, 288.90625, 10.0, 14.0)),
            ("uc", (0.0, 302.90625, 10.0, 14.0)),
        ],
    );
}

#[test]
fn an_inline_horizontal_box_stands_centred_in_a_vertical_line() {
    // The box is an atomic one, centred on the central baseline of the line.
    let page = vertical(
        r#"<div id="r" style="writing-mode:vertical-rl;height:140px">1<span id="s" style="writing-mode:horizontal-tb"><i id="i" style="display:inline-block;width:30px;height:16px"></i></span>1</div>"#,
    );
    assert_rects(
        &page,
        &[
            ("r", (0.0, 0.0, 30.0, 140.0)),
            ("s", (0.0, 8.90625, 30.0, 24.0)),
            ("i", (0.0, 9.90625, 30.0, 16.0)),
        ],
    );
}

#[test]
fn an_inline_box_spans_the_font_across_a_vertical_line() {
    // Chrome: 26px across the 40px line in both directions, the font's 17px with the 3px and
    // 4px on the left and the 2px on the right, 5px from the left.
    let page = vertical(concat!(
        r#"<div id="r" style="writing-mode:vertical-rl;height:140px;line-height:40px"><span id="rs" class="b">12</span></div>"#,
        r#"<div id="l" style="writing-mode:vertical-lr;height:140px;line-height:40px"><span id="ls" class="b">12</span></div>"#,
        "<style>.b{padding:3px 2px 5px 4px;border:solid;border-width:2px 0 2px 3px}</style>",
    ));
    for id in ["rs", "ls"] {
        let model = &page.element(id).id;
        let node = find_box(&page.boxes, model).expect("inline box");
        let part = &node.inline_fragments[0];
        assert_eq!((node.x + part.x, part.width), (5.0, 26.0), "{id}");
        // The 17.8px of the digits, rounded up to Chrome's 1/64px, and 12px of padding and borders.
        assert_eq!(part.height, 29.8125, "{id}: {part:?}");
        assert!(!part.cut_top && !part.cut_bottom, "{id}: {part:?}");
        assert_eq!(page.layout_unresolved(id), Vec::<String>::new());
    }
}
