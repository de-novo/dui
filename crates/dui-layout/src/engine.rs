use crate::measure::{TextFont, TextMeasure, TextMeasurer, TextStyle};
use crate::style::{ComputedStyle, LayoutEnvironment, compute_style, value_length_px};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use taffy::prelude::*;
use taffy::style_helpers::{flex, line, minmax, repeat, span};
use taffy::{
    AvailableSpace, Direction, GridPlacement, LayoutInput as TaffyInput, MaxTrackSizingFunction,
    MinTrackSizingFunction, NodeId, Overflow, RepetitionCount, TrackSizingFunction,
    compute_leaf_layout,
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
    inline_tokens: Vec<InlineToken>,
}

#[derive(Clone, Debug)]
struct InlineItem {
    id: String,
    tag: Option<String>,
    unresolved: Vec<String>,
    atomic: bool,
    horizontal_start: f64,
    horizontal_end: f64,
    vertical_extras: f64,
}

#[derive(Clone, Debug)]
struct InlineChar {
    ch: char,
    item: Option<usize>,
    style: TextStyle,
}

#[derive(Clone, Debug)]
struct InlineSegment {
    item: Option<usize>,
    width: f64,
    height: f64,
}

#[derive(Clone, Debug)]
struct InlineToken {
    segments: Vec<InlineSegment>,
    width: f64,
    line_height: f64,
    space: bool,
    hard_break: bool,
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
    inline_tokens: Vec<InlineToken>,
    inline_align: Option<String>,
    translate_x: Option<sm::Length>,
    translate_y: Option<sm::Length>,
    order: i64,
}

struct Builder<'a> {
    env: LayoutEnvironment,
    tree: TaffyTree<LeafContext>,
    records: Vec<Record>,
    measurer: &'a mut dyn TextMeasurer,
    table_columns: Option<TableBuildContext>,
    tables: Vec<TableLayoutPlan>,
    table_row_column: Option<usize>,
    child_item_context: Vec<bool>,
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

fn collapse_white_space(text: &str, white_space: &str) -> String {
    match white_space {
        "pre" | "pre-wrap" => text.to_owned(),
        "pre-line" => {
            let mut out = String::new();
            let mut pending_space = false;
            for ch in text.chars() {
                if ch == '\n' || ch == '\r' {
                    out.push(ch);
                    pending_space = false;
                } else if ch.is_whitespace() {
                    pending_space = !out.is_empty();
                } else {
                    if pending_space {
                        out.push(' ');
                        pending_space = false;
                    }
                    out.push(ch);
                }
            }
            out
        }
        _ => text.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

fn collapse_leaf_white_space(text: &str, white_space: &str, preserve_boundary: bool) -> String {
    let collapsed = collapse_white_space(text, white_space);
    if !preserve_boundary || matches!(white_space, "pre" | "pre-wrap" | "pre-line") {
        return collapsed;
    }
    let mut out = collapsed;
    let literal_space_boundaries = !text.chars().any(|ch| matches!(ch, '\n' | '\r' | '\t'));
    if literal_space_boundaries && text.starts_with(' ') && !out.starts_with(' ') {
        out.insert(0, ' ');
    }
    if literal_space_boundaries && text.ends_with(' ') && !out.ends_with(' ') {
        out.push(' ');
    }
    out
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

fn effective_line_height(style: &TextStyle) -> f64 {
    style
        .line_height
        .unwrap_or(style.font.size * 1.2)
        .max(style.font.size)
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
        "input" | "select" | "textarea" => Some((0.0, 0.0)),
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

fn grid_track_length(
    length: &sm::Length,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<LengthPercentage> {
    if length.unit == sm::LengthUnit::Percent {
        Some(LengthPercentage::percent((length.value / 100.0) as f32))
    } else {
        value_length_px(
            &sm::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            },
            env,
            font_size,
            0.0,
        )
        .map(|px| LengthPercentage::length(px as f32))
    }
}

fn min_grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<MinTrackSizingFunction> {
    Some(match track {
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => MinTrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            MinTrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            MinTrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::Fraction(_) | sm::GridTrack::MinMax(_) => return None,
    })
}

fn max_grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<MaxTrackSizingFunction> {
    Some(match track {
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
        sm::GridTrack::Fraction(fraction) => MaxTrackSizingFunction::from_fr(fraction.fr),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => MaxTrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            MaxTrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            MaxTrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::MinMax(_) => return None,
    })
}

fn grid_track(
    track: &sm::GridTrack,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<TrackSizingFunction> {
    Some(match track {
        sm::GridTrack::MinMax(minmax_track) => minmax(
            min_grid_track(&minmax_track.min, env, font_size)?,
            max_grid_track(&minmax_track.max, env, font_size)?,
        ),
        sm::GridTrack::Fraction(fraction) => flex(fraction.fr),
        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto) => TrackSizingFunction::AUTO,
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MinContent) => {
            TrackSizingFunction::MIN_CONTENT
        }
        sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent) => {
            TrackSizingFunction::MAX_CONTENT
        }
        sm::GridTrack::Length(length) => grid_track_length(length, env, font_size)?.into(),
    })
}

fn explicit_grid_tracks(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<Vec<taffy::GridTemplateComponent<String>>> {
    let sm::StyleValue::Tracks { tracks } = value? else {
        return None;
    };
    tracks
        .iter()
        .map(|track| grid_track(track, env, font_size).map(taffy::GridTemplateComponent::Single))
        .collect()
}

fn auto_fit_grid_tracks(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<Vec<taffy::GridTemplateComponent<String>>> {
    match value? {
        sm::StyleValue::Keyword { value } if value == "single" => Some(vec![flex(1.0)]),
        sm::StyleValue::Length { value, unit } => {
            let minimum = if *unit == sm::LengthUnit::Percent {
                LengthPercentage::percent((*value / 100.0) as f32)
            } else {
                LengthPercentage::length(value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )? as f32)
            };
            Some(vec![repeat(
                RepetitionCount::AutoFit,
                vec![minmax(minimum.into(), MaxTrackSizingFunction::from_fr(1.0))],
            )])
        }
        sm::StyleValue::Token { resolved, .. } => {
            auto_fit_grid_tracks(resolved.as_deref(), env, font_size)
        }
        _ => None,
    }
}

fn grid_placement_value(value: Option<f64>) -> GridPlacement {
    value
        .filter(|line_number| *line_number != 0.0 && line_number.is_finite())
        .map(|line_number| line(line_number.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16))
        .unwrap_or(GridPlacement::Auto)
}

fn grid_item_placement(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    start: sm::StyleProperty,
    end: sm::StyleProperty,
    span_property: sm::StyleProperty,
) -> Line<GridPlacement> {
    let span_value = number(values, span_property)
        .filter(|span| *span > 0.0 && span.is_finite())
        .map(|span| span.round().clamp(1.0, u16::MAX as f64) as u16);
    Line {
        start: grid_placement_value(number(values, start)),
        end: if let Some(span_count) = span_value {
            span(span_count)
        } else {
            grid_placement_value(number(values, end))
        },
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
    if out.display == Display::Grid {
        if let Some(columns) = explicit_grid_tracks(
            style.values.get(&sm::StyleProperty::GridTemplateColumns),
            env,
            font_size,
        )
        .or_else(|| {
            auto_fit_grid_tracks(
                style.values.get(&sm::StyleProperty::GridColumnMinimum),
                env,
                font_size,
            )
        }) {
            out.grid_template_columns = columns;
        } else if out.grid_template_columns.is_empty() {
            out.grid_template_columns = vec![flex(1.0)];
        }
        if let Some(rows) = explicit_grid_tracks(
            style.values.get(&sm::StyleProperty::GridTemplateRows),
            env,
            font_size,
        ) {
            out.grid_template_rows = rows;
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
    out.grid_column = grid_item_placement(
        &style.values,
        sm::StyleProperty::GridColumnStart,
        sm::StyleProperty::GridColumnEnd,
        sm::StyleProperty::GridColumnSpan,
    );
    out.grid_row = grid_item_placement(
        &style.values,
        sm::StyleProperty::GridRowStart,
        sm::StyleProperty::GridRowEnd,
        sm::StyleProperty::GridRowSpan,
    );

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
    if tag == "table" {
        out.item_is_table = true;
    }
    if leaf && matches!(display, "inline" | "inline-block") {
        out.item_is_table = true;
    }
    out
}

fn inline_level(node: &sm::Node, inherited: &ComputedStyle, env: LayoutEnvironment) -> bool {
    match node {
        sm::Node::Text(_) => true,
        sm::Node::Element(element) => {
            if matches!(
                element.tag.as_str(),
                "circle" | "ellipse" | "line" | "path" | "polygon" | "polyline" | "rect" | "use"
            ) {
                return false;
            }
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

fn inline_content_for(
    nodes: &[sm::Node],
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> (Vec<InlineItem>, Vec<InlineToken>) {
    fn append_chars(
        nodes: &[sm::Node],
        inherited: &ComputedStyle,
        env: LayoutEnvironment,
        items: &mut Vec<InlineItem>,
        chars: &mut Vec<InlineChar>,
        containing_item: Option<usize>,
    ) {
        for node in nodes {
            match node {
                sm::Node::Text(text) => {
                    let style = text_style(inherited, env);
                    for ch in text
                        .parts
                        .iter()
                        .filter_map(literal_expr)
                        .collect::<String>()
                        .chars()
                    {
                        chars.push(InlineChar {
                            ch,
                            item: containing_item,
                            style: style.clone(),
                        });
                    }
                }
                sm::Node::Element(element) => {
                    let style = compute_style(&element.style, inherited, env);
                    let item = containing_item.or_else(|| {
                        let display = keyword(&style.values, sm::StyleProperty::Display)
                            .unwrap_or_else(|| default_display(&element.tag));
                        let font_size = text_style(&style, env).font.size;
                        let horizontal_start = [
                            sm::StyleProperty::PaddingStart,
                            sm::StyleProperty::BorderLeftWidth,
                        ]
                        .iter()
                        .map(|property| {
                            horizontal_style_px(&style.values, *property, env, font_size)
                        })
                        .sum();
                        let horizontal_end = [
                            sm::StyleProperty::PaddingEnd,
                            sm::StyleProperty::BorderRightWidth,
                        ]
                        .iter()
                        .map(|property| {
                            horizontal_style_px(&style.values, *property, env, font_size)
                        })
                        .sum();
                        let vertical_extras = [
                            sm::StyleProperty::PaddingTop,
                            sm::StyleProperty::PaddingBottom,
                            sm::StyleProperty::BorderTopWidth,
                            sm::StyleProperty::BorderBottomWidth,
                        ]
                        .iter()
                        .map(|property| {
                            horizontal_style_px(&style.values, *property, env, font_size)
                        })
                        .sum();
                        items.push(InlineItem {
                            id: element.id.clone(),
                            tag: Some(element.tag.clone()),
                            unresolved: style.unresolved.clone(),
                            atomic: matches!(
                                display,
                                "inline-block" | "inline-flex" | "inline-grid"
                            ),
                            horizontal_start,
                            horizontal_end,
                            vertical_extras,
                        });
                        Some(items.len() - 1)
                    });
                    append_chars(&element.children, &style, env, items, chars, item);
                }
                sm::Node::Fragment(fragment) => append_chars(
                    &fragment.children,
                    inherited,
                    env,
                    items,
                    chars,
                    containing_item,
                ),
                _ => {}
            }
        }
    }

    fn measured_token(
        chars: &[InlineChar],
        measurer: &mut dyn TextMeasurer,
        space: bool,
    ) -> InlineToken {
        let mut segments = Vec::new();
        let mut measured_normal_line_height: f64 = 0.0;
        let mut start = 0usize;
        while start < chars.len() {
            let mut end = start + 1;
            while end < chars.len()
                && chars[end].item == chars[start].item
                && chars[end].style == chars[start].style
            {
                end += 1;
            }
            let text: String = chars[start..end].iter().map(|part| part.ch).collect();
            let style = &chars[start].style;
            let measured = measurer.measure(&text, style, None);
            if style.line_height.is_none() {
                measured_normal_line_height = measured_normal_line_height.max(measured.height);
            }
            segments.push(InlineSegment {
                item: chars[start].item,
                width: measured.width,
                height: if style.line_height.is_none() {
                    measured.height
                } else {
                    style.font.size * 1.2
                },
            });
            start = end;
        }
        InlineToken {
            width: segments.iter().map(|segment| segment.width).sum(),
            line_height: chars
                .iter()
                .filter(|part| part.style.line_height.is_some())
                .map(|part| effective_line_height(&part.style))
                .fold(measured_normal_line_height, f64::max),
            hard_break: chars.iter().any(|part| part.ch == '\n' || part.ch == '\r'),
            segments,
            space,
        }
    }

    let mut items = Vec::new();
    let mut chars = Vec::new();
    append_chars(nodes, inherited, env, &mut items, &mut chars, None);

    let mut normalized: Vec<InlineChar> = Vec::new();
    let mut pending_space: Option<InlineChar> = None;
    for mut part in chars {
        let preserve = part.style.white_space.starts_with("pre");
        if !preserve && part.ch.is_whitespace() {
            if !normalized.is_empty() && pending_space.is_none() {
                part.ch = ' ';
                pending_space = Some(part);
            }
            continue;
        }
        if let Some(space) = pending_space.take() {
            normalized.push(space);
        }
        normalized.push(part);
    }

    let mut tokens = Vec::new();
    let mut word: Vec<InlineChar> = Vec::new();
    let mut index = 0usize;
    while index < normalized.len() {
        if let Some(item_index) = normalized[index]
            .item
            .filter(|item_index| items[*item_index].atomic)
        {
            if !word.is_empty() {
                tokens.push(measured_token(&word, measurer, false));
                word.clear();
            }
            let mut end = index + 1;
            while end < normalized.len() && normalized[end].item == Some(item_index) {
                end += 1;
            }
            let mut token = measured_token(&normalized[index..end], measurer, false);
            let item = &items[item_index];
            let outer_height = token.line_height + item.vertical_extras;
            for segment in &mut token.segments {
                if segment.item == Some(item_index) {
                    segment.height = outer_height;
                }
            }
            if item.horizontal_start > 0.0 {
                token.segments.insert(
                    0,
                    InlineSegment {
                        item: Some(item_index),
                        width: item.horizontal_start,
                        height: outer_height,
                    },
                );
            }
            if item.horizontal_end > 0.0 {
                token.segments.push(InlineSegment {
                    item: Some(item_index),
                    width: item.horizontal_end,
                    height: outer_height,
                });
            }
            token.width = token.segments.iter().map(|segment| segment.width).sum();
            token.line_height = token.line_height.max(outer_height);
            tokens.push(token);
            index = end;
            continue;
        }
        let part = normalized[index].clone();
        if part.ch.is_whitespace() {
            if !word.is_empty() {
                tokens.push(measured_token(&word, measurer, false));
                word.clear();
            }
            tokens.push(measured_token(&[part], measurer, true));
        } else {
            let break_after = part.ch == '-';
            word.push(part);
            if break_after {
                tokens.push(measured_token(&word, measurer, false));
                word.clear();
            }
        }
        index += 1;
    }
    if !word.is_empty() {
        tokens.push(measured_token(&word, measurer, false));
    }
    (items, tokens)
}

fn horizontal_style_px(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
) -> f64 {
    match values.get(&property) {
        Some(value @ sm::StyleValue::Length { unit, .. }) if *unit != sm::LengthUnit::Percent => {
            value_length_px(value, env, font_size, 0.0).unwrap_or(0.0)
        }
        Some(value @ sm::StyleValue::Clamp { .. }) => {
            value_length_px(value, env, font_size, 0.0).unwrap_or(0.0)
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .map(|resolved| {
                horizontal_style_px(
                    &BTreeMap::from([(property, resolved.clone())]),
                    property,
                    env,
                    font_size,
                )
            })
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

fn cell_horizontal_extras(style: &ComputedStyle, env: LayoutEnvironment) -> f64 {
    let font_size = text_style(style, env).font.size;
    [
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
        sm::StyleProperty::BorderLeftWidth,
        sm::StyleProperty::BorderRightWidth,
    ]
    .iter()
    .map(|property| horizontal_style_px(&style.values, *property, env, font_size))
    .sum()
}

#[derive(Clone, Copy, Debug)]
struct TableColumnMeasure {
    min_content: f64,
    max_content: f64,
}

#[derive(Clone, Debug)]
struct TableBuildContext {
    columns: Vec<TableColumnMeasure>,
    rows: Vec<NodeId>,
}

#[derive(Clone, Debug)]
struct TableLayoutPlan {
    table: NodeId,
    rows: Vec<NodeId>,
    columns: Vec<TableColumnMeasure>,
}

fn measure_table_columns(
    table: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
) -> Vec<TableColumnMeasure> {
    fn row_elements(element: &sm::Element) -> Vec<&sm::Element> {
        let mut rows = Vec::new();
        for child in &element.children {
            if let sm::Node::Element(child) = child {
                if child.tag == "tr" {
                    rows.push(child);
                } else if matches!(child.tag.as_str(), "thead" | "tbody" | "tfoot") {
                    rows.extend(row_elements(child));
                }
            }
        }
        rows
    }

    let table_style = compute_style(&table.style, inherited, env);
    let mut widths = Vec::<TableColumnMeasure>::new();
    for row in row_elements(table) {
        let row_style = compute_style(&row.style, &table_style, env);
        let mut column = 0usize;
        for child in &row.children {
            let sm::Node::Element(cell) = child else {
                continue;
            };
            if !matches!(cell.tag.as_str(), "td" | "th") {
                continue;
            }
            let cell_style = compute_style(&cell.style, &row_style, env);
            let (_, tokens) = inline_content_for(&cell.children, &cell_style, env, measurer);
            let extras = cell_horizontal_extras(&cell_style, env);
            let max_content = tokens.iter().map(|token| token.width).sum::<f64>() + extras;
            let min_content = tokens
                .iter()
                .filter(|token| !token.space)
                .map(|token| token.width)
                .fold(0.0f64, f64::max)
                + extras;
            if widths.len() <= column {
                widths.resize(
                    column + 1,
                    TableColumnMeasure {
                        min_content: 0.0,
                        max_content: 0.0,
                    },
                );
            }
            widths[column].min_content = widths[column].min_content.max(min_content.max(1.0));
            widths[column].max_content = widths[column].max_content.max(max_content.max(1.0));
            column += 1;
        }
    }
    widths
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
        inline_tokens: Vec<InlineToken>,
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
            inline_tokens,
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
        inline_tokens: Vec<InlineToken>,
        inline_align: Option<String>,
        parent: Option<NodeId>,
        measure_insets: Size<f64>,
    ) -> NodeId {
        let mut taffy_style = taffy_style(style, self.env, tag.as_deref().unwrap_or("span"), true);
        if let Some((natural_width, natural_height)) = intrinsic
            && natural_width > 0.0
            && natural_height > 0.0
        {
            taffy_style.aspect_ratio = Some((natural_width / natural_height) as f32);
        }
        let display = keyword(&style.values, sm::StyleProperty::Display)
            .unwrap_or_else(|| default_display(tag.as_deref().unwrap_or("div")));
        let no_wrap = matches!(display, "inline-flex");
        let preserve_boundary_space = self.child_item_context.last().copied().unwrap_or(false)
            && matches!(display, "inline" | "inline-block" | "inline-flex");
        let text =
            collapse_leaf_white_space(&text, &text_style.white_space, preserve_boundary_space);
        if display == "block"
            && !self.child_item_context.last().copied().unwrap_or(false)
            && !style.values.contains_key(&sm::StyleProperty::Width)
        {
            taffy_style.size.width = Dimension::percent(1.0);
        }
        let context = LeafContext {
            text,
            style: text_style,
            intrinsic,
            no_wrap,
            measure_insets,
            inline_tokens: inline_tokens.clone(),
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
            inline_tokens,
            inline_align,
            translate_x: translation_lengths(style).0,
            translate_y: translation_lengths(style).1,
            order: number(&style.values, sm::StyleProperty::Order)
                .unwrap_or(0.0)
                .round() as i64,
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
        let mut style = compute_style(&element.style, inherited, self.env);
        if element.tag == "option" {
            return Vec::new();
        }
        if element.tag == "tr"
            && let Some(table_context) = &self.table_columns
        {
            let columns = table_context.columns.clone();
            style.values.insert(
                sm::StyleProperty::Display,
                sm::StyleValue::Keyword {
                    value: "grid".to_owned(),
                },
            );
            style.values.insert(
                sm::StyleProperty::GridTemplateColumns,
                sm::StyleValue::Tracks {
                    tracks: columns
                        .iter()
                        .map(|column| {
                            sm::GridTrack::MinMax(sm::MinMaxTrack {
                                min: Box::new(sm::GridTrack::Length(sm::Length {
                                    value: column.min_content,
                                    unit: sm::LengthUnit::Px,
                                })),
                                max: Box::new(sm::GridTrack::Fraction(sm::FractionTrack {
                                    fr: column.max_content,
                                })),
                            })
                        })
                        .collect(),
                },
            );
        }
        if matches!(element.tag.as_str(), "td" | "th")
            && let Some(column) = self.table_row_column
        {
            self.table_row_column = Some(column + 1);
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
        if all_text || no_children || inline_group {
            let text = subtree_text(&element.children);
            let text_style = text_style(&style, self.env);
            let (items, inline_tokens) = if inline_group && !all_text {
                inline_content_for(&element.children, &style, self.env, self.measurer)
            } else {
                (Vec::new(), Vec::new())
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
                inline_tokens,
                align,
                parent,
            )];
        }
        let previous_table = if element.tag == "table" {
            let columns = measure_table_columns(element, &style, self.env, self.measurer);
            let grid_minimum: f64 = columns.iter().map(|column| column.min_content).sum();
            if grid_minimum > 0.0 {
                style.values.insert(
                    sm::StyleProperty::MinWidth,
                    sm::StyleValue::Length {
                        value: grid_minimum,
                        unit: sm::LengthUnit::Px,
                    },
                );
            }
            Some(self.table_columns.replace(TableBuildContext {
                columns,
                rows: Vec::new(),
            }))
        } else {
            None
        };
        let previous_row_column = if element.tag == "tr" {
            Some(self.table_row_column.replace(0))
        } else {
            None
        };
        let mut children = Vec::new();
        let mut taffy_style = taffy_style(&style, self.env, &element.tag, false);
        if element.tag == "svg"
            && let Some((natural_width, natural_height)) = intrinsic
            && natural_width > 0.0
            && natural_height > 0.0
        {
            taffy_style.aspect_ratio = Some((natural_width / natural_height) as f32);
            if taffy_style.size.width == Dimension::auto()
                && taffy_style.size.height == Dimension::auto()
            {
                taffy_style.size.width = Dimension::length(natural_width as f32);
                taffy_style.size.height = Dimension::length(natural_height as f32);
            }
        }
        let child_parent_placeholder = None;
        self.child_item_context
            .push(matches!(taffy_style.display, Display::Flex | Display::Grid));
        for child in &element.children {
            children.extend(self.build_node(child, &style, child_parent_placeholder));
        }
        self.child_item_context.pop();
        if let Some(previous) = previous_row_column {
            self.table_row_column = previous;
        }
        let mut ordered_children = children.clone();
        ordered_children.sort_by_key(|child| {
            self.records
                .iter()
                .find(|record| record.taffy == *child)
                .map(|record| record.order)
                .unwrap_or(0)
        });
        let node = self
            .tree
            .new_with_children(taffy_style, &ordered_children)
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
            inline_tokens: Vec::new(),
            inline_align: None,
            translate_x: translation_lengths(&style).0,
            translate_y: translation_lengths(&style).1,
            order: number(&style.values, sm::StyleProperty::Order)
                .unwrap_or(0.0)
                .round() as i64,
        });
        if element.tag == "tr"
            && let Some(table_context) = self.table_columns.as_mut()
        {
            table_context.rows.push(node);
        }
        if element.tag == "table"
            && let Some(context) = self.table_columns.take()
        {
            self.tables.push(TableLayoutPlan {
                table: node,
                rows: context.rows,
                columns: context.columns,
            });
        }
        if let Some(previous) = previous_table {
            self.table_columns = previous;
        }
        vec![node]
    }
}

fn measure_inline_tokens(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    min_content: bool,
    no_wrap: bool,
    fallback_line_height: f64,
) -> (f64, f64) {
    if tokens.is_empty() {
        return (0.0, 0.0);
    }
    let max_content_width = tokens.iter().map(|token| token.width).sum::<f64>();
    if no_wrap {
        let line_height = tokens
            .iter()
            .map(|token| token.line_height)
            .fold(fallback_line_height, f64::max);
        return (max_content_width, line_height);
    }
    if min_content {
        let width = tokens
            .iter()
            .filter(|token| !token.space)
            .map(|token| token.width)
            .fold(0.0f64, f64::max);
        return measure_inline_tokens(tokens, Some(width), false, false, fallback_line_height);
    }
    let Some(limit) = width_limit else {
        let line_height = tokens
            .iter()
            .map(|token| token.line_height)
            .fold(fallback_line_height, f64::max);
        return (max_content_width, line_height);
    };
    if !limit.is_finite() {
        let line_height = tokens
            .iter()
            .map(|token| token.line_height)
            .fold(fallback_line_height, f64::max);
        return (max_content_width, line_height);
    }

    let mut lines = 0usize;
    let mut max_width = 0.0f64;
    let mut total_height = 0.0f64;
    let mut line_width = 0.0f64;
    let mut line_height = fallback_line_height;
    let mut pending_space = 0.0f64;
    let mut has_content = false;
    let finish_line = |lines: &mut usize,
                       max_width: &mut f64,
                       total_height: &mut f64,
                       line_width: &mut f64,
                       line_height: &mut f64,
                       has_content: &mut bool| {
        if *has_content {
            *lines += 1;
            *max_width = max_width.max(*line_width);
            *total_height += *line_height;
            *line_width = 0.0;
            *line_height = fallback_line_height;
            *has_content = false;
        }
    };
    for token in tokens {
        if token.hard_break {
            finish_line(
                &mut lines,
                &mut max_width,
                &mut total_height,
                &mut line_width,
                &mut line_height,
                &mut has_content,
            );
            pending_space = 0.0;
            continue;
        }
        if token.space {
            if has_content {
                pending_space += token.width;
            }
            continue;
        }
        let mut space_before = if has_content { pending_space } else { 0.0 };
        if has_content && line_width + space_before + token.width > limit + 0.01 {
            finish_line(
                &mut lines,
                &mut max_width,
                &mut total_height,
                &mut line_width,
                &mut line_height,
                &mut has_content,
            );
            space_before = 0.0;
        }
        line_width += space_before + token.width;
        line_height = line_height.max(token.line_height);
        pending_space = 0.0;
        has_content = true;
    }
    finish_line(
        &mut lines,
        &mut max_width,
        &mut total_height,
        &mut line_width,
        &mut line_height,
        &mut has_content,
    );
    (max_width, total_height)
}

fn inline_item_bounds(
    tokens: &[InlineToken],
    item_count: usize,
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
) -> Vec<Option<(f64, f64, f64, f64)>> {
    #[derive(Clone, Copy)]
    struct Entry {
        token: Option<usize>,
        width: f64,
    }
    struct Line {
        entries: Vec<Entry>,
        width: f64,
        line_height: f64,
    }

    let width_limit = width.max(0.0);
    let mut lines: Vec<Line> = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();
    let mut line_width = 0.0;
    let mut line_height = container_line_height;
    let mut pending_space = 0.0;
    let mut pending_space_token = None::<usize>;
    for (index, token) in tokens.iter().enumerate() {
        if token.hard_break {
            if !entries.is_empty() {
                lines.push(Line {
                    entries: std::mem::take(&mut entries),
                    width: line_width,
                    line_height,
                });
            }
            line_width = 0.0;
            line_height = container_line_height;
            pending_space = 0.0;
            pending_space_token = None;
            continue;
        }
        if token.space {
            if !entries.is_empty() {
                if pending_space == 0.0 {
                    pending_space_token = Some(index);
                }
                pending_space += token.width;
            }
            continue;
        }
        let mut space_before = if entries.is_empty() {
            0.0
        } else {
            pending_space
        };
        if !entries.is_empty()
            && width_limit > 0.0
            && line_width + space_before + token.width > width_limit + 0.01
        {
            lines.push(Line {
                entries: std::mem::take(&mut entries),
                width: line_width,
                line_height,
            });
            line_width = 0.0;
            line_height = container_line_height;
            pending_space = 0.0;
            pending_space_token = None;
            space_before = 0.0;
        }
        if space_before > 0.0 {
            let attributed_space = pending_space_token.filter(|token_index| {
                tokens[*token_index]
                    .segments
                    .iter()
                    .any(|segment| segment.item.is_some())
            });
            entries.push(Entry {
                token: attributed_space,
                width: space_before,
            });
            line_width += space_before;
            pending_space = 0.0;
            pending_space_token = None;
        }
        entries.push(Entry {
            token: Some(index),
            width: token.width,
        });
        line_width += token.width;
        line_height = line_height.max(token.line_height);
    }
    if !entries.is_empty() {
        lines.push(Line {
            entries,
            width: line_width,
            line_height,
        });
    }

    let mut bounds = vec![None::<(f64, f64, f64, f64)>; item_count];
    let mut line_y = 0.0;
    for line in &lines {
        let mut cursor = match align {
            Some("center") => (width_limit - line.width) / 2.0,
            Some("right") | Some("end") => width_limit - line.width,
            _ => 0.0,
        }
        .max(0.0);
        for entry in &line.entries {
            if let Some(token_index) = entry.token {
                let token = &tokens[token_index];
                let mut segment_x = cursor;
                for segment in &token.segments {
                    if let Some(item) = segment.item {
                        let segment_y = line_y + (line.line_height - segment.height).max(0.0) / 2.0;
                        let right = segment_x + segment.width;
                        let bottom = segment_y + segment.height;
                        bounds[item] = Some(match bounds[item] {
                            Some((x, y, old_right, old_bottom)) => (
                                x.min(segment_x),
                                y.min(segment_y),
                                old_right.max(right),
                                old_bottom.max(bottom),
                            ),
                            None => (segment_x, segment_y, right, bottom),
                        });
                    }
                    segment_x += segment.width;
                }
            }
            cursor += entry.width;
        }
        line_y += line.line_height;
    }
    bounds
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
        let content_x = x + f64::from(layout.border.left) + f64::from(layout.padding.left);
        let content_y = y + f64::from(layout.border.top) + f64::from(layout.padding.top);
        let content_width = (out.width
            - f64::from(layout.border.left)
            - f64::from(layout.border.right)
            - f64::from(layout.padding.left)
            - f64::from(layout.padding.right))
        .max(0.0);
        let container_line_height = record
            .inline_tokens
            .iter()
            .map(|token| token.line_height)
            .fold(0.0f64, f64::max);
        let bounds = inline_item_bounds(
            &record.inline_tokens,
            record.inline_items.len(),
            content_width,
            container_line_height,
            record.inline_align.as_deref(),
        );
        for (index, item) in record.inline_items.iter().enumerate() {
            if let Some((left, top, right, bottom)) = bounds.get(index).copied().flatten() {
                out.children.push(BoxNode {
                    id: item.id.clone(),
                    kind: "element".to_owned(),
                    tag: item.tag.clone(),
                    x: content_x + left,
                    y: content_y + top,
                    width: right - left,
                    height: bottom - top,
                    unresolved: item.unresolved.clone(),
                    children: Vec::new(),
                });
            }
        }
    }
    out
}

fn automatic_table_column_widths(
    columns: &[TableColumnMeasure],
    assignable_width: f64,
) -> Vec<f64> {
    let minimum_sum: f64 = columns.iter().map(|column| column.min_content).sum();
    let maximum_sum: f64 = columns.iter().map(|column| column.max_content).sum();
    if assignable_width <= minimum_sum || maximum_sum <= minimum_sum {
        return columns.iter().map(|column| column.min_content).collect();
    }
    if assignable_width < maximum_sum {
        let interpolate = (assignable_width - minimum_sum) / (maximum_sum - minimum_sum);
        return columns
            .iter()
            .map(|column| {
                column.min_content + (column.max_content - column.min_content) * interpolate
            })
            .collect();
    }
    let excess = assignable_width - maximum_sum;
    columns
        .iter()
        .map(|column| column.max_content + excess * column.max_content / maximum_sum.max(1.0))
        .collect()
}

fn apply_automatic_table_widths(
    tree: &mut TaffyTree<LeafContext>,
    plans: &[TableLayoutPlan],
) -> Result<(), LayoutError> {
    for plan in plans {
        let table_layout = tree
            .layout(plan.table)
            .map_err(|error| LayoutError(error.to_string()))?;
        let assignable_width = (f64::from(table_layout.size.width)
            - f64::from(table_layout.border.left)
            - f64::from(table_layout.border.right)
            - f64::from(table_layout.padding.left)
            - f64::from(table_layout.padding.right))
        .max(0.0);
        let widths = automatic_table_column_widths(&plan.columns, assignable_width);
        for row in &plan.rows {
            let mut style = tree
                .style(*row)
                .cloned()
                .map_err(|error| LayoutError(error.to_string()))?;
            style.grid_template_columns = widths
                .iter()
                .map(|width| {
                    taffy::GridTemplateComponent::Single(taffy::style_helpers::length(*width))
                })
                .collect();
            tree.set_style(*row, style)
                .map_err(|error| LayoutError(error.to_string()))?;
        }
    }
    Ok(())
}

fn compute_tree_layout(
    tree: &mut TaffyTree<LeafContext>,
    root: NodeId,
    available: Size<AvailableSpace>,
    measurer: &mut dyn TextMeasurer,
) -> Result<(), LayoutError> {
    tree.compute_layout_with_measure(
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
                    let min_content = !context.no_wrap
                        && matches!(available_space.width, AvailableSpace::MinContent);
                    let width_limit = if context.no_wrap {
                        None
                    } else if min_content {
                        Some(0.0)
                    } else {
                        known_dimensions
                            .width
                            .or_else(|| available_space.width.into_option())
                            .map(f64::from)
                    };
                    let width_limit =
                        width_limit.map(|width| (width - context.measure_insets.width).max(0.0));
                    let fallback_line_height = effective_line_height(&context.style);
                    let mut measured = if context.inline_tokens.is_empty() {
                        measurer.measure(&context.text, &context.style, width_limit)
                    } else {
                        let (width, height) = measure_inline_tokens(
                            &context.inline_tokens,
                            width_limit,
                            min_content,
                            context.no_wrap,
                            fallback_line_height,
                        );
                        TextMeasure {
                            width,
                            height,
                            ascent: fallback_line_height * 0.8,
                        }
                    };
                    if min_content && measured.width > 0.0 {
                        measured =
                            measurer.measure(&context.text, &context.style, Some(measured.width));
                    }
                    Size {
                        width: known_dimensions
                            .width
                            .unwrap_or((measured.width + context.measure_insets.width) as f32),
                        height: known_dimensions
                            .height
                            .unwrap_or((measured.height + context.measure_insets.height) as f32),
                    }
                },
            )
        },
    )
    .map_err(|error| LayoutError(error.to_string()))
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
        table_columns: None,
        tables: Vec::new(),
        table_row_column: None,
        child_item_context: Vec::new(),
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
    compute_tree_layout(&mut builder.tree, root, available, builder.measurer)?;
    if !builder.tables.is_empty() {
        let plans = builder.tables.clone();
        apply_automatic_table_widths(&mut builder.tree, &plans)?;
        compute_tree_layout(&mut builder.tree, root, available, builder.measurer)?;
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::DeterministicTextMeasurer;

    fn token(item: Option<usize>, width: f64, space: bool) -> InlineToken {
        InlineToken {
            segments: vec![InlineSegment {
                item,
                width,
                height: 10.0,
            }],
            width,
            line_height: 12.0,
            space,
            hard_break: false,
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

    fn element(id: &str, tag: &str, children: Vec<sm::Node>) -> sm::Element {
        sm::Element {
            prop_sources: Vec::new(),
            id: id.to_owned(),
            tag: tag.to_owned(),
            role: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            children,
            location: location(),
        }
    }

    fn text(id: &str, value: &str) -> sm::Node {
        sm::Node::Text(sm::Text {
            id: id.to_owned(),
            parts: vec![sm::Expr::Literal {
                value: serde_json::Value::String(value.to_owned()),
            }],
            location: location(),
        })
    }

    #[test]
    fn normal_white_space_collapses_markup_formatting() {
        assert_eq!(
            collapse_white_space("\n            2D Screen Map\n          ", "normal"),
            "2D Screen Map"
        );
        assert_eq!(collapse_white_space("a  b\n c", "normal"), "a b c");
        assert_eq!(collapse_white_space("a  b\n c", "pre"), "a  b\n c");
    }

    #[test]
    fn inline_space_inside_an_inline_element_contributes_to_its_bounds() {
        let tokens = vec![
            token(Some(1), 10.0, false),
            token(Some(0), 4.0, true),
            token(Some(0), 5.0, false),
            token(Some(0), 4.0, true),
            token(Some(2), 10.0, false),
        ];
        let bounds = inline_item_bounds(&tokens, 3, 200.0, 12.0, None);
        let (x, _, right, _) = bounds[0].expect("separator bounds");
        assert_eq!(right - x, 13.0);
    }

    #[test]
    fn inline_leaf_measurement_preserves_boundary_spaces() {
        assert_eq!(collapse_leaf_white_space(" · ", "normal", true), " · ");
        assert_eq!(
            collapse_leaf_white_space("  a  b  ", "normal", true),
            " a b "
        );
        assert_eq!(collapse_leaf_white_space(" · ", "normal", false), "·");
        assert_eq!(collapse_leaf_white_space("\n  a  \n", "normal", true), "a");
    }

    #[test]
    fn mixed_inline_tokens_wrap_at_soft_spaces() {
        let tokens = vec![
            token(None, 30.0, false),
            token(None, 5.0, true),
            token(Some(0), 30.0, false),
        ];
        let (width, height) = measure_inline_tokens(&tokens, Some(35.0), false, false, 12.0);
        assert_eq!(width, 30.0);
        assert_eq!(height, 24.0);
    }

    #[test]
    fn button_content_is_not_treated_as_intrinsically_replaced() {
        let button = element("button", "button", vec![text("text", "Open")]);
        assert_eq!(replaced_intrinsic(&button), None);
    }

    struct NormalMetricsMeasurer;

    impl TextMeasurer for NormalMetricsMeasurer {
        fn measure(
            &mut self,
            text: &str,
            style: &TextStyle,
            _available_width: Option<f64>,
        ) -> TextMeasure {
            TextMeasure {
                width: text.chars().count() as f64 * style.font.size * 0.5,
                height: 17.0,
                ascent: 13.0,
            }
        }
    }

    #[test]
    fn inline_normal_line_height_comes_from_the_measurer() {
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            unresolved: Vec::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            dark: false,
        };
        let mut measurer = NormalMetricsMeasurer;
        let (_, tokens) =
            inline_content_for(&[text("t1", "normal")], &inherited, env, &mut measurer);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].line_height, 17.0);
        assert_eq!(tokens[0].segments[0].height, 17.0);
    }

    #[test]
    fn hyphenated_words_expose_soft_wrap_opportunities() {
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            unresolved: Vec::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            dark: false,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) =
            inline_content_for(&[text("t1", "dui-core")], &inherited, env, &mut measurer);
        assert!(items.is_empty());
        assert_eq!(tokens.len(), 2);
        assert!(!tokens[0].space);
        assert!(!tokens[1].space);
        assert!(tokens[0].width < tokens[0].width + tokens[1].width);
    }

    #[test]
    fn atomic_inline_blocks_keep_spaces_together_and_include_box_extras() {
        fn declaration(property: sm::StyleProperty, value: sm::StyleValue) -> sm::StyleDeclaration {
            sm::StyleDeclaration {
                property,
                value,
                when: None,
                provenance: None,
                cascade: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Inline,
                    text: String::new(),
                    location: location(),
                },
            }
        }
        fn length(value: f64) -> sm::StyleValue {
            sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            }
        }

        let mut span = element("badge", "span", vec![text("badge-text", "None (0)")]);
        span.style = vec![
            declaration(
                sm::StyleProperty::Display,
                sm::StyleValue::Keyword {
                    value: "inline-block".to_owned(),
                },
            ),
            declaration(sm::StyleProperty::PaddingStart, length(8.0)),
            declaration(sm::StyleProperty::PaddingEnd, length(8.0)),
            declaration(sm::StyleProperty::PaddingTop, length(2.0)),
            declaration(sm::StyleProperty::PaddingBottom, length(2.0)),
            declaration(sm::StyleProperty::BorderLeftWidth, length(1.0)),
            declaration(sm::StyleProperty::BorderRightWidth, length(1.0)),
            declaration(sm::StyleProperty::BorderTopWidth, length(1.0)),
            declaration(sm::StyleProperty::BorderBottomWidth, length(1.0)),
        ];
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            unresolved: Vec::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            dark: false,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let (items, tokens) =
            inline_content_for(&[sm::Node::Element(span)], &inherited, env, &mut measurer);
        assert_eq!(items.len(), 1);
        assert!(items[0].atomic);
        assert_eq!(tokens.len(), 1);
        assert_eq!(
            tokens[0].segments.first().map(|segment| segment.width),
            Some(9.0)
        );
        assert_eq!(
            tokens[0].segments.last().map(|segment| segment.width),
            Some(9.0)
        );
        assert!((tokens[0].line_height - 25.2).abs() < 0.001);
    }

    #[test]
    fn table_columns_track_min_and_max_content_widths() {
        let wide = "aaaaaaaaaa bb";
        let narrow = "cc";
        let table = element(
            "table",
            "table",
            vec![sm::Node::Element(element(
                "tbody",
                "tbody",
                vec![
                    sm::Node::Element(element(
                        "row1",
                        "tr",
                        vec![
                            sm::Node::Element(element("c1", "td", vec![text("t1", wide)])),
                            sm::Node::Element(element("c2", "td", vec![text("t2", narrow)])),
                        ],
                    )),
                    sm::Node::Element(element(
                        "row2",
                        "tr",
                        vec![
                            sm::Node::Element(element("c3", "td", vec![text("t3", narrow)])),
                            sm::Node::Element(element("c4", "td", vec![text("t4", wide)])),
                        ],
                    )),
                ],
            ))],
        );
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            unresolved: Vec::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            dark: false,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let columns = measure_table_columns(&table, &inherited, env, &mut measurer);
        assert_eq!(columns.len(), 2);
        assert!(columns[0].min_content < columns[0].max_content);
        assert!(columns[1].min_content < columns[1].max_content);
        assert_eq!(columns[0].max_content, columns[1].max_content);
    }

    #[test]
    fn svg_graphics_elements_are_not_inline_text_items() {
        let circle = sm::Node::Element(element("c", "circle", Vec::new()));
        let inherited = ComputedStyle {
            values: BTreeMap::new(),
            unresolved: Vec::new(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            dark: false,
        };
        assert!(!inline_level(&circle, &inherited, env));
    }

    #[test]
    fn automatic_table_width_interpolates_between_min_and_max_content() {
        let columns = vec![
            TableColumnMeasure {
                min_content: 50.0,
                max_content: 100.0,
            },
            TableColumnMeasure {
                min_content: 100.0,
                max_content: 300.0,
            },
        ];
        let widths = automatic_table_column_widths(&columns, 250.0);
        assert_eq!(widths, vec![70.0, 180.0]);
    }

    #[test]
    fn hard_break_tokens_start_new_inline_lines() {
        let mut newline = token(None, 0.0, true);
        newline.hard_break = true;
        let tokens = vec![
            token(Some(0), 10.0, false),
            newline,
            token(Some(1), 10.0, false),
        ];
        let bounds = inline_item_bounds(&tokens, 2, 200.0, 12.0, None);
        let first_y = bounds[0].expect("first").1;
        let second_y = bounds[1].expect("second").1;
        assert_eq!(second_y - first_y, 12.0);
    }

    #[test]
    fn grid_minmax_tracks_preserve_minimum_and_fraction() {
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            dark: false,
        };
        let track = sm::GridTrack::MinMax(sm::MinMaxTrack {
            min: Box::new(sm::GridTrack::Length(sm::Length {
                value: 120.0,
                unit: sm::LengthUnit::Px,
            })),
            max: Box::new(sm::GridTrack::Fraction(sm::FractionTrack { fr: 2.0 })),
        });
        let converted = grid_track(&track, env, 16.0).expect("grid track");
        assert_eq!(
            converted,
            minmax(
                MinTrackSizingFunction::length(120.0),
                MaxTrackSizingFunction::fr(2.0),
            )
        );
    }
}
