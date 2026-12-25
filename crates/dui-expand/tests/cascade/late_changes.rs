//! One round of styles for the page to publish and for the one to measure.

use crate::support::model::element;
use crate::support::rules::generated_source;
use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, ExpandedModel, InputValues, Viewport};
use serde_json::{Value, json};

const MARK: &str = "data-dui-time-dependent";

fn options(settled_execution: bool) -> ExpandOptions {
    ExpandOptions {
        component: "root".into(),
        values: InputValues::default(),
        viewport: Some(Viewport {
            width: 800.0,
            height: Some(600.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: Default::default(),
        }),
        root_font_size: None,
        settled_execution,
        proven_container_inline_sizes: Default::default(),
    }
}

/// Everything of an expansion that can be told apart.
fn all(expanded: &ExpandedModel) -> (Value, Value) {
    (
        serde_json::to_value(&expanded.model).expect("model"),
        serde_json::to_value(&expanded.report).expect("report"),
    )
}

/// Marks every element of `tag`, and says how many there were.
fn mark(node: &mut sm::Node, tag: &str) -> usize {
    let mut marked = 0;
    if let sm::Node::Element(element) = node
        && element.tag == tag
    {
        let value = json!("timer");
        element
            .props
            .insert(MARK.to_owned(), sm::Expr::Literal { value });
        marked += 1;
    }
    let children = node.children_mut();
    marked
        + children
            .into_iter()
            .map(|child| mark(child, tag))
            .sum::<usize>()
}

/// Both pages come out as if each had been expanded alone.
fn assert_as_expanded_alone(source: &sm::SourceModel, tag: &str) {
    let mut changed = source.clone();
    assert!(mark(&mut changed.components[0].root, tag) > 0, "no {tag}");
    let options = options(true);
    let page = dui_expand::expand_late_changed(&changed, &options).expect("both pages");
    let alone = |source| all(&dui_expand::expand_model(source, &options).expect("one page"));
    assert_eq!(all(&page.published), alone(source), "published, {tag}");
    let measured = page.measured.expect("a page to measure");
    assert_ne!(all(&measured).0, all(&page.published).0);
    assert_eq!(all(&measured), alone(&changed), "measured, {tag}");
}

#[test]
fn each_page_comes_out_as_if_it_were_expanded_alone() {
    let css = ".glyph{width:42px;display:block;color:#010203}
        .glyph::before{content:'label'}
        .glyph::after{content:'';display:block;width:10px}
        .glyph::first-letter{color:#ff0000}
        select{width:120px} progress{width:50vw}";
    let source = generated_source(css);
    let sm::Node::Element(root) = &source.components[0].root else {
        panic!("an element");
    };
    let tag = root.tag.clone();
    assert_as_expanded_alone(&source, &tag);
    let mut controls = source.clone();
    let sm::Node::Element(root) = &mut controls.components[0].root else {
        panic!("an element");
    };
    for (id, tag) in [
        ("select@0", "select"),
        ("progress@0", "progress"),
        ("marquee@0", "marquee"),
        ("input@0", "input"),
    ] {
        let node = element(id, tag, "glyph", vec![], vec![]);
        root.children
            .push(serde_json::from_value(node).expect("node"));
    }
    for tag in ["select", "progress", "marquee", "input"] {
        assert_as_expanded_alone(&controls, tag);
    }
}

#[test]
fn a_page_without_marks_or_without_an_execution_is_one_page() {
    let plain = generated_source(".glyph{width:42px}");
    let sm::Node::Element(root) = &plain.components[0].root else {
        panic!("an element");
    };
    let mut changed = plain.clone();
    assert!(mark(&mut changed.components[0].root, &root.tag) > 0);
    for (source, settled) in [(&plain, true), (&changed, false)] {
        let options = options(settled);
        let page = dui_expand::expand_late_changed(source, &options).expect("page");
        assert!(page.measured.is_none());
        let alone = dui_expand::expand_model(source, &options).expect("page");
        assert_eq!(all(&page.published), all(&alone));
    }
}
