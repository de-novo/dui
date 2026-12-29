//! Pages with one element whose box is not known, between two blocks that do not depend on it.

use super::*;
use crate::{indexing::measurement_elements, measurement_boxes};
use serde_json::Map;

const BEFORE: &str = "/html[1]/body[1]/main[1]/div[1]";
const AFTER: &str = "/html[1]/body[1]/main[1]/div[2]";

/// The metrics of Liberation Sans, the sans-serif of the measured Chrome: ascent 0.905 em,
/// descent 0.212 em and line gap 0.033 em, each in whole pixels as Chrome takes them.
#[derive(Default)]
struct LiberationSans(dui_layout::DeterministicTextMeasurer);

impl dui_layout::TextMeasurer for LiberationSans {
    fn measure(
        &mut self,
        text: &str,
        style: &dui_layout::TextStyle,
        available_width: Option<f64>,
    ) -> dui_layout::TextMeasure {
        self.0.measure(text, style, available_width)
    }

    fn inner(&mut self) -> Option<&mut dyn dui_layout::TextMeasurer> {
        Some(&mut self.0)
    }

    fn font_metrics(&mut self, style: &dui_layout::TextStyle) -> dui_layout::FontMetrics {
        dui_layout::FontMetrics {
            normal_line_height: self
                .shaped_font_metrics("", style)
                .map(|(ascent, descent)| ascent + descent),
            ..self.0.font_metrics(style)
        }
    }

    fn first_available_font_metrics(
        &mut self,
        style: &dui_layout::TextStyle,
    ) -> Option<(f64, f64)> {
        let size = style.font.size;
        Some(((0.905 * size).round(), (0.212 * size).round()))
    }

    fn shaped_font_metrics(
        &mut self,
        _text: &str,
        style: &dui_layout::TextStyle,
    ) -> Option<(f64, f64)> {
        let (ascent, descent) = self.first_available_font_metrics(style)?;
        let gap = (0.033 * style.font.size).round() / 2.0;
        Some((ascent + gap, descent + gap))
    }
}

/// The boxes and the unknown rows of a page with `target` between two blocks of 1200 px.
fn read_page(target: sm::Element, size: (f64, f64)) -> (Map<String, Value>, Vec<Value>) {
    read_page_in(target, size, |_, _| ())
}

/// The same with `change` applied to the box around the three, and to the last block.
fn read_page_in(
    mut target: sm::Element,
    (width, height): (f64, f64),
    change: impl Fn(&mut sm::Element, &mut sm::Element),
) -> (Map<String, Value>, Vec<Value>) {
    use sm::StyleProperty as P;
    let path = format!("/html[1]/body[1]/main[1]/{}[1]", target.tag);
    xpath(&mut target, &path);
    let block = |id: &str, path: &str| {
        let mut block = element(id, "div", vec![]);
        xpath(&mut block, path);
        px_style(&mut block, P::Height, 1200.0);
        block
    };
    let mut main = element("main", "main", vec![]);
    let mut after = block("after", AFTER);
    change(&mut main, &mut after);
    main.children = [block("before", BEFORE), target, after]
        .map(sm::Node::Element)
        .into();
    xpath(&mut main, "/html[1]/body[1]/main[1]");
    let mut body = element("body", "body", vec![sm::Node::Element(main)]);
    xpath(&mut body, "/html[1]/body[1]");
    for margin in [P::MarginTop, P::MarginBottom, P::MarginStart, P::MarginEnd] {
        px_style(&mut body, margin, 0.0);
    }
    let mut html = element("html", "html", vec![sm::Node::Element(body)]);
    xpath(&mut html, "/html[1]");
    let mut model =
        super::scrollbar_reads::scrollbar_chrome_probe_model(sm::ScrollbarEnvironment {
            kind: sm::ScrollbarType::Overlay,
            auto_thickness: None,
            thin_thickness: None,
        });
    model.components[0].root = sm::Node::Element(html);
    let input = dui_layout::LayoutInput {
        component: "probe".to_owned(),
        width,
        height,
        root_font_size: None,
        font_scale: None,
        color_scheme: None,
        zoom: None,
    };
    let mut measurer = LiberationSans::default();
    let (tree, facts) =
        dui_layout::layout_model_with_facts(&model, &input, &mut measurer).expect("a page");
    let evidence = crate::geometry_evidence(&model.components[0].root);
    let index = measurement_elements(&evidence, None, None, None);
    measurement_boxes(
        index,
        &tree,
        &facts,
        &Default::default(),
        false,
        None,
        &BTreeSet::from([BEFORE, AFTER, path.as_str()]),
    )
}

/// The section of #2762 below a block of 1200 px, with `placeholder` as its given height.
#[test]
fn a_near_section_has_its_box_only_after_the_first_frame() {
    use sm::StyleProperty as P;
    let section = |visibility: &str, placeholder: f64| {
        let mut content = element("content", "div", vec![]);
        px_style(&mut content, P::Height, 700.0);
        let mut section = element("section", "section", vec![sm::Node::Element(content)]);
        keyword_style(
            &mut section,
            P::ContentVisibility,
            "content-visibility",
            visibility,
        );
        px_style(&mut section, P::ContainedIntrinsicHeight, placeholder);
        section
    };
    const SECTION: &str = "/html[1]/body[1]/main[1]/section[1]";
    for size in [(390.0, 844.0), (1440.0, 920.0)] {
        let (boxes, unknown) = read_page(section("auto", 200.0), size);
        assert!(known(&boxes, BEFORE).is_some());
        for (path, expected) in [
            (SECTION, (0.0, 1200.0, size.0, 700.0)),
            (AFTER, (0.0, 1900.0, size.0, 1200.0)),
        ] {
            assert!(known(&boxes, path).is_none(), "{path}: {boxes:?}");
            assert_eq!(place(&boxes[path]["afterFrame"]), expected, "{path}");
        }
        assert!(unknown.iter().any(|row| row["xpath"] == SECTION));
        // The page is as high as its contents, which is not known before the first frame.
        assert_eq!(metric(&boxes["/html[1]"]["afterFrame"], "height"), 3100.0);

        // Its own placeholder does not move a section, only what comes after it.
        let (boxes, _) = read_page(section("auto", 9000.0), size);
        assert_eq!(metric(&boxes[SECTION]["afterFrame"], "height"), 700.0);

        let (boxes, _) = read_page(section("hidden", 200.0), size);
        assert_eq!(
            known(&boxes, SECTION).map(place),
            Some((0.0, 1200.0, size.0, 200.0))
        );
        assert!(boxes.values().all(|entry| entry["afterFrame"].is_null()));
    }
    // A window so low that the section starts further down than 2.5 of its heights.
    let (boxes, unknown) = read_page(section("auto", 200.0), (1440.0, 480.0));
    assert!(boxes.values().all(|entry| entry["afterFrame"].is_null()));
    let row = unknown.iter().find(|row| row["xpath"] == SECTION);
    let reasons = row.expect("a reason")["reasons"].to_string();
    assert!(reasons.contains("2.50 viewport heights"), "{reasons}");
}

fn known<'a>(boxes: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    boxes.get(path).filter(|value| value.get("y").is_some())
}

fn place(value: &Value) -> (f64, f64, f64, f64) {
    let read = |key: &str| metric(value, key);
    (read("x"), read("y"), read("width"), read("height"))
}

/// A field with the style that the browser gives it, and no width.
fn field() -> sm::Element {
    use sm::StyleProperty as P;
    let mut field = element("field", "input", vec![]);
    px_style(&mut field, P::FontSize, 40.0 / 3.0);
    px_style(&mut field, P::BorderWidth, 2.0);
    keyword_style(&mut field, P::BorderStyle, "border-style", "inset");
    for (side, padding) in [
        (P::PaddingTop, 1.0),
        (P::PaddingBottom, 1.0),
        (P::PaddingStart, 2.0),
        (P::PaddingEnd, 2.0),
    ] {
        px_style(&mut field, side, padding);
    }
    field
}

const SIZES: [(f64, f64); 2] = [(390.0, 844.0), (1440.0, 920.0)];

/// Only the width of the field is unknown. The line it stands on has the same height with any
/// width, so the page around it is known, and the field itself keeps its reason.
///
/// Chrome 159.0.8154.112 on Linux at both sizes: the field at y 1200, 185 by 21 px, the block
/// after it at y 1221, and a page 2421 px high.
#[test]
fn a_field_of_unknown_width_leaves_the_page_around_it_known() {
    for size in SIZES {
        let (boxes, unresolved) = read_page(field(), size);
        let (before, after) = (
            known(&boxes, BEFORE).unwrap(),
            known(&boxes, AFTER).unwrap(),
        );
        assert_eq!(place(before), (0.0, 0.0, size.0, 1200.0));
        assert_eq!(place(after), (0.0, 1221.0, size.0, 1200.0));
        let page = known(&boxes, "/html[1]").unwrap();
        assert_eq!(metric(page, "height"), 2421.0);
        assert_eq!(metric(page, "viewportScrollHeight"), 2421.0);
        assert!(page.get("viewportScrollWidth").is_none(), "{page}");
        let [row] = unresolved.as_slice() else {
            panic!("{unresolved:?}")
        };
        assert_eq!(row["xpath"], "/html[1]/body[1]/main[1]/input[1]");
        assert!(
            row["reasons"][0]
                .as_str()
                .unwrap()
                .contains("control-average-char-width-unproven")
        );
    }
}

/// Each of these lets the field move a block that stands before or after it.
#[test]
fn a_field_that_can_move_other_boxes_leaves_them_unknown() {
    use sm::StyleProperty as P;
    type Change = fn(&mut sm::Element, &mut sm::Element);
    // The change, and whether the block before the field stays known.
    let cases: [(&str, Change, bool); 4] = [
        (
            "centered column",
            |main, _| {
                display(main, "flex");
                keyword_style(main, P::Direction, "flex-direction", "column");
                keyword_style(main, P::JustifyContent, "justify-content", "center");
            },
            false,
        ),
        (
            "centered block content",
            |main, _| keyword_style(main, P::AlignContent, "align-content", "center"),
            false,
        ),
        (
            "shrink-to-fit",
            |main, _| keyword_style(main, P::Float, "float", "left"),
            false,
        ),
        (
            "float after the line",
            |_, after| keyword_style(after, P::Float, "float", "left"),
            true,
        ),
    ];
    for (name, change, before) in cases {
        let (boxes, _) = read_page_in(field(), SIZES[0], change);
        assert_eq!(known(&boxes, BEFORE).is_some(), before, "{name}");
        assert!(known(&boxes, AFTER).is_none(), "{name}");
        assert!(known(&boxes, "/html[1]").is_none(), "{name}");
    }
}
