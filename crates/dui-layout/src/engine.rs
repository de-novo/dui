use crate::measure::{TextFont, TextMeasurer, TextStyle};
use crate::style::{ComputedStyle, LayoutEnvironment, compute_style, value_length_px};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use taffy::prelude::*;
use taffy::style_helpers::{flex, minmax, repeat};
use taffy::{
    AvailableSpace, Direction, LayoutInput as TaffyInput, MaxTrackSizingFunction,
    MinTrackSizingFunction, NodeId, Overflow, RepetitionCount, compute_leaf_layout,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutInput {
    pub component: String,
    pub width: f64,
    pub height: f64,
    pub root_font_size: Option<f64>,
    pub font_scale: Option<f64>,
    pub color_scheme: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxNode {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<BoxNode>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxTree {
    pub component: String,
    pub viewport: Size2,
    pub root: BoxNode,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Size2 {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutError(pub String);

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for LayoutError {}

pub trait LayoutMeasurer: TextMeasurer {}
impl<T: TextMeasurer> LayoutMeasurer for T {}

#[derive(Clone, Debug)]
struct LeafContext {
    text: String,
    style: TextStyle,
    intrinsic: Option<(f64, f64)>,
    no_wrap: bool,
    measure_insets: Size<f64>,
}

#[derive(Clone, Debug)]
struct InlineItem {
    id: String,
    tag: Option<String>,
    width: f64,
    height: f64,
    unresolved: Vec<String>,
}

#[derive(Clone, Debug)]
struct Record {
    model_id: String,
    kind: String,
    tag: Option<String>,
    taffy: NodeId,
    parent: Option<NodeId>,
    unresolved: Vec<String>,
    inline_items: Vec<InlineItem>,
    inline_align: Option<String>,
    translate_x: Option<sm::Length>,
    translate_y: Option<sm::Length>,
}

struct Builder<'a> {
    env: LayoutEnvironment,
    tree: TaffyTree<LeafContext>,
    records: Vec<Record>,
    measurer: &'a mut dyn TextMeasurer,
}

fn keyword(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<&str> {
    match values.get(&property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.as_str()),
        _ => None,
    }
}

fn number(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<f64> {
    match values.get(&property) {
        Some(sm::StyleValue::Number { value }) => Some(*value),
        _ => None,
    }
}

fn length(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<LengthPercentage> {
    match value {
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(LengthPercentage::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(LengthPercentage::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => value_length_px(value?, env, font_size, 0.0)
            .map(|px| LengthPercentage::length(px as f32)),
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| length(env, font_size, Some(v))),
        _ => None,
    }
}

fn length_auto(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<LengthPercentageAuto> {
    if matches!(value, Some(sm::StyleValue::Keyword { value }) if value == "auto") {
        return Some(LengthPercentageAuto::auto());
    }
    match value {
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(LengthPercentageAuto::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(LengthPercentageAuto::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => value_length_px(value?, env, font_size, 0.0)
            .map(|px| LengthPercentageAuto::length(px as f32)),
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| length_auto(env, font_size, Some(v))),
        _ => None,
    }
}

fn dimension(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<Dimension> {
    match value {
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(Dimension::auto()),
        Some(sm::StyleValue::Keyword { value }) if value == "fill" => Some(Dimension::percent(1.0)),
        Some(sm::StyleValue::Keyword { value }) if value == "fit" => Some(Dimension::fit_content()),
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(Dimension::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(Dimension::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => {
            value_length_px(value?, env, font_size, 0.0).map(|px| Dimension::length(px as f32))
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| dimension(env, font_size, Some(v))),
        _ => None,
    }
}

fn align_items(value: Option<&str>) -> Option<AlignItems> {
    Some(match value? {
        "start" => AlignItems::START,
        "center" => AlignItems::CENTER,
        "end" => AlignItems::END,
        "stretch" => AlignItems::STRETCH,
        "baseline" => AlignItems::BASELINE,
        _ => return None,
    })
}
fn align_self_value(value: Option<&str>) -> Option<AlignSelf> {
    align_items(value)
}
fn align_content_value(value: Option<&str>) -> Option<AlignContent> {
    Some(match value? {
        "start" => AlignContent::START,
        "center" => AlignContent::CENTER,
        "end" => AlignContent::END,
        "stretch" => AlignContent::STRETCH,
        "baseline" => AlignContent::START,
        "spaceBetween" => AlignContent::SPACE_BETWEEN,
        "spaceAround" => AlignContent::SPACE_AROUND,
        "spaceEvenly" => AlignContent::SPACE_EVENLY,
        _ => return None,
    })
}
fn justify_content_value(value: Option<&str>) -> Option<JustifyContent> {
    align_content_value(value)
}

fn font_size_of(style: &ComputedStyle, env: LayoutEnvironment, inherited_size: f64) -> f64 {
    style
        .values
        .get(&sm::StyleProperty::FontSize)
        .and_then(|value| value_length_px(value, env, inherited_size, 0.0))
        .unwrap_or(inherited_size)
        .max(0.1)
}

fn text_style(style: &ComputedStyle, env: LayoutEnvironment) -> TextStyle {
    let inherited = env.root_font_size;
    let size = font_size_of(style, env, inherited);
    let line_height = match style.values.get(&sm::StyleProperty::LineHeight) {
        Some(sm::StyleValue::Number { value }) => Some(value * size),
        other => other.and_then(|value| value_length_px(value, env, size, 0.0)),
    };
    let family = match style.values.get(&sm::StyleProperty::FontFamily) {
        Some(sm::StyleValue::Keyword { value }) => value.clone(),
        _ => "sans-serif".to_owned(),
    };
    let weight = number(&style.values, sm::StyleProperty::FontWeight).unwrap_or(400.0);
    let italic = keyword(&style.values, sm::StyleProperty::FontStyle) == Some("italic");
    let letter_spacing = style
        .values
        .get(&sm::StyleProperty::LetterSpacing)
        .and_then(|value| value_length_px(value, env, size, 0.0))
        .unwrap_or(0.0);
    let white_space = keyword(&style.values, sm::StyleProperty::WhiteSpace)
        .unwrap_or("normal")
        .to_owned();
    TextStyle {
        font: TextFont {
            family,
            size,
            weight,
            italic,
            letter_spacing,
        },
        line_height,
        white_space,
    }
}

fn inherited_only(style: &ComputedStyle) -> ComputedStyle {
    ComputedStyle {
        values: style
            .values
            .iter()
            .filter(|(property, _)| {
                crate::style::inherited(**property) || **property == sm::StyleProperty::Display
            })
            .map(|(property, value)| (*property, value.clone()))
            .collect(),
        unresolved: style.unresolved.clone(),
    }
}

fn literal_expr(expr: &sm::Expr) -> Option<String> {
    if let sm::Expr::Literal { value } = expr {
        match value {
            serde_json::Value::String(text) => Some(text.clone()),
            serde_json::Value::Number(number) => Some(number.to_string()),
            serde_json::Value::Bool(value) => Some(value.to_string()),
            _ => None,
        }
    } else {
        None
    }
}

fn node_text(node: &sm::Node) -> String {
    let mut out = String::new();
    if let sm::Node::Text(text) = node {
        for part in &text.parts {
            if let Some(part) = literal_expr(part) {
                out.push_str(&part);
            }
        }
    }
    out
}

fn subtree_text(nodes: &[sm::Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            sm::Node::Text(_) => out.push_str(&node_text(node)),
            sm::Node::Element(element) => out.push_str(&subtree_text(&element.children)),
            sm::Node::Fragment(fragment) => out.push_str(&subtree_text(&fragment.children)),
            _ => {}
        }
    }
    out
}

fn is_inline_tag(tag: &str) -> bool {
    matches!(
        tag,
        "a" | "abbr"
            | "b"
            | "bdi"
            | "bdo"
            | "br"
            | "cite"
            | "code"
            | "data"
            | "dfn"
            | "em"
            | "i"
            | "kbd"
            | "mark"
            | "q"
            | "rp"
            | "rt"
            | "ruby"
            | "s"
            | "samp"
            | "small"
            | "span"
            | "strong"
            | "sub"
            | "sup"
            | "time"
            | "u"
            | "var"
            | "wbr"
    )
}

fn default_display(tag: &str) -> &'static str {
    if is_inline_tag(tag) || matches!(tag, "circle" | "path" | "text") {
        "inline"
    } else if matches!(
        tag,
        "input" | "select" | "textarea" | "button" | "img" | "svg"
    ) {
        "inline-block"
    } else {
        "block"
    }
}

fn number_prop(element: &sm::Element, name: &str) -> Option<f64> {
    element
        .props
        .get(name)
        .and_then(literal_expr)
        .and_then(|value| value.parse::<f64>().ok())
}

fn replaced_intrinsic(element: &sm::Element) -> Option<(f64, f64)> {
    match element.tag.as_str() {
        "input" | "select" | "textarea" | "button" => Some((0.0, 0.0)),
        "video" | "canvas" => Some((0.0, 0.0)),
        "img" => {
            let width = number_prop(element, "width");
            let height = number_prop(element, "height");
            if let (Some(width), Some(height)) = (width, height) {
                Some((width, height))
            } else {
                Some((0.0, 0.0))
            }
        }
        "svg" => {
            let width = number_prop(element, "width");
            let height = number_prop(element, "height");
            if let (Some(width), Some(height)) = (width, height) {
                return Some((width, height));
            }
            let view_box = element.props.get("viewBox").and_then(literal_expr)?;
            let parts: Vec<f64> = view_box
                .split_whitespace()
                .filter_map(|part| part.parse().ok())
                .collect();
            if parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0 {
                Some((parts[2], parts[3]))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn taffy_style(style: &ComputedStyle, env: LayoutEnvironment, tag: &str, leaf: bool) -> Style {
    let mut out = Style {
        box_sizing: if keyword(&style.values, sm::StyleProperty::BoxSizing) == Some("border-box") {
            BoxSizing::BorderBox
        } else {
            BoxSizing::ContentBox
        },
        direction: if keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl") {
            Direction::Rtl
        } else {
            Direction::Ltr
        },
        ..Default::default()
    };
    let font_size = text_style(style, env).font.size;
    let display =
        keyword(&style.values, sm::StyleProperty::Display).unwrap_or_else(|| default_display(tag));
    let direction = keyword(&style.values, sm::StyleProperty::Direction);
    if direction == Some("overlay") {
        out.display = Display::Grid;
    } else if direction == Some("row") || direction == Some("column") {
        out.display = Display::Flex;
        out.flex_direction = if direction == Some("column") {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        };
    } else {
        out.display = match display {
            "none" | "contents" => Display::None,
            "flex" | "inline-flex" => Display::Flex,
            "grid" | "inline-grid" => Display::Grid,
            _ => Display::Block,
        };
    }
    if out.display == Display::Flex
        && keyword(&style.values, sm::StyleProperty::Direction).is_none()
    {
        out.flex_direction = FlexDirection::Row;
    }
    if out.display == Display::Grid && out.grid_template_columns.is_empty() {
        if let Some(minimum) = length(
            env,
            font_size,
            style.values.get(&sm::StyleProperty::GridColumnMinimum),
        ) {
            out.grid_template_columns = vec![repeat(
                RepetitionCount::AutoFill,
                vec![minmax(
                    MinTrackSizingFunction::from(minimum),
                    MaxTrackSizingFunction::fr(1.0),
                )],
            )];
        } else {
            out.grid_template_columns = vec![flex(1.0)];
        }
    }
    out.flex_wrap = match keyword(&style.values, sm::StyleProperty::Wrap) {
        Some("wrap") => FlexWrap::Wrap,
        Some("wrap-reverse") => FlexWrap::WrapReverse,
        _ => FlexWrap::NoWrap,
    };
    if let Some(value) = align_items(keyword(&style.values, sm::StyleProperty::AlignItems)) {
        out.align_items = value;
    }
    if let Some(value) = align_self_value(keyword(&style.values, sm::StyleProperty::AlignSelf)) {
        out.align_self = Some(value);
    }
    if let Some(value) = align_items(keyword(&style.values, sm::StyleProperty::JustifyItems)) {
        out.justify_items = value;
    }
    if let Some(value) = align_self_value(keyword(&style.values, sm::StyleProperty::JustifySelf)) {
        out.justify_self = Some(value);
    }
    if let Some(value) =
        align_content_value(keyword(&style.values, sm::StyleProperty::AlignContent))
    {
        out.align_content = value;
    }
    if let Some(value) =
        justify_content_value(keyword(&style.values, sm::StyleProperty::JustifyContent))
    {
        out.justify_content = value;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::Grow) {
        out.flex_grow = value as f32;
    }
    if let Some(value) = number(&style.values, sm::StyleProperty::Shrink) {
        out.flex_shrink = value as f32;
    }
    if let Some(value) = dimension(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::FlexBasis),
    ) {
        out.flex_basis = value;
    }

    let gap = length(env, font_size, style.values.get(&sm::StyleProperty::Gap));
    let row_gap = length(env, font_size, style.values.get(&sm::StyleProperty::RowGap)).or(gap);
    let column_gap = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::ColumnGap),
    )
    .or(gap);
    if let Some(value) = row_gap {
        out.gap.height = value;
    }
    if let Some(value) = column_gap {
        out.gap.width = value;
    }

    let padding_start = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingStart),
    );
    let padding_end = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingEnd),
    );
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingTop),
    ) {
        out.padding.top = value;
    }
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::PaddingBottom),
    ) {
        out.padding.bottom = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        padding_end
    } else {
        padding_start
    } {
        out.padding.left = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        padding_start
    } else {
        padding_end
    } {
        out.padding.right = value;
    }

    let margin_start = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginStart),
    );
    let margin_end = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginEnd),
    );
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginTop),
    ) {
        out.margin.top = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MarginBottom),
    ) {
        out.margin.bottom = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        margin_end
    } else {
        margin_start
    } {
        out.margin.left = value;
    }
    if let Some(value) = if out.direction == Direction::Rtl {
        margin_start
    } else {
        margin_end
    } {
        out.margin.right = value;
    }

    for (property, apply) in [
        (sm::StyleProperty::BorderTopWidth, 0usize),
        (sm::StyleProperty::BorderRightWidth, 1usize),
        (sm::StyleProperty::BorderBottomWidth, 2usize),
        (sm::StyleProperty::BorderLeftWidth, 3usize),
    ] {
        if let Some(value) = length(env, font_size, style.values.get(&property)) {
            match apply {
                0 => out.border.top = value,
                1 => out.border.right = value,
                2 => out.border.bottom = value,
                _ => out.border.left = value,
            }
        }
    }
    if let Some(value) = length(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::BorderWidth),
    ) {
        out.border = Rect {
            left: value,
            right: value,
            top: value,
            bottom: value,
        };
        for property in [
            sm::StyleProperty::BorderTopWidth,
            sm::StyleProperty::BorderRightWidth,
            sm::StyleProperty::BorderBottomWidth,
            sm::StyleProperty::BorderLeftWidth,
        ] {
            if let Some(specific) = length(env, font_size, style.values.get(&property)) {
                if property == sm::StyleProperty::BorderTopWidth {
                    out.border.top = specific;
                }
                if property == sm::StyleProperty::BorderRightWidth {
                    out.border.right = specific;
                }
                if property == sm::StyleProperty::BorderBottomWidth {
                    out.border.bottom = specific;
                }
                if property == sm::StyleProperty::BorderLeftWidth {
                    out.border.left = specific;
                }
            }
        }
    }

    if let Some(value) = dimension(env, font_size, style.values.get(&sm::StyleProperty::Width)) {
        out.size.width = value;
    }
    if let Some(value) = dimension(env, font_size, style.values.get(&sm::StyleProperty::Height)) {
        out.size.height = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MinWidth),
    ) {
        out.min_size.width = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MinHeight),
    ) {
        out.min_size.height = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MaxWidth),
    ) {
        out.max_size.width = value;
    }
    if let Some(value) = length_auto(
        env,
        font_size,
        style.values.get(&sm::StyleProperty::MaxHeight),
    ) {
        out.max_size.height = value;
    }

    out.position = match keyword(&style.values, sm::StyleProperty::Position) {
        Some("relative") => Position::Relative,
        Some("absolute") => Position::Absolute,
        Some("fixed") => Position::Fixed,
        Some("sticky") => Position::Sticky,
        _ => Position::Static,
    };
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Top)) {
        out.inset.top = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Right)) {
        out.inset.right = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Bottom)) {
        out.inset.bottom = value;
    }
    if let Some(value) = length_auto(env, font_size, style.values.get(&sm::StyleProperty::Left)) {
        out.inset.left = value;
    }

    out.overflow.x = match keyword(&style.values, sm::StyleProperty::OverflowX) {
        Some("hidden") => Overflow::Hidden,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        Some("clip") => Overflow::Clip,
        _ => Overflow::Visible,
    };
    out.overflow.y = match keyword(&style.values, sm::StyleProperty::OverflowY) {
        Some("hidden") => Overflow::Hidden,
        Some("scroll") | Some("auto") => Overflow::Scroll,
        Some("clip") => Overflow::Clip,
        _ => Overflow::Visible,
    };
    if matches!(
        tag,
        "input" | "select" | "textarea" | "img" | "video" | "canvas"
    ) {
        out.item_is_compressible_replaced = true;
        out.item_is_replaced = matches!(tag, "img" | "video" | "canvas");
    }
    if leaf && out.display == Display::Block {
        out.item_is_compressible_replaced = true;
    }
    out
}

fn inline_level(node: &sm::Node, inherited: &ComputedStyle, env: LayoutEnvironment) -> bool {
    match node {
        sm::Node::Text(_) => true,
        sm::Node::Element(element) => {
            let style = compute_style(&element.style, inherited, env);
            let display = keyword(&style.values, sm::StyleProperty::Display)
                .unwrap_or_else(|| default_display(&element.tag));
            matches!(display, "inline" | "inline-block")
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .all(|child| inline_level(child, inherited, env)),
        _ => false,
    }
}

fn inline_items_for(
    nodes: &[sm::Node],
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> Vec<InlineItem> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            sm::Node::Element(element) => {
                let style = compute_style(&element.style, inherited, env);
                let text = subtree_text(&element.children);
                let text_style = text_style(&style, env);
                let measured = measurer.measure(&text, &text_style, None);
                out.push(InlineItem {
                    id: element.id.clone(),
                    tag: Some(element.tag.clone()),
                    width: measured.width,
                    height: (text_style.font.size * 1.15).min(measured.height),
                    unresolved: style.unresolved,
                });
            }
            sm::Node::Fragment(fragment) => {
                out.extend(inline_items_for(
                    &fragment.children,
                    inherited,
                    env,
                    measurer,
                ));
            }
            _ => {}
        }
    }
    out
}

fn translation_lengths(style: &ComputedStyle) -> (Option<sm::Length>, Option<sm::Length>) {
    let Some(sm::StyleValue::Transforms { operations }) =
        style.values.get(&sm::StyleProperty::Transform)
    else {
        return (None, None);
    };
    let mut x = None;
    let mut y = None;
    for operation in operations {
        if let sm::TransformOperation::Translate(translate) = operation {
            x = Some(translate.translate.x.clone());
            y = Some(translate.translate.y.clone());
        }
    }
    (x, y)
}

impl<'a> Builder<'a> {
    fn leaf(
        &mut self,
        id: String,
        kind: String,
        tag: Option<String>,
        style: &ComputedStyle,
        text: String,
        text_style: TextStyle,
        intrinsic: Option<(f64, f64)>,
        inline_items: Vec<InlineItem>,
        inline_align: Option<String>,
        parent: Option<NodeId>,
    ) -> NodeId {
        self.leaf_with_measure_insets(
            id,
            kind,
            tag,
            style,
            text,
            text_style,
            intrinsic,
            inline_items,
            inline_align,
            parent,
            Size {
                width: 0.0,
                height: 0.0,
            },
        )
    }

    fn leaf_with_measure_insets(
        &mut self,
        id: String,
        kind: String,
        tag: Option<String>,
        style: &ComputedStyle,
        text: String,
        text_style: TextStyle,
        intrinsic: Option<(f64, f64)>,
        inline_items: Vec<InlineItem>,
        inline_align: Option<String>,
        parent: Option<NodeId>,
        measure_insets: Size<f64>,
    ) -> NodeId {
        let mut taffy_style = taffy_style(style, self.env, tag.as_deref().unwrap_or("span"), true);
        if let Some((natural_width, natural_height)) = intrinsic {
            if natural_width > 0.0 && natural_height > 0.0 {
                taffy_style.aspect_ratio = Some((natural_width / natural_height) as f32);
            }
        }
        let display = keyword(&style.values, sm::StyleProperty::Display).unwrap_or("");
        let no_wrap = matches!(display, "inline-flex");
        let context = LeafContext {
            text,
            style: text_style,
            intrinsic,
            no_wrap,
            measure_insets,
        };
        let node = self
            .tree
            .new_leaf_with_context(taffy_style, context)
            .expect("allocate leaf");
        self.records.push(Record {
            model_id: id,
            kind,
            tag,
            taffy: node,
            parent,
            unresolved: style.unresolved.clone(),
            inline_items,
            inline_align,
            translate_x: translation_lengths(style).0,
            translate_y: translation_lengths(style).1,
        });
        node
    }

    fn build_node(
        &mut self,
        node: &sm::Node,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        match node {
            sm::Node::Text(text) => {
                let style = inherited_only(inherited);
                let content = text
                    .parts
                    .iter()
                    .filter_map(literal_expr)
                    .collect::<String>();
                if content.trim().is_empty()
                    && !matches!(
                        keyword(&style.values, sm::StyleProperty::WhiteSpace),
                        Some("pre") | Some("pre-wrap")
                    )
                {
                    return Vec::new();
                }
                vec![self.leaf(
                    text.id.clone(),
                    "text".to_owned(),
                    None,
                    &style,
                    content,
                    text_style(&style, self.env),
                    None,
                    Vec::new(),
                    None,
                    parent,
                )]
            }
            sm::Node::Placeholder(placeholder) => {
                let style = inherited_only(inherited);
                let mut measure_style = text_style(&style, self.env);
                measure_style.font.family = "ui-monospace, monospace".to_owned();
                measure_style.font.size = 11.0;
                measure_style.font.weight = 400.0;
                measure_style.font.italic = false;
                measure_style.font.letter_spacing = 0.0;
                measure_style.line_height = Some(15.4);
                measure_style.white_space = "normal".to_owned();
                vec![self.leaf_with_measure_insets(
                    placeholder.id.clone(),
                    "placeholder".to_owned(),
                    Some("div".to_owned()),
                    &style,
                    placeholder.reason.clone(),
                    measure_style,
                    None,
                    Vec::new(),
                    None,
                    parent,
                    Size {
                        width: 10.0,
                        height: 4.0,
                    },
                )]
            }
            sm::Node::Fragment(fragment) => fragment
                .children
                .iter()
                .flat_map(|child| self.build_node(child, inherited, parent))
                .collect(),
            sm::Node::Element(element) => self.build_element(element, inherited, parent),
            sm::Node::Layer(layer) => {
                let element = sm::Element {
                    prop_sources: Vec::new(),
                    id: layer.id.clone(),
                    tag: "div".to_owned(),
                    role: None,
                    module: None,
                    package: None,
                    props: BTreeMap::new(),
                    class_evidence: None,
                    style: layer.style.clone(),
                    unresolved_style: Vec::new(),
                    children: layer.children.clone(),
                    location: layer.location.clone(),
                };
                self.build_element(&element, inherited, parent)
            }
            sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_) => Vec::new(),
        }
    }

    fn build_element(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        let style = compute_style(&element.style, inherited, self.env);
        if element.tag == "option" {
            return Vec::new();
        }
        let display = keyword(&style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(&element.tag));
        let inline_group = matches!(display, "block" | "inline-block" | "inline")
            && !element.children.is_empty()
            && element
                .children
                .iter()
                .all(|child| inline_level(child, &style, self.env));
        let all_text = !element.children.is_empty()
            && element
                .children
                .iter()
                .all(|child| matches!(child, sm::Node::Text(_)));
        let no_children = element.children.is_empty();
        let intrinsic = replaced_intrinsic(element);
        if element.tag == "svg" || all_text || no_children || inline_group {
            let text = subtree_text(&element.children);
            let text_style = text_style(&style, self.env);
            let items = if inline_group && !all_text {
                inline_items_for(&element.children, &style, self.env, self.measurer)
            } else {
                Vec::new()
            };
            let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
            return vec![self.leaf(
                element.id.clone(),
                "element".to_owned(),
                Some(element.tag.clone()),
                &style,
                text,
                text_style,
                intrinsic,
                items,
                align,
                parent,
            )];
        }
        let mut children = Vec::new();
        let taffy_style = taffy_style(&style, self.env, &element.tag, false);
        let child_parent_placeholder = None;
        for child in &element.children {
            children.extend(self.build_node(child, &style, child_parent_placeholder));
        }
        let node = self
            .tree
            .new_with_children(taffy_style, &children)
            .expect("allocate element");
        for child in &children {
            if let Some(record) = self
                .records
                .iter_mut()
                .find(|record| record.taffy == *child && record.parent.is_none())
            {
                record.parent = Some(node);
            }
        }
        self.records.push(Record {
            model_id: element.id.clone(),
            kind: "element".to_owned(),
            tag: Some(element.tag.clone()),
            taffy: node,
            parent,
            unresolved: style.unresolved.clone(),
            inline_items: Vec::new(),
            inline_align: None,
            translate_x: translation_lengths(&style).0,
            translate_y: translation_lengths(&style).1,
        });
        vec![node]
    }
}

fn absolute_box(
    records: &BTreeMap<u64, &Record>,
    tree: &TaffyTree<LeafContext>,
    record: &Record,
    offset_x: f64,
    offset_y: f64,
    children: &BTreeMap<u64, Vec<NodeId>>,
) -> BoxNode {
    let layout = tree.layout(record.taffy).expect("layout recorded node");
    let width = f64::from(layout.size.width);
    let height = f64::from(layout.size.height);
    let mut x = offset_x + f64::from(layout.location.x);
    let mut y = offset_y + f64::from(layout.location.y);
    if let Some(length) = &record.translate_x {
        x += crate::style::length_px_public(length, 16.0, width);
    }
    if let Some(length) = &record.translate_y {
        y += crate::style::length_px_public(length, 16.0, height);
    }
    let mut out = BoxNode {
        id: record.model_id.clone(),
        kind: record.kind.clone(),
        tag: record.tag.clone(),
        x,
        y,
        width,
        height,
        unresolved: record.unresolved.clone(),
        children: Vec::new(),
    };
    if let Some(ids) = children.get(&u64::from(record.taffy)) {
        for child in ids {
            if let Some(child_record) = records.get(&u64::from(*child)) {
                out.children
                    .push(absolute_box(records, tree, child_record, x, y, children));
            }
        }
    }
    if !record.inline_items.is_empty() {
        let total: f64 = record.inline_items.iter().map(|item| item.width).sum();
        let mut cursor = match record.inline_align.as_deref() {
            Some("center") => x + (out.width - total) / 2.0,
            Some("right") | Some("end") => x + out.width - total,
            _ => x,
        };
        for item in &record.inline_items {
            out.children.push(BoxNode {
                id: item.id.clone(),
                kind: "element".to_owned(),
                tag: item.tag.clone(),
                x: cursor,
                y,
                width: item.width,
                height: item.height,
                unresolved: item.unresolved.clone(),
                children: Vec::new(),
            });
            cursor += item.width;
        }
    }
    out
}

pub fn layout_model(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> Result<BoxTree, LayoutError> {
    let component = model
        .components
        .iter()
        .find(|component| component.id == input.component)
        .ok_or_else(|| LayoutError(format!("component not found: {}", input.component)))?;
    let root_font_size = input
        .root_font_size
        .or_else(|| {
            model.document_style.as_ref().and_then(|style| {
                style.root_font_size.as_ref().and_then(|length| {
                    if length.unit == sm::LengthUnit::Px {
                        Some(length.value)
                    } else {
                        None
                    }
                })
            })
        })
        .unwrap_or(16.0);
    let dark = input
        .color_scheme
        .as_deref()
        .map(|scheme| scheme == "dark")
        .or_else(|| {
            model.document_style.as_ref().and_then(|style| {
                style
                    .color_scheme
                    .map(|scheme| matches!(scheme, sm::ColorScheme::Dark))
            })
        })
        .unwrap_or(false);
    let env = LayoutEnvironment {
        width: input.width,
        height: input.height,
        root_font_size,
        font_scale: input.font_scale.unwrap_or(1.0),
        dark,
    };
    let mut document_values = ComputedStyle::default();
    if let Some(document) = &model.document_style {
        if let Some(root) = &document.root {
            document_values = compute_style(&root.style, &document_values, env);
        }
        if let Some(body) = &document.body {
            document_values = compute_style(&body.style, &document_values, env);
        }
    }
    let mut builder = Builder {
        env,
        tree: TaffyTree::new(),
        records: Vec::new(),
        measurer,
    };
    builder.tree.disable_rounding();
    let roots = builder.build_node(&component.root, &document_values, None);
    let Some(root) = roots.first().copied() else {
        return Err(LayoutError(
            "component expands to no layout nodes".to_owned(),
        ));
    };
    let mut root_style = builder
        .tree
        .style(root)
        .cloned()
        .map_err(|error| LayoutError(error.to_string()))?;
    if root_style.size.width == Dimension::auto() {
        root_style.size.width = Dimension::length(input.width as f32);
    }
    builder
        .tree
        .set_style(root, root_style)
        .map_err(|error| LayoutError(error.to_string()))?;
    let available = Size {
        width: AvailableSpace::Definite(input.width as f32),
        height: AvailableSpace::Definite(input.height as f32),
    };
    builder
        .tree
        .compute_layout_with_measure(
            root,
            available,
            |inputs: TaffyInput, _node, context, style| {
                compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known_dimensions, available_space| {
                        let Some(context) = context else {
                            return Size::zero();
                        };
                        if let Some((natural_width, natural_height)) = context.intrinsic {
                            let ratio = if natural_width > 0.0 && natural_height > 0.0 {
                                natural_height / natural_width
                            } else {
                                1.0
                            };
                            return match (known_dimensions.width, known_dimensions.height) {
                                (Some(width), Some(height)) => Size { width, height },
                                (Some(width), None) => Size {
                                    width,
                                    height: width * ratio as f32,
                                },
                                (None, Some(height)) => Size {
                                    width: height / ratio as f32,
                                    height,
                                },
                                (None, None) => Size {
                                    width: natural_width as f32,
                                    height: natural_height as f32,
                                },
                            };
                        }
                        let width_limit = if context.no_wrap {
                            None
                        } else {
                            known_dimensions
                                .width
                                .or_else(|| available_space.width.into_option())
                                .map(f64::from)
                        };
                        let width_limit = width_limit
                            .map(|width| (width - context.measure_insets.width).max(0.0));
                        let measured =
                            builder
                                .measurer
                                .measure(&context.text, &context.style, width_limit);
                        Size {
                            width: known_dimensions
                                .width
                                .unwrap_or((measured.width + context.measure_insets.width) as f32),
                            height: known_dimensions.height.unwrap_or(
                                (measured.height + context.measure_insets.height) as f32,
                            ),
                        }
                    },
                )
            },
        )
        .map_err(|error| LayoutError(error.to_string()))?;
    let mut by_id = BTreeMap::new();
    let mut children: BTreeMap<u64, Vec<NodeId>> = BTreeMap::new();
    for record in &builder.records {
        by_id.insert(u64::from(record.taffy), record);
        if let Some(parent) = record.parent {
            children
                .entry(u64::from(parent))
                .or_default()
                .push(record.taffy);
        }
    }
    let Some(root_record) = by_id.get(&u64::from(root)).copied() else {
        return Err(LayoutError("root layout record missing".to_owned()));
    };
    let root_box = absolute_box(&by_id, &builder.tree, root_record, 0.0, 0.0, &children);
    Ok(BoxTree {
        component: input.component.clone(),
        viewport: Size2 {
            width: input.width,
            height: input.height,
        },
        root: root_box,
    })
}
