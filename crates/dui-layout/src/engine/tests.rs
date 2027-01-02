//! Layouts of whole models, by topic. This file holds the model builders and measurers they share.

use super::{
    inline::items::{InlineSegment, InlineToken},
    layout_model, layout_model_with_facts,
    output::{BoxNode, BoxTree, LayoutFacts, LayoutInput},
};
use crate::measure::{DeterministicTextMeasurer, TextFont, TextMeasure, TextMeasurer, TextStyle};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

mod alignment_layout;
mod anchor_placement_layout;
mod aspect_ratio_layout;
mod atomic_contributions;
mod atomic_inline_layout;
mod atomic_percentage_layout;
mod atomic_spaces;
mod balanced_lines_layout;
mod box_rules_layout;
mod box_sizes_layout;
mod clone_edges_layout;
mod constraint_passes_layout;
mod container_unit_layout;
mod containment_layout;
mod decoration_area_layout;
mod depth_alignment_layout;
mod display_layout;
mod edge_constraint_layout;
mod edge_fade_layout;
mod field_baseline_layout;
mod first_letter_layout;
mod fitting_alternative_layout;
mod flex_layout;
mod flexible_rows_layout;
mod float_beside_line_layout;
mod float_image_shape_layout;
mod float_layout;
mod float_shape_layout;
mod float_width_layout;
mod font_leading_layout;
mod font_size_layout;
mod formula_layout;
mod frame_size_layout;
mod generated_image_layout;
mod grid_layout;
mod growing_boxes;
mod html_defaults_layout;
mod image_crop_layout;
mod image_resolution_layout;
mod initial_letter_layout;
mod inline_box_layout;
mod interactive_area_layout;
mod lane_grid_layout;
mod length_layout;
mod letter_edges_layout;
mod line_height_layout;
mod line_height_multiple_layout;
mod line_strut_layout;
mod list_items_layout;
mod list_marker_layout;
mod margin_trim_layout;
mod max_items_layout;
mod multicol_layout;
mod native_layout;
mod nested_atomic_layout;
mod optical_insets_layout;
mod overlong_lines_layout;
mod page_scroll_layout;
mod particle_view_layout;
mod percentage_fields_layout;
mod percentage_layout;
mod percentage_tracks_layout;
mod phrase_layout;
mod pixel_snapping_layout;
mod placement_layout;
mod popover_room_layout;
mod ratio_items_layout;
mod ratio_limits_layout;
mod repeated_copies_layout;
mod replaced_in_atomic_layout;
mod replaced_layout;
mod root_layout;
mod safe_area_layout;
mod scroll_indicators_layout;
mod scrollbar_layout;
mod shadow_root_layout;
mod shrink_order_layout;
mod slot_placement_layout;
mod svg_layout;
mod tab_stops_layout;
mod table_layout;
mod text_area_layout;
mod text_control_layout;
mod text_fit_layout;
mod text_indent_layout;
mod text_line_layout;
mod text_rules_layout;
mod text_selection_layout;
mod transform_layout;
mod truncation_layout;
mod units_layout;
mod unknown_position_layout;
mod values_layout;
mod viewport_gutter_layout;
mod wheel_layout;
mod word_break_layout;
mod zoom_layout;

fn test_text_style() -> TextStyle {
    TextStyle {
        font: TextFont {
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
        line_height: Some(12.0),
        white_space: "normal".to_owned(),
        overflow_wrap: "normal".to_owned(),
    }
}

pub(super) fn token(item: Option<usize>, width: f64, space: bool) -> InlineToken {
    InlineToken {
        joined: false,
        joined_in_parts: false,
        tail: false,
        atomic: None,
        contribution: None,
        hyphen: None,
        tab: None,
        segments: vec![InlineSegment {
            place: Default::default(),
            bidi: Default::default(),
            item,
            node_id: None,
            list_marker: false,
            text: "x".to_owned(),
            width,
            height: 10.0,
            ascent: 8.0,
            layout_ascent: 8.0,
            layout_descent: 2.0,
            style: test_text_style().into(),
            break_widths: Vec::new(),
            glyph: Default::default(),
        }],
        width,
        line_height: 12.0,
        space,
        flush_suffix: false,
        preserved_space: false,
        pretty: false,
        balance: None,
        fit: None,
        exclusion: None,
        overhang: Default::default(),
        unsupported_word_break: false,
        unknown_mark: false,
        unhyphenated: false,
        keeps: 0.0,
        hard_break: false,
        replaced: None,
    }
}

fn location() -> sm::Location {
    sm::Location {
        file: "test.html".to_owned(),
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

pub(super) fn text(id: &str, value: &str) -> sm::Node {
    sm::Node::Text(sm::Text {
        id: id.to_owned(),
        parts: vec![sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        }],
        location: location(),
    })
}

pub(super) fn declaration(
    property: sm::StyleProperty,
    value: sm::StyleValue,
) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property,
        value,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: String::new(),
            location: location(),
        },
    }
}

fn font_declaration(
    value: sm::StyleValue,
    specified_px: f64,
    computed_px: f64,
) -> sm::StyleDeclaration {
    let mut declaration = declaration(sm::StyleProperty::FontSize, value);
    declaration.font_size_evidence = Some(sm::FontSizeEvidence {
        specified_px,
        computed_px,
        absolutely_sized: false,
    });
    declaration
}

pub(super) fn keyword(value: &str) -> sm::StyleValue {
    sm::StyleValue::Keyword {
        value: value.to_owned(),
    }
}

pub(super) fn px(value: f64) -> sm::StyleValue {
    sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    }
}

pub(super) fn length(value: f64, unit: sm::LengthUnit) -> sm::StyleValue {
    sm::StyleValue::Length { value, unit }
}

pub(super) fn math_dimension(value: f64, unit: sm::LengthUnit) -> sm::LengthExpressionNode {
    sm::LengthExpressionNode::Dimension { value, unit }
}

pub(super) fn math_expression(expression: sm::LengthExpressionNode) -> sm::StyleValue {
    sm::StyleValue::LengthExpression { expression }
}

pub(super) fn math_sum(terms: Vec<sm::LengthExpressionNode>) -> sm::LengthExpressionNode {
    sm::LengthExpressionNode::Sum { terms }
}

fn math_negate(value: sm::LengthExpressionNode) -> sm::LengthExpressionNode {
    sm::LengthExpressionNode::Negate {
        value: Box::new(value),
    }
}

pub(super) fn displayed(mut element: sm::Element, display: &str) -> sm::Element {
    element
        .style
        .push(declaration(sm::StyleProperty::Display, keyword(display)));
    element
}

fn table_row(id: &str, cells: Vec<sm::Element>) -> sm::Element {
    displayed(
        element(id, "tr", cells.into_iter().map(sm::Node::Element).collect()),
        "table-row",
    )
}

fn test_model(root: sm::Element) -> sm::SourceModel {
    sm::SourceModel {
        schema_version: sm::SCHEMA_VERSION,
        extractor: sm::Extractor {
            name: "layout-test".to_owned(),
            version: "0".to_owned(),
        },
        files: Vec::new(),
        screens: Vec::new(),
        components: vec![sm::Component {
            id: "component".to_owned(),
            name: "Component".to_owned(),
            location: location(),
            slots: Vec::new(),
            root: sm::Node::Element(root),
        }],
        document_style: None,
        document_ancestry: Vec::new(),
        built_css_cascade: None,
        motion: Vec::new(),
        animations: Vec::new(),
        item_schemas: Vec::new(),
        session_reads: vec![],
        session_writes: vec![],
        fetch_reads: vec![],
        tokens: Vec::new(),
        edges: Vec::new(),
        redirect_edges: Vec::new(),
        diagnostics: Vec::new(),
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
        text_selection: None,
    }
}

fn layout_test_tree(root: sm::Element) -> BoxTree {
    let mut measurer = DeterministicTextMeasurer::default();
    layout_test_tree_with_measurer(root, &mut measurer)
}

fn layout_test_tree_with_measurer(root: sm::Element, measurer: &mut dyn TextMeasurer) -> BoxTree {
    let model = test_model(root);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    layout_model(&model, &input, measurer).expect("layout test model")
}

fn flatten_boxes<'n>(node: &'n BoxNode, out: &mut Vec<&'n BoxNode>) {
    out.push(node);
    for child in &node.children {
        flatten_boxes(child, out);
    }
}

fn box_by_id<'n>(tree: &'n BoxTree, id: &str) -> &'n BoxNode {
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    boxes
        .into_iter()
        .find(|node| node.id == id)
        .unwrap_or_else(|| panic!("missing box {id}"))
}

fn list_marker(position_inside: bool, text_value: &str, size_px: f64) -> sm::ListMarker {
    sm::ListMarker {
        position: if position_inside {
            sm::ListMarkerPosition::Inside
        } else {
            sm::ListMarkerPosition::Outside
        },
        content: sm::ListMarkerContent::Text {
            text: text_value.to_owned(),
            counter_style: None,
        },
        font: sm::ListMarkerFont::Resolved(Box::new(sm::ListMarkerFontResolved {
            family: keyword("sans-serif"),
            size: px(size_px),
            weight: sm::StyleValue::Number { value: 400.0 },
            style: keyword("normal"),
            letter_spacing: keyword("normal"),
            line_height: keyword("normal"),
            white_space: keyword("pre"),
            text_transform: keyword("none"),
            variant_numeric: keyword("tabular-nums"),
        })),
        color: None,
        location: location(),
    }
}

fn symbolic_list_marker(position_inside: bool, kind: &str, size_px: f64) -> sm::ListMarker {
    let mut marker = list_marker(position_inside, "• ", size_px);
    marker.content = sm::ListMarkerContent::Text {
        text: "• ".to_owned(),
        counter_style: Some(kind.to_owned()),
    };
    marker
}

fn marked_li(id: &str, children: Vec<sm::Node>, inside: bool, marker_text: &str) -> sm::Element {
    let mut li = element(id, "li", children);
    li.marker = Some(Box::new(list_marker(inside, marker_text, 16.0)));
    li
}

fn first_line_baseline(node: &BoxNode) -> f64 {
    node.y
        + node
            .text_lines
            .iter()
            .map(|fragment| fragment.baseline)
            .fold(f64::NEG_INFINITY, f64::max)
}

fn tree_has_box(tree: &BoxTree, id: &str) -> bool {
    let mut boxes = Vec::new();
    flatten_boxes(&tree.root, &mut boxes);
    boxes.into_iter().any(|node| node.id == id)
}

fn shadow_root(
    projection: sm::ShadowRootProjection,
    children: Option<Vec<sm::Node>>,
    slots: Option<Vec<sm::ShadowSlot>>,
    style_sheets: Option<Vec<sm::ShadowStyleSheet>>,
) -> sm::ShadowRoot {
    sm::ShadowRoot {
        version: 1,
        mode: sm::ShadowRootMode::Open,
        slot_assignment: sm::ShadowSlotAssignment::Named,
        projection,
        omitted_cause: None,
        reason: None,
        children,
        slots,
        style_sheets,
    }
}

fn zoom_layout(model: &sm::SourceModel) -> (BoxTree, LayoutFacts) {
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    layout_model_with_facts(model, &input, &mut measurer).expect("document zoom layout")
}

fn scrollbar_test_tree(
    root: sm::Element,
    kind: sm::ScrollbarType,
    auto_thickness: Option<f64>,
    thin_thickness: Option<f64>,
) -> BoxTree {
    scrollbar_test_tree_facts(root, kind, auto_thickness, thin_thickness).0
}

fn scrollbar_test_tree_facts(
    root: sm::Element,
    kind: sm::ScrollbarType,
    auto_thickness: Option<f64>,
    thin_thickness: Option<f64>,
) -> (BoxTree, LayoutFacts) {
    let mut model = test_model(root);
    model.environment = Some(sm::ExpansionEnvironment {
        scrollbar: Some(sm::ScrollbarEnvironment {
            kind,
            auto_thickness,
            thin_thickness,
        }),
        ..Default::default()
    });
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        color_scheme: None,
        zoom: None,
    };
    let mut measurer = DeterministicTextMeasurer::default();
    layout_model_with_facts(&model, &input, &mut measurer).expect("layout test model")
}

fn layout_test_tree_facts(root: sm::Element) -> (BoxTree, LayoutFacts) {
    layout_test_tree_facts_with(root, &mut DeterministicTextMeasurer::default())
}

fn layout_test_tree_facts_with(
    root: sm::Element,
    measurer: &mut dyn TextMeasurer,
) -> (BoxTree, LayoutFacts) {
    let model = test_model(root);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        color_scheme: None,
        zoom: None,
    };
    layout_model_with_facts(&model, &input, measurer).expect("layout test model")
}

pub(super) fn native_text_control(id: &str, tag: &str, display: &str) -> sm::Element {
    let mut control = element(id, tag, vec![]);
    control.style.extend([
        declaration(sm::StyleProperty::Display, keyword(display)),
        declaration(sm::StyleProperty::Appearance, keyword("auto")),
        declaration(sm::StyleProperty::FontSize, px(10.0)),
    ]);
    control
}

pub(super) fn string_prop(control: &mut sm::Element, name: &str, value: &str) {
    control.props.insert(
        name.to_owned(),
        sm::Expr::Literal {
            value: serde_json::Value::String(value.to_owned()),
        },
    );
}

fn sized_text_root(id: &str, value: &str, width: f64) -> sm::Element {
    let mut root = element(id, "div", vec![text("copy", value)]);
    root.style
        .push(declaration(sm::StyleProperty::Width, px(width)));
    root.style
        .push(declaration(sm::StyleProperty::FontSize, px(10.0)));
    root
}

fn close(left: f64, right: f64) -> bool {
    (left - right).abs() < 0.01
}

fn block(id: &str, styles: Vec<sm::StyleDeclaration>, children: Vec<sm::Node>) -> sm::Node {
    let mut node = element(id, "div", children);
    node.style = styles;
    sm::Node::Element(node)
}

fn laid_out(root: sm::Node) -> BoxTree {
    match root {
        sm::Node::Element(root) => layout_test_tree(root),
        other => panic!("not an element: {other:?}"),
    }
}

fn near(actual: (f64, f64, f64, f64), expected: (f64, f64, f64, f64)) -> bool {
    [
        (actual.0, expected.0),
        (actual.1, expected.1),
        (actual.2, expected.2),
        (actual.3, expected.3),
    ]
    .iter()
    .all(|(a, b)| (a - b).abs() < 1e-6)
}

fn motion_line(points: &[(f64, f64)]) -> sm::ClipShape {
    let mut segments = Vec::new();
    for (index, (x, y)) in points.iter().copied().enumerate() {
        segments.push(if index == 0 {
            sm::PathSegment::Move { x, y }
        } else {
            sm::PathSegment::Line { x, y }
        });
    }
    sm::ClipShape::Path(sm::ClipShapePath {
        path: sm::ClipShapePathShape {
            segments,
            fill_rule: None,
        },
    })
}

fn tab_root(value: &str, mode: &str, tab: sm::StyleValue) -> sm::Element {
    use sm::StyleProperty as P;
    let mut root = sized_text_root("root", value, 200.0);
    root.style.extend([
        declaration(P::WhiteSpace, keyword(mode)),
        declaration(P::FontFamily, keyword("monospace")),
        declaration(P::TabSize, tab),
    ]);
    root
}

fn styled(
    id: &str,
    tag: &str,
    style: Vec<(sm::StyleProperty, sm::StyleValue)>,
    children: Vec<sm::Node>,
) -> sm::Element {
    let mut out = element(id, tag, children);
    out.style
        .extend(style.into_iter().map(|(p, value)| declaration(p, value)));
    out
}

pub(super) struct BrowserRoundedMetricsMeasurer;

impl TextMeasurer for BrowserRoundedMetricsMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        _available_width: Option<f64>,
    ) -> TextMeasure {
        let height = style.line_height.unwrap_or(16.0);
        TextMeasure {
            width: text.chars().count() as f64 * 5.0,
            height,
            ascent: height * 0.75,
        }
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        if style.font.family == "mono" {
            Some((12.6, 3.3))
        } else {
            Some((13.4, 2.6))
        }
    }
}

fn inline_truncation_case(id: &str, children: Vec<sm::Node>, mode: &str) -> sm::Element {
    let mut node = element(id, "div", children);
    node.style.extend([
        declaration(sm::StyleProperty::Display, keyword("block")),
        declaration(sm::StyleProperty::Width, px(50.0)),
        declaration(sm::StyleProperty::WhiteSpace, keyword("nowrap")),
        declaration(sm::StyleProperty::OverflowX, keyword("hidden")),
        declaration(sm::StyleProperty::OverflowY, keyword("hidden")),
        declaration(sm::StyleProperty::InlineTruncation, keyword(mode)),
    ]);
    node
}

fn fixed_grid_tracks(sizes: &[f64]) -> sm::StyleValue {
    sm::StyleValue::Tracks {
        tracks: sizes
            .iter()
            .map(|&value| {
                sm::GridTrack::Length(
                    sm::Length {
                        value,
                        unit: sm::LengthUnit::Px,
                    }
                    .into(),
                )
            })
            .collect(),
    }
}

fn flow_calc(text: &str) -> sm::StyleValue {
    use sm::LengthExpressionNode as N;
    let dim = math_dimension;
    let sum = math_sum;
    let neg = math_negate;
    let node = match text {
        "calc(50% + 1px)" => sum(vec![
            dim(50.0, sm::LengthUnit::Percent),
            dim(1.0, sm::LengthUnit::Px),
        ]),
        "calc(50% + 4px)" => sum(vec![
            dim(50.0, sm::LengthUnit::Percent),
            dim(4.0, sm::LengthUnit::Px),
        ]),
        "calc(100% - 1px)" => sum(vec![
            dim(100.0, sm::LengthUnit::Percent),
            neg(dim(1.0, sm::LengthUnit::Px)),
        ]),
        "calc(100% - 2px)" => sum(vec![
            dim(100.0, sm::LengthUnit::Percent),
            neg(dim(2.0, sm::LengthUnit::Px)),
        ]),
        "calc(100% - 4px)" => sum(vec![
            dim(100.0, sm::LengthUnit::Percent),
            neg(dim(4.0, sm::LengthUnit::Px)),
        ]),
        "calc(100% - 1ch)" => sum(vec![
            dim(100.0, sm::LengthUnit::Percent),
            neg(dim(1.0, sm::LengthUnit::Ch)),
        ]),
        "calc(max(100%, 24px))" => N::Max {
            values: vec![
                dim(100.0, sm::LengthUnit::Percent),
                dim(24.0, sm::LengthUnit::Px),
            ],
        },
        "calc(30px + 12px)" => sum(vec![
            dim(30.0, sm::LengthUnit::Px),
            dim(12.0, sm::LengthUnit::Px),
        ]),
        "calc(10px + 10px)" => sum(vec![
            dim(10.0, sm::LengthUnit::Px),
            dim(10.0, sm::LengthUnit::Px),
        ]),
        _ => {
            return sm::StyleValue::Unresolved {
                reason: sm::PENDING_CSS_CALCULATION.into(),
                text: text.into(),
                refinement: None,
            };
        }
    };
    math_expression(node)
}

/// The #1521 shape: an atomic flex item whose height is `calc(<percentage> - <length>)`
/// inside an atomic container that sits in a line box. `wrap_item` puts the item in a
/// span so it is not a direct child of the container.
fn atomic_percentage_calc_tree(
    container: Vec<sm::StyleDeclaration>,
    item: Vec<sm::StyleDeclaration>,
    wrap_item: bool,
) -> sm::Element {
    use sm::StyleProperty as P;
    let mut probe = displayed(
        element("probe", "button", vec![text("probe-text", "A")]),
        "inline-flex",
    );
    probe.style.extend([
        declaration(P::Grow, sm::StyleValue::Number { value: 1.0 }),
        declaration(P::FlexBasis, length(0.0, sm::LengthUnit::Percent)),
        declaration(P::BoxSizing, keyword("border-box")),
    ]);
    probe.style.extend(item);
    let probe = if wrap_item {
        element("wrapper", "span", vec![sm::Node::Element(probe)])
    } else {
        probe
    };
    let mut parent = element("parent", "div", vec![sm::Node::Element(probe)]);
    parent.style.extend(container);
    element(
        "line",
        "div",
        vec![sm::Node::Element(parent), text("after", "next")],
    )
}

fn definite_flex_container() -> Vec<sm::StyleDeclaration> {
    use sm::StyleProperty as P;
    vec![
        declaration(P::Display, keyword("inline-flex")),
        declaration(P::Height, px(36.0)),
        declaration(P::PaddingTop, px(3.0)),
        declaration(P::PaddingBottom, px(3.0)),
        declaration(P::BoxSizing, keyword("border-box")),
    ]
}

fn unproven_test_length(text: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        reason: "test unproven constraint".to_owned(),
        text: text.to_owned(),
        refinement: None,
    }
}

fn fragment(id: &str, children: Vec<sm::Node>) -> sm::Node {
    sm::Node::Fragment(sm::Fragment {
        id: id.to_owned(),
        provides: None,
        children,
        location: location(),
    })
}
