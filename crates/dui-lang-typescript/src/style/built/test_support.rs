//! Fixtures shared by the unit tests of these modules.

use crate::style::built::{Sheet, ThemeClasses};

pub(super) fn find_open<'tree>(
    file: &crate::syntax::File,
    node: tree_sitter::Node<'tree>,
    name: &str,
) -> Option<tree_sitter::Node<'tree>> {
    if matches!(
        node.kind(),
        "jsx_opening_element" | "jsx_self_closing_element"
    ) && node
        .child_by_field_name("name")
        .is_some_and(|n| file.text(n) == name)
    {
        return Some(node);
    }
    crate::syntax::children(node)
        .into_iter()
        .find_map(|child| find_open(file, child, name))
}

pub(super) fn bare_element(tag: &str) -> dui_core::source_model::Element {
    dui_core::source_model::Element {
        id: String::new(),
        tag: tag.into(),
        role: None,
        role_provenance: None,
        module: None,
        package: None,
        props: Default::default(),
        prop_sources: vec![],
        class_evidence: None,
        style: vec![],
        unresolved_style: vec![],
        unmodeled_style: vec![],
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        control: None,
        symbol: None,
        particles: None,
        embedded_document: None,
        drawing: None,
        children: vec![],
        shadow_root: None,
        location: dui_core::source_model::Location {
            file: "component.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        },
    }
}

pub(super) fn parse_tsx(src: &str) -> crate::syntax::File {
    let mut parser = tree_sitter::Parser::new();
    crate::syntax::parse_file("component.tsx", src.to_owned(), &mut parser).expect("parse tsx")
}

pub(super) fn apply_built(
    css: &str,
    tsx: &str,
    tag: &str,
    classes: Option<&str>,
) -> dui_core::source_model::Element {
    let mut parser = tree_sitter::Parser::new();
    let css_file =
        crate::syntax::parse_file("bundle.css", css.to_owned(), &mut parser).expect("parse");
    let sheet = Sheet::new(
        &css_file,
        None,
        None,
        ThemeClasses {
            dark: true,
            light: true,
        },
    )
    .expect("sheet");
    let file = parse_tsx(tsx);
    let open = find_open(&file, file.tree.root_node(), tag).expect("tag");
    let mut el = bare_element(tag);
    sheet.apply_classes(&file, open, &mut el, classes, None);
    el
}

pub(super) fn resolved_color(
    el: &dui_core::source_model::Element,
) -> Option<dui_core::source_model::StyleValue> {
    el.style
        .iter()
        .find(|d| d.property == dui_core::source_model::StyleProperty::Color)
        .map(|d| d.value.clone())
}

pub(super) fn length_declaration(
    el: &dui_core::source_model::Element,
    property: dui_core::source_model::StyleProperty,
) -> Option<dui_core::source_model::StyleValue> {
    el.style
        .iter()
        .find(|d| d.property == property)
        .map(|d| d.value.clone())
}
