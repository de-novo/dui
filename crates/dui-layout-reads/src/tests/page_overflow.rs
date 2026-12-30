//! Named containers on a page that sets the overflow of its viewport, in the arrangement of a
//! dashboard: a sidebar and, beside it, a flex item that the rules of the main area ask for its
//! width.

use super::{cascade_decisions, element, location};
use crate::{
    indexing::measurement_elements, proven_container_inline_sizes, style_values::style_value,
};
use dui_core::source_model as sm;
use dui_layout::{DeterministicTextMeasurer, LayoutInput, layout_model_with_inline_containment};
use serde_json::json;
use std::collections::BTreeMap;

const CLASSIC: sm::ScrollbarEnvironment = sm::ScrollbarEnvironment {
    kind: sm::ScrollbarType::Classic,
    auto_thickness: Some(15.0),
    thin_thickness: Some(11.0),
};

fn dashboard(page_rules: &str) -> sm::SourceModel {
    let node = |id, tag, children| sm::Node::Element(element(id, tag, children));
    let content = node(
        "content",
        "section",
        vec![node("main", "main", vec![node("text", "p", vec![])])],
    );
    let row = node(
        "row",
        "div",
        vec![node("sidebar", "aside", vec![]), content],
    );
    let root = node("html", "html", vec![node("body", "body", vec![row])]);
    let mut model: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"dui-lang-html","version":"1"},
        "files":[
            {"path":"test","language":"html","sha256":"0".repeat(64)},
            {"path":"compiled.css","language":"css","sha256":"0".repeat(64)}
        ],
        "components":[{"id":"root","name":"root","location":location(),"root":root}]
    }))
    .expect("fixture");
    let css = format!(
        "
        body {{ margin: 0; width: 100% }}
        div {{ display: flex; width: 100% }}
        aside {{ display: block; width: 256px }}
        section {{
            display: flex; flex-direction: column; flex: 1 1 0%; width: 100%;
            position: relative; container: content / inline-size
        }}
        main {{ display: block; padding: 0 16px }}
        p {{ margin: 0 }}
        @container content (width >= 1100px) {{ main {{ max-width: 1000px }} }}
        {page_rules}
        "
    );
    let css = dui_css::StylesheetFile::parse("compiled.css", css).expect("compiled sheet");
    model.built_css_cascade = Some(dui_css::parse_file(&css).model);
    model
}

/// The proven width of `content` and the largest width of the main area.
fn settled(
    model: &sm::SourceModel,
    (width, height): (f64, f64),
    scrollbar: Option<sm::ScrollbarEnvironment>,
) -> (Option<f64>, Option<sm::StyleValue>) {
    let mut options = dui_expand::ExpandOptions {
        component: "root".into(),
        values: Default::default(),
        viewport: Some(dui_expand::Viewport {
            width,
            height: Some(height),
            initial_font_size: 16.,
            color_scheme: None,
            media: Default::default(),
        }),
        root_font_size: None,
        settled_execution: true,
        proven_container_inline_sizes: BTreeMap::default(),
    };
    options.values.environment.scrollbar = scrollbar;
    let mut answer = (None, None);
    for _ in 0..3 {
        let expanded = dui_expand::expand_model(model, &options).expect("expand");
        let cascade = expanded.model.built_css_cascade.as_ref();
        let decisions = cascade_decisions(&expanded.report.built_css_cascade);
        let root = &expanded.model.components[0].root;
        let index = measurement_elements(root, cascade, Some(&decisions), None);
        let by_tag = |tag: &str| {
            let mut entries = index.elements.iter();
            entries
                .find(|(_, entry)| entry.element.tag == tag)
                .expect("element")
        };
        let content = (*by_tag("section").0).to_owned();
        let limit = style_value(by_tag("main").1.element, sm::StyleProperty::MaxWidth).cloned();
        let input = LayoutInput {
            component: "root".into(),
            width,
            height,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let (tree, facts) = layout_model_with_inline_containment(
            &expanded.model,
            &input,
            &mut DeterministicTextMeasurer::default(),
            &index.inline_containment,
        )
        .expect("layout");
        let sizes = proven_container_inline_sizes(index, &tree, &facts, false, cascade);
        let size = sizes
            .iter()
            .find(|(id, _)| **id == content)
            .map(|(_, size)| *size);
        answer = (size, limit);
        options.proven_container_inline_sizes = sizes;
    }
    answer
}

/// `overflow-x: hidden` makes the other axis `auto`, which is what the viewport has anyway. A box
/// that is as high as its contents has no scrollbar either.
#[test]
fn hiding_the_sideways_overflow_of_a_page_keeps_its_containers_proven() {
    let pages = [
        "",
        "html { overflow-x: hidden } * { scrollbar-width: thin }",
        "body { overflow-x: hidden }",
        "html { overflow: auto }",
        "div { overflow-y: auto }",
        "html { overflow-x: hidden } body { overflow-y: auto }",
    ];
    for page in pages {
        let model = dashboard(page);
        for scrollbar in [Some(CLASSIC), None] {
            let (width, limit) = settled(&model, (1440., 920.), scrollbar);
            assert_eq!(width, Some(1184.), "{page} {scrollbar:?}");
            let expected = sm::LengthUnit::Px;
            assert!(
                matches!(&limit, Some(sm::StyleValue::Length { value, unit })
                    if *value == 1000. && *unit == expected),
                "{page} {limit:?}"
            );
            let (width, limit) = settled(&model, (390., 844.), scrollbar);
            assert!(width.is_some(), "{page} {scrollbar:?}");
            assert_eq!(limit, None, "{page}");
        }
    }
}

/// A box of the page with a height of its own may scroll. It keeps its scrollbar to itself, and so
/// does the body when the root has an overflow of its own.
#[test]
fn a_scrollbar_inside_the_page_leaves_the_containers_unproven() {
    let pages = [
        "div { height: 600px; overflow-y: auto }",
        "html { overflow-x: hidden } body { height: 600px; overflow-y: auto }",
    ];
    for page in pages {
        let model = dashboard(page);
        let (width, limit) = settled(&model, (1440., 920.), Some(CLASSIC));
        assert_eq!(width, None, "{page}");
        assert!(
            matches!(limit, Some(sm::StyleValue::Unresolved { .. })),
            "{page} {limit:?}"
        );
    }
}
