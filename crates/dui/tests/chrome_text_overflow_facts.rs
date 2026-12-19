//! Chrome reference facts for inline overflow truncation (`text-overflow`).
//! The model is synthetic; the positions in `1582.chrome.json` were measured
//! from `1582.html` in the reference browser named inside that JSON file.

use dui_core::source_model::SourceModel;
use dui_layout::{
    BoxNode, BoxTree, LayoutInput, TextMeasurer, TextStyle, layout_model, measure_with_advances,
};
use serde_json::Value;

const ADVANCE: f64 = 12.041_666_666_666_666;
const TOLERANCE: f64 = 0.05;

struct ChromeMonoMeasurer;

impl TextMeasurer for ChromeMonoMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> dui_layout::TextMeasure {
        measure_with_advances(text, style, available_width, |value| {
            Some(value.chars().count() as f64 * (ADVANCE + style.font.letter_spacing.max(0.0)))
        })
        .expect("fixture widths are available")
    }

    fn uniform_ascii_advance(&self, word: &str, style: &TextStyle) -> Option<f64> {
        word.bytes()
            .all(|byte| byte.is_ascii_graphic())
            .then(|| ADVANCE + style.font.letter_spacing.max(0.0))
    }
}

fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_box(child, id))
}

fn number(value: &Value, path: &[&str]) -> f64 {
    let mut current = value;
    for key in path {
        current = &current[*key];
    }
    current.as_f64().expect(&path.join("."))
}

fn close(actual: f64, expected: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{label}: actual {actual}, reference {expected}"
    );
}

fn case_rect<'a>(facts: &'a Value, case: &str) -> &'a Value {
    &facts["cases"][case]["rect"]
}

fn relative_x(facts: &Value, case: &str, x: f64) -> f64 {
    x - number(case_rect(facts, case), &["x"])
}

fn relative_y(facts: &Value, case: &str, y: f64) -> f64 {
    y - number(case_rect(facts, case), &["y"])
}

fn assert_case_box(facts: &Value, tree: &BoxTree, case: &str) {
    let node = find_box(&tree.root, case).expect(case);
    let rect = case_rect(facts, case);
    close(node.x, number(rect, &["x"]), &format!("{case} box x"));
    close(node.y, number(rect, &["y"]), &format!("{case} box y"));
    close(
        node.width,
        number(rect, &["width"]),
        &format!("{case} box width"),
    );
    close(
        node.height,
        number(rect, &["height"]),
        &format!("{case} box height"),
    );
}

fn assert_ellipsis_at(tree: &BoxTree, case: &str, expected_x: f64) {
    let node = find_box(&tree.root, case).expect(case);
    assert_eq!(
        node.inline_ellipses.len(),
        1,
        "{case}: inlineEllipses {:?}",
        node.inline_ellipses
    );
    let ellipsis = &node.inline_ellipses[0];
    close(ellipsis.x, expected_x, &format!("{case} ellipsis x"));
    close(ellipsis.y, 0.0, &format!("{case} ellipsis y"));
    close(ellipsis.height, 24.0, &format!("{case} ellipsis height"));
}

fn box_exists(node: &BoxNode, id: &str) -> bool {
    node.id == id || node.children.iter().any(|child| box_exists(child, id))
}

fn visible_fragment<'a>(node: &'a BoxNode, text: &str) -> &'a dui_layout::TextLineFragment {
    node.text_lines
        .iter()
        .find(|fragment| fragment.text == text)
        .unwrap_or_else(|| panic!("fragment {text:?} missing from {:?}", node.text_lines))
}

#[test]
fn inline_truncation_matches_committed_chrome_text_positions() {
    let model: SourceModel =
        serde_json::from_str(include_str!("fixtures/chrome-facts/1582.model.json"))
            .expect("model fixture parses");
    dui_core::source_model::validate(&model).expect("model fixture validates");
    let facts: Value = serde_json::from_str(include_str!("fixtures/chrome-facts/1582.chrome.json"))
        .expect("chrome facts parse");
    let input = LayoutInput {
        component: "fixture".to_owned(),
        width: 200.0,
        height: 160.0,
        root_font_size: Some(16.0),
        font_scale: None,
        color_scheme: None,
    };
    let mut measurer = ChromeMonoMeasurer;
    let tree = layout_model(&model, &input, &mut measurer).expect("layout");
    let ellipsis_advance = number(&facts, &["probes", "ellipsis", "width"]);

    for case in ["overflowing", "fitting", "rtl", "atomic", "nested"] {
        assert_case_box(&facts, &tree, case);
    }

    let overflowing = find_box(&tree.root, "overflowing").expect("overflowing");
    assert!(
        overflowing.unresolved.is_empty(),
        "{:?}",
        overflowing.unresolved
    );
    let fragment = visible_fragment(overflowing, "abcd");
    let chrome = &facts["cases"]["overflowing"]["textNodes"][0]["rects"][1];
    close(
        fragment.x,
        relative_x(&facts, "overflowing", number(chrome, &["x"])),
        "overflowing text x",
    );
    close(
        fragment.y,
        relative_y(&facts, "overflowing", number(chrome, &["y"])),
        "overflowing text y",
    );
    close(
        fragment.width,
        number(chrome, &["width"]),
        "overflowing visible width",
    );
    assert_ellipsis_at(
        &tree,
        "overflowing",
        relative_x(
            &facts,
            "overflowing",
            number(chrome, &["x"]) + number(chrome, &["width"]),
        ),
    );

    let fitting = find_box(&tree.root, "fitting").expect("fitting");
    assert!(
        fitting.inline_ellipses.is_empty(),
        "{:?}",
        fitting.inline_ellipses
    );
    let fragment = visible_fragment(fitting, "abc");
    let chrome = &facts["cases"]["fitting"]["textNodes"][0]["rects"][0];
    close(
        fragment.x,
        relative_x(&facts, "fitting", number(chrome, &["x"])),
        "fitting text x",
    );
    close(
        fragment.y,
        relative_y(&facts, "fitting", number(chrome, &["y"])),
        "fitting text y",
    );
    close(
        fragment.width,
        number(chrome, &["width"]),
        "fitting text width",
    );

    let rtl = find_box(&tree.root, "rtl").expect("rtl");
    let fragment = visible_fragment(rtl, "ghij");
    let chrome = &facts["cases"]["rtl"]["textNodes"][0]["rects"][1];
    close(
        fragment.x,
        relative_x(&facts, "rtl", number(chrome, &["x"])),
        "rtl text x",
    );
    close(
        fragment.y,
        relative_y(&facts, "rtl", number(chrome, &["y"])),
        "rtl text y",
    );
    close(
        fragment.width,
        number(chrome, &["width"]),
        "rtl visible width",
    );
    assert_ellipsis_at(
        &tree,
        "rtl",
        relative_x(&facts, "rtl", number(chrome, &["x"]) - ellipsis_advance),
    );

    let atomic = find_box(&tree.root, "atomic").expect("atomic");
    assert_eq!(
        atomic
            .text_lines
            .iter()
            .filter(|fragment| fragment.node_id.is_some())
            .count(),
        1,
        "the atomic inline and following text are hidden as whole units: {:?}",
        atomic.text_lines
    );
    assert!(
        !atomic
            .text_lines
            .iter()
            .any(|fragment| fragment.text == "\u{fffc}"),
        "the internal atomic object placeholder is not painted text: {:?}",
        atomic.text_lines
    );
    assert!(
        !atomic
            .text_lines
            .iter()
            .any(|fragment| fragment.text == "z"),
        "text after the hidden atomic inline is hidden too: {:?}",
        atomic.text_lines
    );
    assert!(
        !box_exists(&tree.root, "atomic-child"),
        "the overflowing atomic inline box is hidden as one unit"
    );
    let fragment = visible_fragment(atomic, "aaa");
    let chrome = &facts["cases"]["atomic"]["textNodes"][0]["rects"][0];
    close(
        fragment.x,
        relative_x(&facts, "atomic", number(chrome, &["x"])),
        "atomic text x",
    );
    close(
        fragment.y,
        relative_y(&facts, "atomic", number(chrome, &["y"])),
        "atomic text y",
    );
    close(
        fragment.width,
        number(chrome, &["width"]),
        "atomic text width",
    );
    assert_ellipsis_at(
        &tree,
        "atomic",
        relative_x(
            &facts,
            "atomic",
            number(chrome, &["x"]) + number(chrome, &["width"]),
        ),
    );

    let nested = find_box(&tree.root, "nested").expect("nested");
    for (text, node_index, rect_index) in [
        ("aa", 0usize, 0usize),
        ("n", 1usize, 0usize),
        ("b", 2usize, 1usize),
    ] {
        let fragment = visible_fragment(nested, text);
        let chrome = &facts["cases"]["nested"]["textNodes"][node_index]["rects"][rect_index];
        close(
            fragment.x,
            relative_x(&facts, "nested", number(chrome, &["x"])),
            &format!("nested {text} x"),
        );
        close(
            fragment.y,
            relative_y(&facts, "nested", number(chrome, &["y"])),
            &format!("nested {text} y"),
        );
        close(
            fragment.width,
            number(chrome, &["width"]),
            &format!("nested {text} width"),
        );
    }
    let chrome = &facts["cases"]["nested"]["textNodes"][2]["rects"][1];
    assert_ellipsis_at(
        &tree,
        "nested",
        relative_x(
            &facts,
            "nested",
            number(chrome, &["x"]) + number(chrome, &["width"]),
        ),
    );
}
