//! Reads of whole documents, by topic. This file holds the model builders they share.

use super::{CascadeDecisions, context::Context, indexing::measurement_elements};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, LayoutFacts, NodeLayoutFacts};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod animation_reads;
mod inline_blocks;
mod moved_wrappers;
mod page_overflow;
mod partial_pages;
mod scrollbar_reads;
mod zoom_reads;

pub(super) fn cascade_decisions(
    report: &dui_expand::BuiltCssCascadeReport,
) -> CascadeDecisions<'_> {
    CascadeDecisions {
        undecided_container_elements: report
            .undecided_container_rules
            .keys()
            .map(String::as_str)
            .collect(),
        possible_quote_content_elements: &report.possible_quote_content_elements,
        quote_content_unknown: report.quote_content_unknown,
    }
}

pub(super) fn location() -> sm::Location {
    sm::Location {
        file: "test".to_owned(),
        line: 1,
        column: 1,
        start: 0,
        end: 0,
    }
}

pub(super) fn element(id: &str, tag: &str, children: Vec<sm::Node>) -> sm::Element {
    sm::Element {
        prop_sources: Vec::new(),
        id: id.to_owned(),
        tag: tag.to_owned(),
        role: None,
        role_provenance: None,
        module: None,
        package: None,
        props: BTreeMap::new(),
        class_evidence: None,
        style: Vec::new(),
        unresolved_style: Vec::new(),
        unmodeled_style: Vec::new(),
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        drawing: None,
        control: None,
        symbol: None,
        particles: None,
        embedded_document: None,
        children,
        shadow_root: None,
        location: location(),
    }
}

pub(super) fn keyword_style(
    element: &mut sm::Element,
    property: sm::StyleProperty,
    css_property: &str,
    value: &str,
) {
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value: sm::StyleValue::Keyword {
            value: value.to_owned(),
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: format!("{css_property}:{value}"),
            location: location(),
        },
    });
}

pub(super) fn display(element: &mut sm::Element, value: &str) {
    keyword_style(element, sm::StyleProperty::Display, "display", value);
}

pub(super) fn number_style(
    element: &mut sm::Element,
    property: sm::StyleProperty,
    css_property: &str,
    value: f64,
) {
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value: sm::StyleValue::Number { value },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: format!("{css_property}:{value}"),
            location: location(),
        },
    });
}

pub(super) fn unresolved_style(
    element: &mut sm::Element,
    property: sm::StyleProperty,
    css_property: &str,
    text: &str,
) {
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value: sm::StyleValue::Unresolved {
            reason: "test unresolved value".to_owned(),
            text: format!("{css_property}:{text}"),
            refinement: None,
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: format!("{css_property}:{text}"),
            location: location(),
        },
    });
}

pub(super) fn dependency_context<'a>(root: &'a sm::Node, facts: &'a LayoutFacts) -> Context<'a> {
    let index = measurement_elements(root, None, None, None);
    Context {
        elements: index.elements,
        children: index.children,
        ancestry: Default::default(),
        shifts: Default::default(),
        holders: Default::default(),
        boxes: BTreeMap::new(),
        box_parents: BTreeMap::new(),
        text_fits: Default::default(),
        facts,
        estimated_advances_only: true,
        marker_content_possible: false,
        marker_style_may_affect_geometry: false,
        placeholder_metrics_unknown: false,
        animation_effects: BTreeMap::new(),
        quote_content_elements: BTreeSet::new(),
        quote_content_unknown: false,
        quote_content_subtree: BTreeMap::new(),
        container_query_names: None,
        container_query_effects_accounted: false,
        size_containment_excluded: false,
        query_containers: BTreeSet::new(),
        local_proofs: BTreeMap::new(),
        unknowns: BTreeMap::new(),
        independent_grids: BTreeSet::new(),
        flow_rows: BTreeMap::new(),
        no_effect_cache: BTreeMap::new(),
        proofs: BTreeMap::new(),
    }
}

pub(super) fn literal(value: &str) -> sm::Expr {
    sm::Expr::Literal {
        value: serde_json::Value::String(value.to_owned()),
    }
}

pub(super) fn add_unmodeled(
    element: &mut sm::Element,
    property: &str,
    text: &str,
    syntax: sm::StyleSyntax,
    substituted_value: Option<String>,
) {
    let effect = dui_css::property_effects::classify(property);
    element.unmodeled_style.push(sm::UnmodeledStyle {
        substituted_value,
        css_property: property.into(),
        syntax,
        text: text.into(),
        location: location(),
        affects_layout: effect.affects_layout,
        affects_paint: effect.affects_paint,
    });
}

pub(super) fn xpath(element: &mut sm::Element, xpath: &str) {
    element
        .props
        .insert("data-dui-execution-xpath".to_owned(), literal(xpath));
}

pub(super) fn test_box(
    id: &str,
    tag: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    children: Vec<BoxNode>,
) -> BoxNode {
    BoxNode {
        id: id.to_owned(),
        kind: "element".to_owned(),
        tag: Some(tag.to_owned()),
        x,
        y,
        width,
        height,
        border: Default::default(),
        padding: Default::default(),
        scrollbar: Default::default(),
        unresolved: Vec::new(),
        block_ellipsis: None,
        inline_ellipses: Vec::new(),
        inline_fragments: Vec::new(),
        collapsed_borders: None,
        decoration_area: None,
        image_view_box: None,
        block_fragments: Vec::new(),
        edge_fade: None,
        edge_cutout: None,
        contains_positioned: Default::default(),
        scroll_offset: None,
        scroll_shift: None,
        placement_hidden: false,
        popover_arrow: None,
        pixel_snapping: dui_layout::PixelSnapping::Auto,
        scroll_indicators: None,
        scroll_edge_lines: Vec::new(),
        scroll_range: None,
        placed_transform: None,
        particle_view: None,
        copy_tint: None,
        gaps: Vec::new(),
        text_lines: Vec::new(),
        formula_lines: Vec::new(),
        children,
        transform: None,
    }
}

pub(super) fn fact(display: &str) -> NodeLayoutFacts {
    NodeLayoutFacts {
        display: Some(display.to_owned()),
        ..Default::default()
    }
}

pub(super) fn metric(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).expect(key)
}

pub(super) fn px_style(element: &mut sm::Element, property: sm::StyleProperty, value: f64) {
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value: sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: format!("{property:?}:{value}px"),
            location: location(),
        },
    });
}

pub(super) fn length_style(
    element: &mut sm::Element,
    property: sm::StyleProperty,
    css_property: &str,
    value: f64,
    unit: sm::LengthUnit,
) {
    element.style.push(sm::StyleDeclaration {
        important: None,
        property,
        value: sm::StyleValue::Length { value, unit },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: format!("{css_property}:{value}{unit:?}"),
            location: location(),
        },
    });
}

pub(super) fn measured_line_box() -> BoxNode {
    BoxNode {
        id: "node".to_owned(),
        kind: "element".to_owned(),
        tag: Some("div".to_owned()),
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 10.0,
        border: Default::default(),
        padding: Default::default(),
        scrollbar: Default::default(),
        unresolved: Vec::new(),
        block_ellipsis: None,
        inline_ellipses: Vec::new(),
        inline_fragments: Vec::new(),
        collapsed_borders: None,
        decoration_area: None,
        image_view_box: None,
        block_fragments: Vec::new(),
        edge_fade: None,
        edge_cutout: None,
        contains_positioned: Default::default(),
        scroll_offset: None,
        scroll_shift: None,
        placement_hidden: false,
        popover_arrow: None,
        pixel_snapping: dui_layout::PixelSnapping::Auto,
        scroll_indicators: None,
        scroll_edge_lines: Vec::new(),
        scroll_range: None,
        placed_transform: None,
        particle_view: None,
        copy_tint: None,
        gaps: Vec::new(),
        formula_lines: Vec::new(),
        text_lines: vec![dui_layout::TextLineFragment {
            line: 0,
            x: 0.0,
            y: 0.0,
            width: 39.0,
            height: 10.0,
            baseline: 8.0,
            text: "fits".to_owned(),
            node_id: None,
            list_marker: false,
            right_to_left: false,
            marker_symbol: None,
            turn: None,
            squeeze: None,
            glyphs: Vec::new(),
            style: dui_layout::TextStyle {
                font: dui_layout::TextFont {
                    family: "test".to_owned(),
                    size: 10.0,
                    weight: 400.0,
                    italic: false,
                    letter_spacing: 0.0,
                    word_spacing: 0.0,
                    features: Vec::new(),
                    variation_axes: Vec::new(),
                    variant_numeric: None,
                    ..Default::default()
                },
                line_height: None,
                white_space: "normal".to_owned(),
                overflow_wrap: "normal".to_owned(),
            },
        }],
        children: Vec::new(),
        transform: None,
    }
}
