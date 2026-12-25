//! Font sizes, spacing and line heights of whole pages, after expansion and layout, against
//! what Chrome headless shell 1260 (159) computes for the same page.

use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use dui_lang_html::extract;
use dui_layout::{
    BoxNode, FontMetrics, LayoutInput, TextMeasure, TextMeasurer, TextStyle, layout_model,
    measure_with_advances,
};
use std::fs;
use std::path::Path;

/// Every letter is half an em wide. The metrics that Chrome reads from the fonts of these
/// pages are the ones of Arial and Times.
struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, style: &TextStyle, width: Option<f64>) -> TextMeasure {
        let advance = style.font.size / 2.0 + style.font.letter_spacing;
        measure_with_advances(text, style, width, |text| {
            Some(text.chars().count() as f64 * advance)
        })
        .expect("every advance is known")
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        Some((style.font.size * 0.9, style.font.size * 0.2))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let size = style.font.size;
        let (x_height, zero) = match style.font.family.trim_matches('"') {
            "Times" | "serif" => (0.447_266, 0.5),
            _ => (0.518_555, 0.556_152),
        };
        FontMetrics {
            zero_advance: Some(size * zero),
            x_height: Some(size * x_height),
            cap_height: Some(size * 0.716),
            water_advance: Some(size),
            water_height: Some(size * 1.2),
            normal_line_height: Some(size * 1.15),
            em_box_descent: None,
            glyph_extent: None,
        }
    }
}

fn fragments(node: &BoxNode, out: &mut Vec<(String, TextStyle)>) {
    for line in &node.text_lines {
        out.push((line.text.clone(), line.style.clone()));
    }
    for child in &node.children {
        fragments(child, out);
    }
}

/// The style of the text `Ag` in a 500px wide page with this body.
fn style_of(body: &str) -> TextStyle {
    let dir = tempfile::tempdir().expect("a folder");
    fs::write(
        dir.path().join("index.html"),
        format!("<!DOCTYPE html><html><body>{body}</body></html>"),
    )
    .expect("the page");
    let model = extract(dir.path(), Path::new("index.html")).expect("the model");
    let viewport = Viewport {
        width: 500.0,
        height: Some(500.0),
        initial_font_size: 16.0,
        color_scheme: None,
        media: MediaEnvironment::default(),
    };
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: model.components[0].id.clone(),
            values: InputValues::default(),
            viewport: Some(viewport),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("the expansion");
    let expanded = expanded.model;
    let tree = layout_model(
        &expanded,
        &LayoutInput {
            component: expanded.components[0].id.clone(),
            width: 500.0,
            height: 500.0,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        },
        &mut Fonts,
    )
    .expect("the layout");
    let mut all = Vec::new();
    fragments(&tree.root, &mut all);
    all.into_iter()
        .find(|(text, _)| text == "Ag")
        .unwrap_or_else(|| panic!("no text in {body}"))
        .1
}

#[track_caller]
fn size(body: &str, expected: f64) {
    let size = style_of(body).font.size;
    assert!(
        (size - expected).abs() < 0.01,
        "{body}: {size}, Chrome {expected}"
    );
}

#[test]
fn monospace_text_has_its_own_default_size() {
    size("<p><code>Ag</code></p>", 13.0);
    size("<h1><code>Ag</code></h1>", 26.0);
    size("<pre style='font-size:.875em'>Ag</pre>", 11.375);
    size(
        "<p style='font-family:monospace;font-size:large'>Ag</p>",
        16.0,
    );
    size("<div style='font-size:large'><code>Ag</code></div>", 16.0);
    size(
        "<div style='font-size:100%'><div style='font-family:monospace'>Ag</div></div>",
        13.0,
    );
    size(
        "<div style='font-size:62.5%'><div style='font-family:monospace'>Ag</div></div>",
        8.125,
    );
    // Back to a proportional family, and a size that an absolute length gives.
    size(
        "<code><span style='font-family:Arial'>Ag</span></code>",
        16.0,
    );
    size("<div style='font-size:20px'><code>Ag</code></div>", 20.0);
    size(
        "<p style='font-family:monospace;font-size:initial'>Ag</p>",
        13.0,
    );
}

#[test]
fn math_with_a_length_is_an_absolute_size() {
    let page = |size: &str| {
        format!(
            "<div style='font-family:Arial'><p style='font-family:monospace;font-size:{size}'>Ag</p></div>"
        )
    };
    size(&page("calc(1ch + 8px)"), 16.898);
    size(&page("calc(1em + 4px)"), 20.0);
    size(&page("clamp(1em,2em,3em)"), 32.0);
    size(&page("calc(50% + 50%)"), 13.0);
    // The units of the root font, Times, are rescaled with the default, `rem` is not.
    size(&page("3rch"), 19.5);
    size(&page("1rem"), 16.0);
}

#[test]
fn a_child_inherits_the_length_a_container_unit_gave() {
    let style = style_of(
        "<div style='container-type:inline-size;font-size:6cqw;letter-spacing:1cqw;line-height:10cqw'><div>Ag</div></div>",
    );
    assert_eq!(style.font.size, 30.0);
    assert_eq!(style.font.letter_spacing, 5.0);
    assert_eq!(style.line_height, Some(50.0));
}

#[test]
fn spacing_percentages_count_from_the_font_size_of_the_text() {
    let spacing = |css: &str| {
        let style = style_of(&format!(
            "<div style='font-size:20px;{css}'><div style='font-size:40px'>Ag</div></div>"
        ));
        (style.font.letter_spacing, style.font.word_spacing)
    };
    assert_eq!(spacing("letter-spacing:10%;word-spacing:10%"), (4.0, 4.0));
    assert_eq!(spacing("letter-spacing:calc(10% + 1px)"), (5.0, 0.0));
    let own = style_of("<div style='font-size:20px;letter-spacing:calc(10% + 1px)'>Ag</div>");
    assert_eq!(own.font.letter_spacing, 3.0);
}

#[test]
fn line_heights_count_from_the_computed_size_under_size_adjust() {
    for (height, expected) in [("1.5", 30.0), ("150%", 30.0), ("1.5em", 30.0)] {
        let style = style_of(&format!(
            "<div style='font-family:Arial;font-size:20px;font-size-adjust:1;line-height:{height}'>Ag</div>"
        ));
        assert_eq!(style.line_height, Some(expected), "{height}");
        assert!((style.font.size - 38.569).abs() < 0.01);
    }
}

#[test]
fn size_adjust_is_reset_by_none_and_by_the_font_shorthand() {
    let page = |outer: &str, inner: &str| {
        format!("<div style='font-family:Arial;{outer}'><div style='{inner}'>Ag</div></div>")
    };
    size(&page("font-size-adjust:1", "font-size-adjust:none"), 16.0);
    size(
        &page("font-size:20px;font-size-adjust:.6", "font:20px Arial"),
        20.0,
    );
    size(&page("", "font-size-adjust:.6;font:20px Arial"), 20.0);
    size(
        &page("font-size:20px;font-size-adjust:.6", "font:initial"),
        16.0,
    );
    // An inheriting child is adjusted once, whether or not it says that it inherits.
    for inner in ["", "font:inherit", "font:unset", "font-size-adjust:unset"] {
        size(&page("font-size:20px;font-size-adjust:1", inner), 38.569);
    }
    // This measurer's 水 is 1.2 em high in vertical text.
    size(
        &page("font-size:20px;font-size-adjust:ic-height .6", ""),
        10.0,
    );
}

#[test]
fn from_font_is_inherited_as_the_ratio_of_the_parents_font() {
    // 20px x .518555 / .447266, the ratios of Arial and Times.
    size(
        "<div style='font-family:Arial;font-size:20px;font-size-adjust:from-font'><div style='font-family:Times'>Ag</div></div>",
        23.188,
    );
}

#[test]
fn a_style_attribute_sets_font_features_and_leaves_the_rest_alone() {
    let tags = |body: &str| {
        // The features stay as asked when nothing is made up for them.
        style_of(&format!("<div style='font-synthesis:none'>{body}</div>"))
            .font
            .features
            .iter()
            .map(|feature| (feature.tag.clone(), feature.value))
            .collect::<Vec<_>>()
    };
    let is = |tag: &str| (tag.to_owned(), 1);
    // Both ends of a declaration in the attribute, with its semicolon and without.
    for style in [
        "font-variant-caps:small-caps;",
        "font-variant-caps:small-caps",
    ] {
        assert_eq!(
            tags(&format!("<p style='{style}'>Ag</p>")),
            [is("smcp")],
            "{style}"
        );
    }
    // `font-variant` resets its own longhands only (CSS Fonts 4 §6.11).
    assert_eq!(
        tags(
            "<div style='font-feature-settings:\"ss01\"'><p style='font-variant:small-caps;'>Ag</p></div>"
        ),
        [is("smcp"), is("ss01")]
    );
}
