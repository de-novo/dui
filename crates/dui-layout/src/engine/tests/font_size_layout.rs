//! Font sizes, spacing and line heights that Chrome 159 computes for the same declarations.
use super::*;
use sm::StyleProperty as P;

fn styled(mut element: sm::Element, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    element.style.extend(
        style
            .into_iter()
            .map(|(property, value)| declaration(property, value)),
    );
    element
}

fn texted(id: &str, style: Vec<(P, sm::StyleValue)>) -> sm::Element {
    styled(
        element(id, "div", vec![text(&format!("{id}/text"), "Ag")]),
        style,
    )
}

fn font_size_of(tree: &BoxTree, id: &str) -> f64 {
    box_by_id(tree, id).text_lines[0].style.font.size
}

fn nested(parent: Vec<(P, sm::StyleValue)>, child: Vec<(P, sm::StyleValue)>) -> BoxTree {
    let child = texted("child", child);
    layout_test_tree(styled(
        element("root", "div", vec![sm::Node::Element(child)]),
        parent,
    ))
}

#[test]
fn absolute_size_keywords_use_the_table_of_the_family() {
    // getComputedStyle in Chrome 159 for a 16px default and a 13px fixed-pitch default.
    for (word, proportional, monospace) in [
        ("xx-small", 9.0, 9.0),
        ("x-small", 10.0, 10.0),
        ("small", 13.0, 12.0),
        ("medium", 16.0, 13.0),
        ("large", 18.0, 16.0),
        ("x-large", 24.0, 20.0),
        ("xx-large", 32.0, 26.0),
        ("xxx-large", 48.0, 39.0),
    ] {
        let tree = nested(Vec::new(), vec![(P::FontSize, keyword(word))]);
        assert_eq!(font_size_of(&tree, "child"), proportional, "{word}");
        let tree = nested(
            Vec::new(),
            vec![
                (P::FontSize, keyword(word)),
                (P::FontFamily, keyword("monospace")),
            ],
        );
        assert_eq!(font_size_of(&tree, "child"), monospace, "monospace {word}");
    }
}

#[test]
fn relative_keywords_scale_the_parent_by_one_point_two() {
    let parent = vec![(P::FontSize, px(20.0))];
    let tree = nested(parent.clone(), vec![(P::FontSize, keyword("larger"))]);
    assert!((font_size_of(&tree, "child") - 24.0).abs() < 1e-9);
    let tree = nested(parent.clone(), vec![(P::FontSize, keyword("smaller"))]);
    assert!((font_size_of(&tree, "child") - 50.0 / 3.0).abs() < 1e-9);
    let tree = nested(parent, vec![(P::FontSize, keyword("math"))]);
    assert_eq!(font_size_of(&tree, "child"), 20.0);
}

#[test]
fn only_a_lone_generic_monospace_takes_the_fixed_pitch_default() {
    // Chrome 159: `monospace` alone is 13px, `monospace, monospace` and named families 16px,
    // a 20px parent keeps 20px and a 2em parent (32px) gives 26px.
    for (family, expected) in [
        ("monospace", 13.0),
        ("monospace, monospace", 16.0),
        ("Courier", 16.0),
    ] {
        let tree = nested(Vec::new(), vec![(P::FontFamily, keyword(family))]);
        assert_eq!(font_size_of(&tree, "child"), expected, "{family}");
    }
    let mono = vec![(P::FontFamily, keyword("monospace"))];
    let tree = nested(vec![(P::FontSize, px(20.0))], mono.clone());
    assert_eq!(font_size_of(&tree, "child"), 20.0);
    let tree = nested(vec![(P::FontSize, length(2.0, sm::LengthUnit::Em))], mono);
    assert_eq!(font_size_of(&tree, "child"), 26.0);
    // A proportional child of a monospace parent returns to 16px, and its 2em is 32px.
    let tree = nested(
        vec![(P::FontFamily, keyword("monospace"))],
        vec![
            (P::FontFamily, keyword("Arial")),
            (P::FontSize, length(2.0, sm::LengthUnit::Em)),
        ],
    );
    assert_eq!(font_size_of(&tree, "child"), 32.0);
}

#[test]
fn container_units_in_font_properties_use_the_small_viewport_without_a_container() {
    // The test viewport is 500px wide: 6cqw is 30px, as Chrome gives 6vw.
    let tree = nested(
        Vec::new(),
        vec![
            (P::FontSize, length(6.0, sm::LengthUnit::Cqw)),
            (P::LetterSpacing, length(1.0, sm::LengthUnit::Cqi)),
        ],
    );
    let line = &box_by_id(&tree, "child").text_lines[0];
    assert_eq!(line.style.font.size, 30.0);
    assert_eq!(line.style.font.letter_spacing, 5.0);
    // Inside a container it is 6% of the container, which is laid out in the same pass.
    let tree = nested(
        vec![
            (P::ContainerType, keyword("inline-size")),
            (P::Width, px(200.0)),
        ],
        vec![(P::FontSize, length(6.0, sm::LengthUnit::Cqw))],
    );
    let child = box_by_id(&tree, "child");
    assert_eq!(child.text_lines[0].style.font.size, 12.0);
    assert!(child.unresolved.is_empty(), "{child:?}");
}

#[test]
fn spacing_percentages_are_of_the_computed_font_size() {
    // Chrome 159: `letter-spacing: 30%` and `word-spacing: 30%` at 20px are 6px each.
    let percent = || length(30.0, sm::LengthUnit::Percent);
    let tree = nested(
        Vec::new(),
        vec![
            (P::FontSize, px(20.0)),
            (P::LetterSpacing, percent()),
            (P::WordSpacing, percent()),
        ],
    );
    let font = &box_by_id(&tree, "child").text_lines[0].style.font;
    assert_eq!((font.letter_spacing, font.word_spacing), (6.0, 6.0));
}

#[test]
fn a_line_box_shrinks_to_a_line_height_below_the_glyphs() {
    // Chrome 159 gives two 20px Arial lines with `line-height: 30%` a 12px block: a
    // negative half-leading reaches less than the descent below the baseline.
    let tree = nested(
        Vec::new(),
        vec![
            (P::FontSize, px(20.0)),
            (P::LineHeight, length(30.0, sm::LengthUnit::Percent)),
        ],
    );
    assert_eq!(box_by_id(&tree, "child").height, 6.0);
}

#[test]
fn lh_in_line_height_is_the_parent_line_height() {
    // Chrome 159: `line-height: 1.5lh` under a 24px parent line height is 36px.
    let tree = nested(
        vec![(P::LineHeight, px(24.0))],
        vec![(P::LineHeight, length(1.5, sm::LengthUnit::Lh))],
    );
    assert_eq!(
        box_by_id(&tree, "child").text_lines[0].style.line_height,
        Some(36.0)
    );
}

#[test]
fn root_font_units_keep_the_root_metrics_in_descendants() {
    // Chrome 159 with a 20px Arial root: a 10px child's 1rch is the root's 11.11px `0`
    // advance, not its own 5.55px, and 1ric the root's 1em fallback, 20px.
    let measured = |unit: sm::LengthUnit| {
        let probe = styled(
            element("probe", "div", Vec::new()),
            vec![(P::Width, length(1.0, unit)), (P::Height, px(1.0))],
        );
        let child = styled(
            element("child", "div", vec![sm::Node::Element(probe)]),
            vec![(P::FontSize, px(10.0))],
        );
        let tree = layout_test_tree(styled(
            element("root", "div", vec![sm::Node::Element(child)]),
            vec![(P::FontSize, px(20.0))],
        ));
        box_by_id(&tree, "probe").width
    };
    let own = measured(sm::LengthUnit::Ch);
    let root = measured(sm::LengthUnit::Rch);
    assert!((root - 2.0 * own).abs() < 1e-9, "{own} {root}");
    assert!((measured(sm::LengthUnit::Ric) - 2.0 * measured(sm::LengthUnit::Ic)).abs() < 1e-9);
}

#[test]
fn font_size_adjust_scales_the_used_size_and_keeps_em() {
    // Chrome 159, 20px Arial (x-height 0.518555 em): `font-size-adjust: 0.6` draws at
    // 20 × 0.6 / 0.518555 px while 1em stays 20px. The deterministic measurer's `0` is
    // 0.6em, so `ch-width 0.3` halves the used size.
    let tree = nested(
        Vec::new(),
        vec![
            (P::FontSize, px(20.0)),
            (P::FontSizeAdjust, sm::StyleValue::Number { value: 0.3 }),
            (P::FontSizeAdjustMetric, keyword("ch-width")),
            (P::Width, length(1.0, sm::LengthUnit::Em)),
        ],
    );
    let child = box_by_id(&tree, "child");
    let ratio = DeterministicTextMeasurer::default().glyph_width_ratio;
    assert!((child.text_lines[0].style.font.size - 20.0 * 0.3 / ratio).abs() < 1e-9);
    assert_eq!(child.width, 20.0);
    // The deterministic measurer has no x-height, so the default metric stays unresolved.
    let tree = nested(
        Vec::new(),
        vec![(P::FontSizeAdjust, sm::StyleValue::Number { value: 0.6 })],
    );
    let child = box_by_id(&tree, "child");
    assert!(
        child
            .unresolved
            .iter()
            .any(|reason| reason.contains("no ex-height metric")),
        "{child:?}"
    );
}

/// The `opsz` axis of the text of the child: its value and how many there are.
fn optical_size_of(parent: Vec<(P, sm::StyleValue)>, child: Vec<(P, sm::StyleValue)>) -> Vec<f64> {
    let tree = nested(parent, child);
    let font = &box_by_id(&tree, "child").text_lines[0].style.font;
    let axes = font.variation_axes.iter().filter(|axis| axis.tag == "opsz");
    axes.map(|axis| axis.value).collect()
}

#[test]
fn an_optical_size_is_the_axis_of_the_font_and_is_inherited() {
    let size = (P::FontSize, px(20.0));
    assert_eq!(
        optical_size_of(vec![(P::FontOpticalSize, px(300.0)), size.clone()], vec![]),
        [300.0]
    );
    let auto = (P::FontOpticalSize, keyword("auto"));
    assert!(optical_size_of(vec![(P::FontOpticalSize, px(300.0))], vec![auto]).is_empty());
    // A zoomed text keeps the optical size of its style.
    let zoomed = vec![
        (P::FontOpticalSize, px(300.0)),
        (P::Zoom, sm::StyleValue::Number { value: 2.0 }),
    ];
    assert_eq!(optical_size_of(vec![size], zoomed), [300.0]);
}
