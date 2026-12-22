#![cfg_attr(test, recursion_limit = "256")]
//! Schema-v1 expanded-model rendering for the GPUI fixture harness.
//!
//! The renderer consumes the artifact produced by `dui expand`: instances, branches,
//! lists, outlets and invocations have already been rewritten. A renderer never sees a
//! refinement envelope here, and every unresolved or unsupported paint feature is either
//! explicit in `RenderReport` or visible as an out-of-flow marker.

use gpui::prelude::*;
use gpui::{
    AbsoluteLength, AlignContent, AlignItems, AlignSelf, App, BorderStyle, Bounds, DefiniteLength,
    Display, Element, ElementId, FlexDirection, Font, FontFallbacks, FontStyle, FontWeight,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, JustifyContent, LayoutId, Length,
    Overflow, Pixels, Point, Position, SharedString, Size, StatefulInteractiveElement,
    StrikethroughStyle, StyleRefinement, StyledText, TextAlign, TextLayout, TextRun,
    UnderlineStyle, Window, WrappedLine, div, fill, outline, point, px, relative, rgba, size,
};
use serde::Serialize;
use serde_json::{Value, json};
use shared::paint_units::ElementUnits;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

mod blend;
mod color_filter;
mod decoration;
mod effect_group;
mod effect_limits;
mod effects;
mod emphasis;
mod fill_layers;
mod glyph_outline;
mod glyph_paint;
pub mod glyph_smoothing;
mod gradient;
mod group_opacity;
mod hyphenation;
mod inline_svg;
mod nearest;
mod paint_order;
mod placement_limits;
mod placement_visibility;
mod raster;
mod settled;
mod shared;
mod skip_ink;
mod symbol;
mod text_limits;
mod text_shadow;
mod top_layer;
pub use raster::EffectFailureHandler;
mod transform;
mod vector_image;
mod vertical_text;
mod viewer_scroll;
mod warp_raster;
pub use text_shadow::ShadowFailureHandler;

/// Register the rasterizer from the same platform that creates the window.
pub fn run_application(start: impl FnOnce(&mut App) + 'static) {
    #[cfg(not(target_family = "wasm"))]
    let platform = gpui_platform::current_platform(false);
    // As in single_threaded_web, disable the background web worker pool.
    #[cfg(target_family = "wasm")]
    let platform: Rc<dyn gpui::Platform> = Rc::new(gpui_platform_web::WebPlatform::new(false));
    let fonts = platform.text_system();
    gpui::Application::with_platform(platform).run(move |cx| {
        register_text_system(cx, fonts);
        start(cx);
    });
}

/// Hand over the platform text system that shapes the text of the app's windows. Line gaps,
/// ink skipping, shadows and strokes read the fonts from it, so an app that is not started
/// with [`run_application`] calls this before it lays out or paints a model.
pub fn register_text_system(cx: &mut App, fonts: std::sync::Arc<dyn gpui::PlatformTextSystem>) {
    text_shadow::install(cx, fonts);
}

pub mod viewer;
pub use shared::{
    GlyphCoverage, SharedLayout, SharedPaintContext, flatten_boxes, flatten_layout_evidence,
    layout_shared, render_shared_tree, report_layout, shared_component_paint_context,
    shared_paint_context,
};

#[derive(Clone, Debug)]
pub struct RenderEnv {
    pub width: f32,
    pub height: f32,
    pub font_scale: f32,
    pub root_font_size: f32,
    pub color_scheme: String,
    pub color_scheme_unproven: bool,
    pub unresolved_labels: bool,
    pub asset_dir: Option<PathBuf>,
}

impl Default for RenderEnv {
    fn default() -> Self {
        Self {
            width: 390.0,
            height: 844.0,
            font_scale: 1.0,
            root_font_size: 16.0,
            color_scheme: "light".to_owned(),
            color_scheme_unproven: false,
            unresolved_labels: true,
            asset_dir: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderIssue {
    pub property: String,
    pub text: String,
    pub reason: String,
    #[serde(rename = "unrenderable")]
    pub unrenderable: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderReport {
    pub unresolved: Vec<RenderIssue>,
    pub unrenderable: Vec<RenderIssue>,
}

impl RenderReport {
    fn push(&mut self, issue: RenderIssue) {
        if issue.unrenderable {
            self.unrenderable.push(issue);
        } else {
            self.unresolved.push(issue);
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutBox {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default)]
pub struct BoundsRecorder {
    boxes: Rc<RefCell<BTreeMap<String, LayoutBox>>>,
    out: Option<PathBuf>,
}

impl BoundsRecorder {
    pub fn writing_to(out: PathBuf) -> Self {
        Self {
            boxes: Rc::new(RefCell::new(BTreeMap::new())),
            out: Some(out),
        }
    }

    fn record(&self, id: &str, bounds: Bounds<Pixels>) {
        let layout_box = LayoutBox {
            id: id.to_owned(),
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
        };
        self.boxes.borrow_mut().insert(id.to_owned(), layout_box);
        if let Some(out) = &self.out {
            let boxes = self.boxes.borrow();
            if let Ok(json) = serde_json::to_string_pretty(&boxes.values().collect::<Vec<_>>()) {
                if let Some(parent) = out.parent()
                    && !parent.as_os_str().is_empty()
                {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(out, format!("{json}\n"));
            }
        }
    }

    pub fn boxes(&self) -> Vec<LayoutBox> {
        self.boxes.borrow().values().cloned().collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
enum RValue {
    Length(LengthValue),
    Number(f64),
    Color(u32),
    Keyword(String),
    Tracks(Value),
    Transforms(Value),
    FillLayers(Value),
    NineSlice(Value),
    TextShadows(Arc<[text_shadow::Layer]>),
    Position(Value),
    /// An image value that `dui-layout` places, as a list marker image is.
    Image(Value),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LengthValue {
    Px(f32),
    Fraction(f32),
}

#[derive(Clone, Debug, Default)]
struct ComputedStyle {
    values: BTreeMap<String, RValue>,
    issues: Vec<RenderIssue>,
    declared: BTreeSet<String>,
}

fn property_name(value: &Value) -> String {
    value
        .get("property")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn issue(property: &str, text: &str, reason: impl Into<String>, unrenderable: bool) -> RenderIssue {
    RenderIssue {
        property: property.to_owned(),
        text: text.to_owned(),
        reason: reason.into(),
        unrenderable,
    }
}

fn parse_color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    match hex.len() {
        6 => u32::from_str_radix(hex, 16)
            .ok()
            .map(|rgb| (rgb << 8) | 0xff),
        8 => u32::from_str_radix(hex, 16).ok(),
        _ => None,
    }
}

fn hsla(color: u32) -> Hsla {
    // Inside a filtered subtree every colour goes through the filter; see `color_filter`.
    rgba(color_filter::apply_u32(color)).into()
}

fn eval_expr(expr: &Value) -> Option<Value> {
    match expr.get("kind").and_then(Value::as_str)? {
        "literal" => expr.get("value").cloned(),
        "undefined" => None,
        "array" => Some(Value::Array(
            expr.get("items")?
                .as_array()?
                .iter()
                .map(eval_expr)
                .collect::<Option<Vec<_>>>()?,
        )),
        "object" => {
            let mut out = serde_json::Map::new();
            for (key, value) in expr.get("properties")?.as_object()? {
                out.insert(key.clone(), eval_expr(value)?);
            }
            Some(Value::Object(out))
        }
        "unary" => {
            let value = eval_expr(expr.get("value")?)?;
            match expr.get("operator").and_then(Value::as_str)? {
                "!" => Some(Value::Bool(!truthy(&value))),
                "-" => value.as_f64().map(|n| Value::from(-n)),
                "+" => value.as_f64().map(Value::from),
                _ => None,
            }
        }
        "binary" => {
            let left = eval_expr(expr.get("left")?)?;
            let right = eval_expr(expr.get("right")?)?;
            let op = expr.get("operator").and_then(Value::as_str)?;
            match op {
                "===" => Some(Value::Bool(left == right)),
                "!==" => Some(Value::Bool(left != right)),
                "<" => Some(Value::Bool(left.as_f64()? < right.as_f64()?)),
                "<=" => Some(Value::Bool(left.as_f64()? <= right.as_f64()?)),
                ">" => Some(Value::Bool(left.as_f64()? > right.as_f64()?)),
                ">=" => Some(Value::Bool(left.as_f64()? >= right.as_f64()?)),
                "&&" => Some(if truthy(&left) { right } else { left }),
                "||" => Some(if truthy(&left) { left } else { right }),
                "??" => Some(if left.is_null() { right } else { left }),
                "+" if left.is_string() || right.is_string() => Some(Value::String(format!(
                    "{}{}",
                    left.as_str().unwrap_or_default(),
                    right.as_str().unwrap_or_default()
                ))),
                "+" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l + r))),
                "-" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l - r))),
                "*" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l * r))),
                "/" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l / r))),
                "%" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l % r))),
                _ => None,
            }
        }
        "conditional" => {
            let condition = eval_expr(expr.get("condition")?)?;
            if truthy(&condition) {
                eval_expr(expr.get("consequent")?)
            } else {
                eval_expr(expr.get("alternate")?)
            }
        }
        _ => None,
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn length_px(
    length: &Value,
    env: &RenderEnv,
    font_size: f32,
    _percent_base: f32,
) -> Option<LengthValue> {
    let number = length.get("value").and_then(Value::as_f64)? as f32;
    match length.get("unit").and_then(Value::as_str)? {
        "px" | "dp" => Some(LengthValue::Px(number)),
        "pt" => Some(LengthValue::Px(number * 96.0 / 72.0)),
        "rem" => Some(LengthValue::Px(number * env.root_font_size)),
        "em" => Some(LengthValue::Px(number * font_size)),
        "sp" => Some(LengthValue::Px(number * env.font_scale)),
        "percent" => Some(LengthValue::Fraction(number / 100.0)),
        "vw" | "svw" | "lvw" | "dvw" => Some(LengthValue::Px(number * env.width / 100.0)),
        "vh" | "svh" | "lvh" | "dvh" => Some(LengthValue::Px(number * env.height / 100.0)),
        "vmin" => Some(LengthValue::Px(number * env.width.min(env.height) / 100.0)),
        "vmax" => Some(LengthValue::Px(number * env.width.max(env.height) / 100.0)),
        _ => None,
    }
}

fn condition_applies(condition: Option<&Value>, env: &RenderEnv) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if let Some(min) = condition.get("minWidth") {
        let Some(LengthValue::Px(min)) = length_px(min, env, env.root_font_size, env.width) else {
            return false;
        };
        if env.width < min {
            return false;
        }
    }
    if let Some(max) = condition.get("maxWidth") {
        let Some(LengthValue::Px(max)) = length_px(max, env, env.root_font_size, env.width) else {
            return false;
        };
        if env.width > max {
            return false;
        }
    }
    if let Some(scheme) = condition.get("colorScheme").and_then(Value::as_str)
        && scheme != env.color_scheme
    {
        return false;
    }
    if condition.get("interaction").is_some() {
        return false;
    }
    if let Some(expr) = condition.get("expr") {
        let Some(value) = eval_expr(expr) else {
            return false;
        };
        if let Some(equals) = condition.get("equals") {
            return &value == equals;
        }
        return truthy(&value);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn resolve_style_value(
    value: &Value,
    property: &str,
    parent: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    font_size: f32,
    percent_base: f32,
    depth: usize,
) -> Result<RValue, RenderIssue> {
    let unresolved = |text: String, reason: String| issue(property, &text, reason, false);
    match value
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "unresolved" => Err(unresolved(
            value
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or(property)
                .to_owned(),
            value
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("unresolved")
                .to_owned(),
        )),
        "token" => {
            if depth > 8 {
                return Err(unresolved(
                    property.to_owned(),
                    "token recursion".to_owned(),
                ));
            }
            let token = value
                .get("token")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let resolved = value.get("resolved").cloned().or_else(|| {
                tokens
                    .get(token)
                    .and_then(|entry| entry.get("value").cloned())
            });
            let Some(resolved) = resolved else {
                return Err(unresolved(token.to_owned(), "missing token".to_owned()));
            };
            resolve_style_value(
                &resolved,
                property,
                parent,
                tokens,
                env,
                font_size,
                percent_base,
                depth + 1,
            )
        }
        "keyword" => {
            let keyword = value
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if keyword == "inherit" {
                return parent.get(property).cloned().ok_or_else(|| {
                    unresolved(property.to_owned(), "no inherited value".to_owned())
                });
            }
            Ok(RValue::Keyword(keyword))
        }
        "length" => length_px(value, env, font_size, percent_base)
            .map(RValue::Length)
            .ok_or_else(|| unresolved(property.to_owned(), "unsupported length unit".to_owned())),
        "clamp" => {
            let px = |key: &str| -> Option<f32> {
                match length_px(value.get(key)?, env, font_size, percent_base)? {
                    LengthValue::Px(px) => Some(px),
                    LengthValue::Fraction(fraction) => Some(fraction * percent_base),
                }
            };
            let (Some(min), Some(preferred), Some(max)) = (px("min"), px("preferred"), px("max"))
            else {
                return Err(unresolved(
                    property.to_owned(),
                    "unsupported clamp operand".to_owned(),
                ));
            };
            Ok(RValue::Length(LengthValue::Px(preferred.clamp(min, max))))
        }
        "number" => value
            .get("value")
            .and_then(Value::as_f64)
            .map(RValue::Number)
            .ok_or_else(|| unresolved(property.to_owned(), "invalid number".to_owned())),
        "color" => value
            .get("value")
            .and_then(Value::as_str)
            .and_then(parse_color)
            .map(RValue::Color)
            .ok_or_else(|| unresolved(property.to_owned(), "invalid color".to_owned())),
        "tracks" => Ok(RValue::Tracks(value.clone())),
        "transforms" => Ok(RValue::Transforms(value.clone())),
        // A motion path is a paint-transform input that layout turns into the box
        // matrix; it is kept as JSON like a transform list.
        // So is a clip shape, which the painter measures against the laid out box, and a
        // float shape, a layout input: dui-layout places the lines beside it.
        // The layout gives the font features to the text lines.
        "fontFeatures" => Ok(RValue::Transforms(value.clone())),
        "clipShape"
            if matches!(
                property,
                "offsetPath" | "clipShape" | "wrapShape" | "imageCrop" | "boxShape"
            ) =>
        {
            Ok(RValue::Transforms(value.clone()))
        }
        "fillLayers" => Ok(RValue::FillLayers(font_relative_px(value, font_size))),
        // A filter list is a structured value like fill layers; `effects` reads it.
        "filters" => Ok(RValue::FillLayers(font_relative_px(value, font_size))),
        "nineSlice" => Ok(RValue::NineSlice(font_relative_px(value, font_size))),
        // A content image's nine-part cut has the slice and repeat of a nine-slice value.
        "imageSlice" if property == "imageSlice" => Ok(RValue::NineSlice(value.clone())),
        // A reflection is a structured value like a filter list; `shared::group` reads it.
        "reflection" => Ok(RValue::FillLayers(font_relative_px(value, font_size))),
        "textShadows" if property == "textShadow" => {
            use serde::Deserialize;
            let layers = value
                .get("layers")
                .filter(|v| {
                    v.as_array().is_some_and(|layers| {
                        layers.len() <= dui_core::source_model::MAX_TEXT_SHADOWS
                    })
                })
                .and_then(|v| Vec::<dui_core::source_model::TextShadowLayer>::deserialize(v).ok())
                .ok_or_else(|| unresolved(property.into(), "invalid text shadow list".into()))?;
            let viewport = dui_layout::Size2 {
                width: env.width.into(),
                height: env.height.into(),
            };
            text_shadow::resolve(
                &layers,
                |length| {
                    dui_layout::paint_length_px(
                        length,
                        viewport,
                        env.root_font_size.into(),
                        env.font_scale.into(),
                        Some(font_size.into()),
                    )
                    .map(|px| px as f32)
                },
                parse_color,
            )
            .map(RValue::TextShadows)
            .ok_or_else(|| {
                unsupported(
                    property,
                    "text shadow requires finite lengths, a nonnegative blur and a known color",
                )
            })
        }
        "position" => Ok(RValue::Position(value.clone())),
        // A marker image is placed by `dui-layout` and drawn there. Other image values are
        // real paint requests too, unrenderable rather than an unrecognized value kind.
        "image" if property == "listStyleImage" => Ok(RValue::Image(value.clone())),
        "image" => Err(unsupported(
            property,
            "image values have no native GPUI paint API",
        )),
        other => Err(unresolved(
            property.to_owned(),
            format!("unsupported value kind {other}"),
        )),
    }
}

fn compute_style(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> ComputedStyle {
    compute_style_in(node, parent_values, tokens, env, ElementUnits::Unknown)
}

/// [`compute_style`] with the lengths layout resolved for the element.
fn compute_style_in(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    units: ElementUnits<'_>,
) -> ComputedStyle {
    let mut values = BTreeMap::new();
    for (property, value) in parent_values {
        if is_inherited(property) {
            values.insert(property.clone(), value.clone());
        }
    }
    let mut issues = Vec::new();
    let mut declared = BTreeSet::new();
    let parent_font_size = parent_values
        .get("fontSize")
        .and_then(|value| match value {
            RValue::Length(LengthValue::Px(px)) => Some(*px),
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        })
        .unwrap_or(env.root_font_size);
    let mut shadow = None;
    let declarations = || {
        node.get("style")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|declaration| condition_applies(declaration.get("when"), env))
            .map(|declaration| (property_name(declaration), declaration))
    };
    // An `em` counts from the element's own font size, wherever that is declared. Only
    // the font size itself counts from the parent's.
    let (sizes, others): (Vec<_>, Vec<_>) =
        declarations().partition(|(property, _)| property == "fontSize");
    let mut font_size = parent_font_size;
    for (index, (property, declaration)) in sizes.iter().chain(&others).enumerate() {
        if index == sizes.len() {
            font_size = values
                .get("fontSize")
                .and_then(px_length_value)
                .unwrap_or(parent_font_size);
        }
        // Resolve just the winning shadow.
        if property == "textShadow" {
            shadow = Some(*declaration);
            continue;
        }
        let value = declaration.get("value").unwrap_or(&Value::Null);
        let value = decoration::font_thickness(property, value).unwrap_or(value);
        match resolve_style_value(
            &units.settle(property, value, tokens),
            property,
            parent_values,
            tokens,
            env,
            font_size,
            env.width,
            0,
        ) {
            Ok(value) => {
                declared.insert(property.clone());
                values.insert(property.clone(), value);
            }
            Err(render_issue) => issues.push(render_issue),
        }
    }
    if let Some(shadow) = shadow {
        let value = shadow.get("value").unwrap_or(&Value::Null);
        match resolve_style_value(
            &units.settle("textShadow", value, tokens),
            "textShadow",
            parent_values,
            tokens,
            env,
            font_size,
            env.width,
            0,
        ) {
            Ok(value) => {
                declared.insert("textShadow".into());
                values.insert("textShadow".into(), value);
            }
            Err(render_issue) => {
                // A failed local shadow still overrides an inherited one.
                values.remove("textShadow");
                issues.push(render_issue);
            }
        }
    }
    for entry in node
        .get("unresolvedStyle")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        issues.push(issue(
            "unmappedStyle",
            entry
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("unmapped style"),
            entry
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("unresolved style"),
            false,
        ));
    }
    orient_paint_images(&mut values);
    ComputedStyle {
        values,
        issues,
        declared,
    }
}

const INHERITED_PROPERTIES: &[&str] = &[
    "borderCollapse",
    "color",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "letterSpacing",
    "wordSpacing",
    "textShadow",
    "lineHeight",
    "textAlign",
    "textTransform",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "textDecorationSkipInk",
    "whiteSpace",
    "writingDirection",
];

/// Whether a child without its own value uses its parent's.
fn is_inherited(property: &str) -> bool {
    INHERITED_PROPERTIES.contains(&property)
        || shared::vector_values::INHERITED.contains(&property)
        || simple_inherited(property)
}

fn simple_inherited(property: &str) -> bool {
    dui_core::source_model::SIMPLE_STYLES
        .iter()
        .any(|row| row.inherited && row.name == property)
}

fn document_inherited_values(
    model: &Value,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> BTreeMap<String, RValue> {
    let mut values = BTreeMap::new();
    if dark_page(model, env) {
        // CSS Color 4 §6.1: the initial color is `CanvasText`.
        values.insert("color".to_owned(), RValue::Color(DARK_CANVAS.1));
    }
    for section in ["root", "body"] {
        let parent_values = values.clone();
        let parent_font_size = parent_values
            .get("fontSize")
            .and_then(|value| match value {
                RValue::Length(LengthValue::Px(px)) => Some(*px),
                RValue::Length(_)
                | RValue::Number(_)
                | RValue::Color(_)
                | RValue::Keyword(_)
                | RValue::Tracks(_)
                | RValue::Transforms(_)
                | RValue::Position(_)
                | RValue::Image(_)
                | RValue::TextShadows(_)
                | RValue::FillLayers(_)
                | RValue::NineSlice(_) => None,
            })
            .unwrap_or(env.root_font_size);
        for declaration in model
            .get("documentStyle")
            .and_then(|style| style.get(section))
            .and_then(|section| section.get("style"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if !condition_applies(declaration.get("when"), env) {
                continue;
            }
            let property = property_name(declaration);
            if !is_inherited(&property) {
                continue;
            }
            if let Ok(value) = resolve_style_value(
                declaration.get("value").unwrap_or(&Value::Null),
                &property,
                &parent_values,
                tokens,
                env,
                parent_font_size,
                env.width,
                0,
            ) {
                values.insert(property, value);
            }
        }
    }
    values
}

/// Whether the UA sheet styles `node` as a link: `:any-link` matches only an anchor that
/// has an `href` (HTML §4.16.3), and the link role is drawn the same way.
pub(crate) fn is_link(node: &Value) -> bool {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    node.get("role").and_then(Value::as_str) == Some("link")
        || tag.eq_ignore_ascii_case("a")
            && node
                .get("props")
                .is_some_and(|props| props.get("href").is_some())
}

fn apply_ua_defaults(node: &Value, computed: &mut ComputedStyle) {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if matches!(tag, "button" | "input" | "select" | "textarea")
        && !computed.declared.contains("boxSizing")
    {
        // HTML form controls use border-box sizing in the browser UA stylesheet.
        computed.values.insert(
            "boxSizing".to_owned(),
            RValue::Keyword("border-box".to_owned()),
        );
    }
    if is_link(node) {
        if !computed.declared.contains("color") {
            // WHATWG HTML Rendering §15.3.4: `:link { color: LinkText; }`.
            // The web reference realizes the light-scheme Chromium system color as #0000ee.
            computed
                .values
                .insert("color".to_owned(), RValue::Color(0x0000eeff));
        }
        if !computed.declared.contains("textDecorationLine") {
            // WHATWG HTML Rendering §15.3.4: `:any-link { text-decoration: underline; }`.
            computed.values.insert(
                "textDecorationLine".to_owned(),
                RValue::Keyword("underline".to_owned()),
            );
        }
    }
}

fn as_length(value: &RValue) -> Option<LengthValue> {
    match value {
        RValue::Length(length) => Some(*length),
        RValue::Number(number) if *number == 0.0 => Some(LengthValue::Px(0.0)),
        RValue::Number(_)
        | RValue::Color(_)
        | RValue::Keyword(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::Position(_)
        | RValue::Image(_)
        | RValue::TextShadows(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_) => None,
    }
}

fn gpui_length(length: LengthValue) -> Length {
    match length {
        LengthValue::Px(px) => Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(
            gpui::px(px),
        ))),
        LengthValue::Fraction(fraction) => Length::Definite(relative(fraction)),
    }
}

fn gpui_definite(length: LengthValue) -> DefiniteLength {
    match length {
        LengthValue::Px(px) => DefiniteLength::Absolute(AbsoluteLength::Pixels(gpui::px(px))),
        LengthValue::Fraction(fraction) => relative(fraction),
    }
}

fn gpui_absolute(length: LengthValue) -> Option<AbsoluteLength> {
    match length {
        LengthValue::Px(px) => Some(AbsoluteLength::Pixels(gpui::px(px))),
        LengthValue::Fraction(_) => None,
    }
}

fn unsupported(property: &str, reason: &str) -> RenderIssue {
    issue(property, property, format!("unrenderable: {reason}"), true)
}

/// CSS text-transform as `dui-layout` applies it before measuring text lines
/// (`crates/dui-layout/src/engine.rs` inline content). Shared paint draws those
/// already-transformed fragment strings, and the control fallback uses this
/// same mapping so its glyphs match.
pub(crate) fn apply_css_text_transform(text: &str, transform: &str) -> String {
    match transform {
        "uppercase" => text.to_uppercase(),
        "lowercase" => text.to_lowercase(),
        "capitalize" => {
            let mut output = String::with_capacity(text.len());
            let mut boundary = true;
            for ch in text.chars() {
                if boundary {
                    output.extend(ch.to_uppercase());
                } else {
                    output.push(ch);
                }
                boundary = ch.is_whitespace();
            }
            output
        }
        _ => text.to_owned(),
    }
}

/// True when the value is a CSS initial or an equivalent no-op that GPUI's
/// default paint already matches. Non-default values stay unrenderable.
fn css_paint_noop(property: &str, value: &RValue) -> bool {
    match property {
        // `normal` and `0` add no extra advance. Non-zero spacing is not drawn
        // per glyph, so it stays unrenderable.
        "letterSpacing" | "wordSpacing" => letter_spacing_noop(value),
        "textShadow" => matches!(value, RValue::TextShadows(layers) if layers.is_empty()),
        "textTransform" => matches!(value, RValue::Keyword(keyword) if keyword == "none"),
        // Background paint fills the border box, which is the CSS initial clip.
        "backgroundClip" => matches!(value, RValue::Keyword(keyword) if keyword == "border-box"),
        "listStyleImage" => matches!(value, RValue::Keyword(keyword) if keyword == "none"),
        // `top` is the initial caption side and the default placement. `bottom`
        // is not moved, so it stays unrenderable.
        "captionSide" => matches!(value, RValue::Keyword(keyword) if keyword == "top"),
        _ => false,
    }
}

/// Whether a simple style has its initial value, or belongs to a style that has, such as
/// the color of a divider without a line style.
fn simple_style_shows_nothing(values: &BTreeMap<String, RValue>, property: &str) -> bool {
    use dui_core::source_model::{SIMPLE_STYLES, SimpleInitial};
    let Some(style) = SIMPLE_STYLES.iter().find(|style| style.name == property) else {
        return false;
    };
    let initial = |style: &dui_core::source_model::SimpleStyle| {
        let Some(value) = values.get(style.name) else {
            return true;
        };
        match (style.initial, value) {
            (SimpleInitial::Keyword(initial), RValue::Keyword(value)) => value == initial,
            (SimpleInitial::Number(initial), RValue::Number(value)) => *value == initial,
            (SimpleInitial::Px(initial), RValue::Length(LengthValue::Px(px))) => {
                f64::from(*px) == initial
            }
            (SimpleInitial::Percent(initial), RValue::Length(LengthValue::Fraction(part))) => {
                f64::from(*part) * 100.0 == initial
            }
            _ => false,
        }
    };
    initial(style)
        || dui_layout::activated_by(style.property)
            .and_then(|activator| activator.simple())
            .is_some_and(initial)
}

fn letter_spacing_noop(value: &RValue) -> bool {
    match value {
        RValue::Keyword(keyword) => keyword == "normal",
        RValue::Length(LengthValue::Px(px)) => px.abs() <= 0.001,
        RValue::Length(LengthValue::Fraction(fraction)) => fraction.abs() <= 0.001,
        RValue::Number(number) => number.abs() <= 0.001,
        RValue::Color(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::Position(_)
        | RValue::Image(_)
        | RValue::TextShadows(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_) => false,
    }
}

fn px_length_value(value: &RValue) -> Option<f32> {
    match as_length(value) {
        Some(LengthValue::Px(px)) => Some(px),
        _ => None,
    }
}

fn box_extras(values: &BTreeMap<String, RValue>, horizontal: bool) -> f32 {
    let (padding_edges, border_edges) = if horizontal {
        (
            ["paddingStart", "paddingEnd"],
            ["borderLeftWidth", "borderRightWidth"],
        )
    } else {
        (
            ["paddingTop", "paddingBottom"],
            ["borderTopWidth", "borderBottomWidth"],
        )
    };
    let mut total = 0.0;
    for property in padding_edges {
        total += values
            .get(property)
            .and_then(px_length_value)
            .unwrap_or(0.0);
    }
    for property in border_edges {
        total += values
            .get(property)
            .or_else(|| values.get("borderWidth"))
            .and_then(px_length_value)
            .unwrap_or(0.0);
    }
    total
}

fn uses_content_box(values: &BTreeMap<String, RValue>) -> bool {
    !matches!(
        values.get("boxSizing"),
        Some(RValue::Keyword(keyword)) if keyword == "border-box"
    )
}

fn content_box_length(length: LengthValue, extra: f32) -> LengthValue {
    match length {
        LengthValue::Px(px) => LengthValue::Px(px + extra),
        LengthValue::Fraction(fraction) => LengthValue::Fraction(fraction),
    }
}

fn uses_content_box_conversion(property: &str) -> bool {
    matches!(
        property,
        "width" | "height" | "minWidth" | "maxWidth" | "minHeight" | "maxHeight"
    )
}

fn set_size(
    style: &mut StyleRefinement,
    property: &str,
    value: &RValue,
    width: bool,
    content_extra: f32,
) -> Result<(), RenderIssue> {
    let length = match value {
        RValue::Keyword(keyword) if keyword == "auto" => Length::Auto,
        RValue::Keyword(keyword) if keyword == "fill" => Length::Definite(relative(1.0)),
        RValue::Keyword(keyword) if keyword == "fit" => {
            return Err(unsupported(
                property,
                "GPUI Length has no fit-content value",
            ));
        }
        RValue::Length(_)
        | RValue::Number(_)
        | RValue::Color(_)
        | RValue::Keyword(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::Position(_)
        | RValue::Image(_)
        | RValue::TextShadows(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_) => as_length(value)
            .map(|length| {
                if uses_content_box_conversion(property) {
                    content_box_length(length, content_extra)
                } else {
                    length
                }
            })
            .map(gpui_length)
            .ok_or_else(|| {
                unsupported(property, "expected a length or supported sizing keyword")
            })?,
    };
    match (property, width) {
        ("width", _) => style.size.width = Some(length),
        ("height", _) => style.size.height = Some(length),
        ("minWidth", _) => style.min_size.width = Some(length),
        ("maxWidth", _) => style.max_size.width = Some(length),
        ("minHeight", _) => style.min_size.height = Some(length),
        ("maxHeight", _) => style.max_size.height = Some(length),
        _ => return Err(unsupported(property, "unknown size property")),
    }
    Ok(())
}

fn apply_edge_lengths<F>(
    style: &mut StyleRefinement,
    values: &BTreeMap<String, RValue>,
    base: &str,
    edges: [&str; 4],
    mut set: F,
) -> Vec<RenderIssue>
where
    F: FnMut(&mut StyleRefinement, usize, AbsoluteLength),
{
    let mut issues = Vec::new();
    for (index, property) in edges.iter().enumerate() {
        let value = values.get(*property).or_else(|| values.get(base));
        if let Some(value) = value {
            match as_length(value).and_then(gpui_absolute) {
                Some(length) => set(style, index, length),
                None => issues.push(unsupported(
                    property,
                    "GPUI absolute edge lengths do not accept percentages",
                )),
            }
        }
    }
    issues
}

fn uniform_edge_value<'a>(
    values: &'a BTreeMap<String, RValue>,
    base: &str,
    edges: [&str; 4],
) -> Result<Option<&'a RValue>, RenderIssue> {
    let mut present = Vec::new();
    for property in edges {
        if let Some(value) = values.get(property).or_else(|| values.get(base)) {
            present.push((property, value));
        }
    }
    if present.is_empty() {
        return Ok(None);
    }
    let first = present[0].1;
    if present.iter().all(|(_, value)| *value == first) {
        Ok(Some(first))
    } else {
        Err(unsupported(
            base,
            "heterogeneous per-edge colors or styles have no native GPUI API",
        ))
    }
}

/// Schema v1 serializes resolved shadows as pixel lengths and hex colors.
/// Keep valid siblings of unsupported layers, in back-to-front paint order.
fn parse_box_shadow(
    keyword: &str,
    scale: f32,
    opacity: f32,
) -> (Vec<gpui::BoxShadow>, Vec<RenderIssue>) {
    let mut shadows = Vec::new();
    let mut issues = Vec::new();
    if keyword.trim() != "none" {
        for layer in keyword.split(',').rev() {
            match shadow_layer(layer, scale, opacity) {
                Ok(shadow) => shadows.push(shadow),
                Err(reason) => issues.push(issue("boxShadow", layer.trim(), reason, true)),
            }
        }
    }
    (shadows, issues)
}

fn shadow_layer(layer: &str, scale: f32, opacity: f32) -> Result<gpui::BoxShadow, &'static str> {
    const INVALID: &str = "unsupported canonical box-shadow layer";
    let mut lengths = [0.; 4];
    let mut count = 0;
    let mut color = None;
    let mut inset = false;
    for part in layer.split_whitespace() {
        if part == "inset" && !inset && count == 0 && color.is_none() {
            inset = true;
            continue;
        }
        if let Some(ink) = parse_color(part) {
            if color.replace(ink).is_some() {
                return Err(INVALID);
            }
        } else {
            let value = if part == "0" {
                0.
            } else {
                part.strip_suffix("px")
                    .and_then(|s| s.parse::<f32>().ok())
                    .ok_or(INVALID)?
            } * scale;
            if !value.is_finite() {
                return Err(INVALID);
            }
            *lengths.get_mut(count).ok_or(INVALID)? = value;
            count += 1;
        }
    }
    if count < 2 || lengths[2] < 0. {
        return Err(INVALID);
    }
    Ok(gpui::BoxShadow {
        color: hsla(color.ok_or(INVALID)?).opacity(opacity),
        offset: point(px(lengths[0]), px(lengths[1])),
        blur_radius: px(lengths[2]),
        spread_radius: px(lengths[3]),
        inset,
    })
}

fn pixels_f32(value: Pixels) -> f32 {
    value / px(1.0)
}

/// Nested `em` lengths depend on the element's own font size, which the painter no longer
/// knows.
fn font_relative_px(value: &Value, font_size: f32) -> Value {
    match value {
        Value::Object(fields) => {
            if fields.get("unit").and_then(Value::as_str) == Some("em")
                && let Some(number) = fields.get("value").and_then(Value::as_f64)
            {
                return serde_json::json!({"value": number * f64::from(font_size), "unit": "px"});
            }
            fields
                .iter()
                .map(|(name, value)| (name.clone(), font_relative_px(value, font_size)))
                .collect()
        }
        Value::Array(items) => items
            .iter()
            .map(|item| font_relative_px(item, font_size))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

fn fill_length_px(value: Option<&Value>, axis: f32, env: &RenderEnv) -> f32 {
    let Some(value) = value else { return 0.0 };
    let number = value.get("value").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    match value.get("unit").and_then(Value::as_str).unwrap_or("px") {
        "px" | "dp" | "sp" => number,
        "percent" => number * axis / 100.0,
        "rem" => number * env.root_font_size,
        "em" => number * env.root_font_size,
        "vw" | "svw" | "lvw" | "dvw" => number * env.width / 100.0,
        "vh" | "svh" | "lvh" | "dvh" => number * env.height / 100.0,
        "vmin" => number * env.width.min(env.height) / 100.0,
        "vmax" => number * env.width.max(env.height) / 100.0,
        "pt" => number * 4.0 / 3.0,
        _ => number,
    }
}

fn fill_axis_position(axis: Option<&Value>, free: f32, axis_size: f32, env: &RenderEnv) -> f32 {
    let alignment = axis
        .and_then(|axis| axis.get("alignment"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32;
    let offset = fill_length_px(axis.and_then(|axis| axis.get("offset")), axis_size, env);
    // A tile larger than its area overflows by the same fraction.
    free * alignment + offset
}

fn fill_insets_for_box(
    values: &BTreeMap<String, RValue>,
    box_kind: &str,
    horizontal: bool,
) -> (f32, f32) {
    let length_px = |name: &str| values.get(name).and_then(px_length_value).unwrap_or(0.0);
    // A side without a width of its own has the width of all four.
    let border = |name: &str| {
        if values.contains_key(name) {
            length_px(name)
        } else {
            length_px("borderWidth")
        }
    };
    let border_start = border(if horizontal {
        "borderLeftWidth"
    } else {
        "borderTopWidth"
    });
    let border_end = border(if horizontal {
        "borderRightWidth"
    } else {
        "borderBottomWidth"
    });
    let padding_start = length_px(if horizontal {
        "paddingStart"
    } else {
        "paddingTop"
    });
    let padding_end = length_px(if horizontal {
        "paddingEnd"
    } else {
        "paddingBottom"
    });

    match box_kind {
        "paddingBox" => (border_start, border_end),
        "contentBox" => (border_start + padding_start, border_end + padding_end),
        _ => (0.0, 0.0),
    }
}

fn fill_area(
    bounds: Bounds<Pixels>,
    values: &BTreeMap<String, RValue>,
    box_kind: Option<&Value>,
    fallback: &str,
) -> Bounds<Pixels> {
    let kind = box_kind.and_then(Value::as_str).unwrap_or(fallback);
    let (left, right) = fill_insets_for_box(values, kind, true);
    let (top, bottom) = fill_insets_for_box(values, kind, false);
    Bounds {
        origin: point(bounds.origin.x + px(left), bounds.origin.y + px(top)),
        size: size(
            (bounds.size.width - px(left + right)).max(px(0.0)),
            (bounds.size.height - px(top + bottom)).max(px(0.0)),
        ),
    }
}

fn parse_fill_color(text: &str) -> Option<(u8, u8, u8, u8)> {
    let color = parse_color(text)?;
    Some((
        ((color >> 24) & 0xff) as u8,
        ((color >> 16) & 0xff) as u8,
        ((color >> 8) & 0xff) as u8,
        (color & 0xff) as u8,
    ))
}

// Window::with_element_opacity is private. GPUI stores straight-alpha BGRA,
// so a translucent sprite only needs its alpha channel scaled.
fn image_with_opacity(
    image: Arc<gpui::RenderImage>,
    opacity: f32,
) -> Option<Arc<gpui::RenderImage>> {
    if opacity >= 1. {
        return Some(image);
    }
    let size = image.size(0);
    let mut data = image.as_bytes(0)?.to_vec();
    for alpha in data.iter_mut().skip(3).step_by(4) {
        *alpha = (*alpha as f32 * opacity).round() as u8;
    }
    let buffer = image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, data)?;
    Some(Arc::new(gpui::RenderImage::new(
        smallvec::SmallVec::from_elem(image::Frame::new(buffer), 1),
    )))
}

/// The member of an image paint that keeps its pixels as they are stored.
const STORED_PIXELS: &str = "storedPixels";

/// Marks the images that backgrounds, masks and borders draw without their Exif orientation:
/// `image-orientation: none` applies to them too (CSS Images 3 §image-orientation). An image
/// from another origin keeps its orientation, or the page could read it.
fn orient_paint_images(values: &mut BTreeMap<String, RValue>) {
    if !matches!(values.get("imageOrientation"), Some(RValue::Keyword(keyword)) if keyword == "none")
    {
        return;
    }
    fn mark(paint: Option<&mut Value>) {
        if let Some(Value::Object(paint)) = paint
            && paint.get("kind").and_then(Value::as_str) == Some("image")
            && paint
                .get("reference")
                .and_then(|reference| reference.get("kind"))
                .and_then(Value::as_str)
                != Some("external")
        {
            paint.insert(STORED_PIXELS.into(), true.into());
        }
    }
    for (property, value) in values.iter_mut() {
        match value {
            RValue::FillLayers(layers)
                if matches!(
                    property.as_str(),
                    "fillLayers" | "maskLayers" | "foregroundLayers"
                ) =>
            {
                for layer in layers
                    .get_mut("layers")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    mark(layer.get_mut("paint"));
                }
            }
            RValue::NineSlice(image) => mark(image.get_mut("source")),
            RValue::FillLayers(_)
            | RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_) => {}
        }
    }
}

/// Decodes raster bytes into straight-alpha BGRA pixels. With `exif` the image's own Exif
/// orientation is applied (CSS Images 3 `image-orientation: from-image`). Browsers read it
/// from JPEG and PNG files, not from WebP ones.
fn decode_raster(bytes: &[u8], exif: bool) -> Option<image::RgbaImage> {
    use image::ImageDecoder;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits.clone());
    let exif = exif
        && matches!(
            reader.format(),
            Some(image::ImageFormat::Jpeg | image::ImageFormat::Png)
        );
    let mut decoder = reader.into_decoder().ok()?;
    limits.reserve(decoder.total_bytes()).ok()?;
    let orientation = decoder.orientation().ok();
    let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
    if exif && let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    let mut data = image.into_rgba8();
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(data)
}

fn render_image(data: image::RgbaImage) -> Arc<gpui::RenderImage> {
    Arc::new(gpui::RenderImage::new(smallvec::SmallVec::from_elem(
        image::Frame::new(data),
        1,
    )))
}

fn fill_image_bytes(reference: &Value, env: &RenderEnv) -> Option<Vec<u8>> {
    match reference.get("kind").and_then(Value::as_str) {
        Some("asset") => {
            let asset = reference.get("asset").and_then(Value::as_str)?;
            if asset.starts_with("asset-") && !asset.contains('/') && !asset.contains('\\') {
                std::fs::read(env.asset_dir.as_ref()?.join(asset)).ok()
            } else {
                None
            }
        }
        Some("project") => {
            let path = reference.get("path").and_then(Value::as_str)?;
            let path = PathBuf::from(path);
            let path = if path.is_absolute() {
                path
            } else {
                std::env::current_dir().ok()?.join(path)
            };
            std::fs::read(path).ok()
        }
        Some("external") => {
            let url = reference.get("url").and_then(Value::as_str)?;
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return None;
            }
            let output = std::process::Command::new("curl")
                .args([
                    "-L",
                    "--silent",
                    "--show-error",
                    "--fail",
                    "--max-time",
                    "8",
                    url,
                ])
                .output()
                .ok()?;
            output.status.success().then_some(output.stdout)
        }
        _ => None,
    }
}

thread_local! {
    static FILL_IMAGE_CACHE: RefCell<BTreeMap<String, Option<Arc<gpui::RenderImage>>>> = const {
        RefCell::new(BTreeMap::new())
    };
}

fn fill_paint_image(paint: &Value, env: &RenderEnv) -> Option<Arc<gpui::RenderImage>> {
    match paint.get("kind").and_then(Value::as_str) {
        Some("image") => {
            let reference = paint.get("reference")?;
            let exif = paint.get(STORED_PIXELS).is_none();
            let key = format!("{exif}{}", serde_json::to_string(reference).ok()?);
            FILL_IMAGE_CACHE.with(|cache| {
                if let Some(image) = cache.borrow().get(&key) {
                    return image.clone();
                }
                let image = fill_image_bytes(reference, env)
                    .and_then(|bytes| decode_raster(&bytes, exif))
                    .map(render_image);
                cache.borrow_mut().insert(key, image.clone());
                image
            })
        }
        _ => None,
    }
}

fn fill_layers_overlay(
    value: Value,
    values: BTreeMap<String, RValue>,
    env: RenderEnv,
) -> gpui::AnyElement {
    let mut canvas = gpui::canvas(
        move |_, _, _| Some(()),
        move |bounds, _, window, _cx| {
            fill_layers::paint(1., bounds, &value, &values, &env, window);
        },
    );
    canvas.style().position = Some(Position::Absolute);
    canvas.style().inset.top = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().inset.right = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().inset.bottom = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().inset.left = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().overflow.x = Some(Overflow::Hidden);
    canvas.style().overflow.y = Some(Overflow::Hidden);
    canvas.into_any_element()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DotPatternSpec {
    radius: f32,
    color: u32,
    tile_width: f32,
    tile_height: f32,
}

fn nonzero_box_edge(values: &BTreeMap<String, RValue>, property: &str, base: &str) -> bool {
    !zero_length(values.get(property).or_else(|| values.get(base)))
}

fn dot_pattern_spec(
    values: &BTreeMap<String, RValue>,
) -> Result<Option<DotPatternSpec>, RenderIssue> {
    let present = ["dotRadius", "dotColor", "tileWidth", "tileHeight"]
        .iter()
        .any(|property| values.contains_key(*property));
    if !present {
        return Ok(None);
    }
    let error = || {
        unsupported(
            "dotRadius",
            "repeating dot-pattern backgrounds require proven px radius, color and positive px tile dimensions",
        )
    };
    let (Some(radius), Some(color), Some(tile_width), Some(tile_height)) = (
        values.get("dotRadius").and_then(px_length_value),
        values.get("dotColor").and_then(|value| match value {
            RValue::Color(color) => Some(*color),
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        }),
        values.get("tileWidth").and_then(px_length_value),
        values.get("tileHeight").and_then(px_length_value),
    ) else {
        return Err(error());
    };
    if !radius.is_finite()
        || radius < 0.0
        || !tile_width.is_finite()
        || !tile_height.is_finite()
        || tile_width <= 0.0
        || tile_height <= 0.0
    {
        return Err(error());
    }
    for (property, base) in [
        ("paddingTop", "padding"),
        ("paddingBottom", "padding"),
        ("paddingStart", "padding"),
        ("paddingEnd", "padding"),
        ("borderTopWidth", "borderWidth"),
        ("borderRightWidth", "borderWidth"),
        ("borderBottomWidth", "borderWidth"),
        ("borderLeftWidth", "borderWidth"),
    ] {
        if nonzero_box_edge(values, property, base) {
            return Err(unsupported(
                "dotRadius",
                "repeating dot-pattern backgrounds on padded or bordered boxes have no exact GPUI tiling origin",
            ));
        }
    }
    for property in [
        "borderRadius",
        "borderTopLeftRadius",
        "borderTopRightRadius",
        "borderBottomRightRadius",
        "borderBottomLeftRadius",
    ] {
        if !zero_length(values.get(property)) {
            return Err(unsupported(
                "dotRadius",
                "rounded dot-pattern background clipping has no exact public GPUI API",
            ));
        }
    }
    Ok(Some(DotPatternSpec {
        radius,
        color,
        tile_width,
        tile_height,
    }))
}

fn dot_pattern_layer(spec: DotPatternSpec) -> gpui::AnyElement {
    let mut layer = gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _cx| {
            if spec.radius == 0.0 {
                return;
            }
            let left = f32::from(bounds.origin.x);
            let top = f32::from(bounds.origin.y);
            let right = left + f32::from(bounds.size.width);
            let bottom = top + f32::from(bounds.size.height);
            let diameter = spec.radius * 2.0;
            let mut center_y = top + spec.tile_height / 2.0;
            while center_y - spec.radius < bottom {
                let mut center_x = left + spec.tile_width / 2.0;
                while center_x - spec.radius < right {
                    let mut dot = fill(
                        Bounds {
                            origin: point(px(center_x - spec.radius), px(center_y - spec.radius)),
                            size: size(px(diameter), px(diameter)),
                        },
                        hsla(spec.color),
                    );
                    dot.corner_radii = gpui::Corners::all(px(spec.radius));
                    window.paint_quad(dot);
                    center_x += spec.tile_width;
                }
                center_y += spec.tile_height;
            }
        },
    );
    layer.style().position = Some(Position::Absolute);
    layer.style().inset.top = Some(gpui_length(LengthValue::Px(0.0)));
    layer.style().inset.right = Some(gpui_length(LengthValue::Px(0.0)));
    layer.style().inset.bottom = Some(gpui_length(LengthValue::Px(0.0)));
    layer.style().inset.left = Some(gpui_length(LengthValue::Px(0.0)));
    layer.style().overflow.x = Some(Overflow::Hidden);
    layer.style().overflow.y = Some(Overflow::Hidden);
    layer.into_any_element()
}

fn decoration_detail_relevant(property: &str, line_value: Option<&str>) -> bool {
    let lines = line_value
        .map(|value| value.split_ascii_whitespace().collect::<Vec<_>>())
        .unwrap_or_default();
    let any_line = lines
        .iter()
        .any(|line| matches!(*line, "underline" | "overline" | "line-through"));
    let underline = lines.contains(&"underline");
    let underline_or_overline = underline || lines.contains(&"overline");
    match property {
        "textDecorationColor" | "textDecorationStyle" | "textDecorationThickness" => any_line,
        "textUnderlineOffset" | "textUnderlinePosition" => underline,
        "textDecorationSkipInk" => underline_or_overline,
        _ => true,
    }
}

fn apply_values(
    mut element: gpui::Div,
    values: &BTreeMap<String, RValue>,
    env: &RenderEnv,
) -> (gpui::Div, Vec<RenderIssue>) {
    let mut issues = Vec::new();
    let mut used = BTreeSet::new();
    if let Some(value) = values.get("display") {
        used.insert("display");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "block" => element.style().display = Some(Display::Block),
                "flex" | "inline-flex" => element.style().display = Some(Display::Flex),
                "grid" | "inline-grid" => element.style().display = Some(Display::Grid),
                "none" => element.style().display = Some(Display::None),
                _ => issues.push(unsupported(
                    "display",
                    "GPUI has no native inline or table display mode",
                )),
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported("display", "expected a keyword")),
        }
    }
    if let Some(value) = values.get("direction") {
        used.insert("direction");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "row" => element.style().flex_direction = Some(FlexDirection::Row),
                "column" => element.style().flex_direction = Some(FlexDirection::Column),
                "row-reverse" => element.style().flex_direction = Some(FlexDirection::RowReverse),
                "column-reverse" => {
                    element.style().flex_direction = Some(FlexDirection::ColumnReverse);
                }
                "overlay" => {
                    element.style().display = Some(Display::Grid);
                }
                _ => issues.push(unsupported("direction", "unknown layout direction")),
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported("direction", "expected a keyword")),
        }
    }
    let grid_layout = matches!(
        values.get("direction"),
        Some(RValue::Keyword(keyword)) if keyword == "overlay"
    ) || matches!(
        values.get("display"),
        Some(RValue::Keyword(keyword)) if keyword == "grid"
    );
    if grid_layout && !values.contains_key("gridTemplateColumns") {
        element = element.grid_cols(1);
    }

    if let Some(value) = values.get("alignItems") {
        used.insert("alignItems");
        let align = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "start" => Some(AlignItems::FlexStart),
                "center" => Some(AlignItems::Center),
                "end" => Some(AlignItems::FlexEnd),
                "stretch" => Some(AlignItems::Stretch),
                "baseline" => Some(AlignItems::Baseline),
                _ => None,
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        };
        if let Some(align) = align {
            element.style().align_items = Some(align);
        } else {
            issues.push(unsupported("alignItems", "unknown alignment keyword"));
        }
    }
    if let Some(value) = values.get("alignSelf") {
        used.insert("alignSelf");
        let align = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "auto" => Some(None),
                "start" => Some(Some(AlignSelf::FlexStart)),
                "center" => Some(Some(AlignSelf::Center)),
                "end" => Some(Some(AlignSelf::FlexEnd)),
                "stretch" => Some(Some(AlignSelf::Stretch)),
                "baseline" => Some(Some(AlignSelf::Baseline)),
                _ => None,
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        };
        if let Some(align) = align {
            element.style().align_self = align;
        } else {
            issues.push(unsupported("alignSelf", "unknown self-alignment keyword"));
        }
    }
    if let Some(value) = values.get("alignContent") {
        used.insert("alignContent");
        let align = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "start" => Some(AlignContent::FlexStart),
                "center" => Some(AlignContent::Center),
                "end" => Some(AlignContent::FlexEnd),
                "stretch" => Some(AlignContent::Stretch),
                "spaceBetween" => Some(AlignContent::SpaceBetween),
                "spaceAround" => Some(AlignContent::SpaceAround),
                "spaceEvenly" => Some(AlignContent::SpaceEvenly),
                _ => None,
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        };
        if let Some(align) = align {
            element.style().align_content = Some(align);
        } else {
            issues.push(unsupported(
                "alignContent",
                "unknown content-alignment keyword",
            ));
        }
    }
    if let Some(value) = values.get("justifyContent") {
        used.insert("justifyContent");
        let justify = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "start" => Some(JustifyContent::FlexStart),
                "center" => Some(JustifyContent::Center),
                "end" => Some(JustifyContent::FlexEnd),
                "spaceBetween" => Some(JustifyContent::SpaceBetween),
                "spaceAround" => Some(JustifyContent::SpaceAround),
                "spaceEvenly" => Some(JustifyContent::SpaceEvenly),
                _ => None,
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        };
        if let Some(justify) = justify {
            element.style().justify_content = Some(justify);
        } else {
            issues.push(unsupported(
                "justifyContent",
                "unknown justification keyword",
            ));
        }
    }
    if let Some(value) = values.get("justifyItems") {
        used.insert("justifyItems");
        let reason = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "start" | "center" | "end" | "stretch" => {
                    "GPUI Style has no public justify_items field"
                }
                "baseline" => {
                    "inline-axis baseline alignment is not supported by dui-layout or GPUI"
                }
                _ => "unknown inline-alignment keyword",
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => "unknown inline-alignment keyword",
        };
        issues.push(unsupported("justifyItems", reason));
    }
    if let Some(value) = values.get("justifySelf") {
        used.insert("justifySelf");
        let reason = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "auto" | "start" | "center" | "end" | "stretch" => {
                    "GPUI Style has no public justify_self field"
                }
                "baseline" => {
                    "inline-axis baseline alignment is not supported by dui-layout or GPUI"
                }
                _ => "unknown inline self-alignment keyword",
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => "unknown inline self-alignment keyword",
        };
        issues.push(unsupported("justifySelf", reason));
    }
    for (property, grow) in [("grow", true), ("shrink", false)] {
        if let Some(RValue::Number(number)) = values.get(property) {
            used.insert(property);
            if grow {
                element.style().flex_grow = Some(*number as f32);
            } else {
                element.style().flex_shrink = Some(*number as f32);
            }
        }
    }
    if let Some(value) = values.get("wrap") {
        used.insert("wrap");
        match value {
            RValue::Keyword(keyword) if keyword == "wrap" => {
                element.style().flex_wrap = Some(gpui::FlexWrap::Wrap)
            }
            RValue::Keyword(keyword) if keyword == "wrap-reverse" => {
                element.style().flex_wrap = Some(gpui::FlexWrap::WrapReverse)
            }
            RValue::Keyword(keyword) if keyword == "nowrap" => {
                element.style().flex_wrap = Some(gpui::FlexWrap::NoWrap)
            }
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported("wrap", "unknown flex wrap value")),
        }
    }
    if let Some(value) = values.get("flexBasis") {
        used.insert("flexBasis");
        match value {
            RValue::Keyword(keyword) if keyword == "auto" => {
                element.style().flex_basis = Some(Length::Auto)
            }
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => match as_length(value) {
                Some(length) => element.style().flex_basis = Some(gpui_length(length)),
                None => issues.push(unsupported("flexBasis", "expected a length or auto")),
            },
        }
    }
    if let Some(value) = values.get("order") {
        used.insert("order");
        issues.push(unsupported("order", "GPUI 0.2 Style has no order field"));
        let _ = value;
    }

    for (property, axis) in [("overflowX", true), ("overflowY", false)] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let overflow = match value {
                RValue::Keyword(keyword) => match keyword.as_str() {
                    "visible" => Some(Overflow::Visible),
                    "clip" => Some(Overflow::Clip),
                    "hidden" => Some(Overflow::Hidden),
                    "scroll" => Some(Overflow::Scroll),
                    "auto" => None,
                    _ => None,
                },
                RValue::Length(_)
                | RValue::Number(_)
                | RValue::Color(_)
                | RValue::Tracks(_)
                | RValue::Transforms(_)
                | RValue::Position(_)
                | RValue::Image(_)
                | RValue::TextShadows(_)
                | RValue::FillLayers(_)
                | RValue::NineSlice(_) => None,
            };
            if let Some(overflow) = overflow {
                if axis {
                    element.style().overflow.x = Some(overflow);
                } else {
                    element.style().overflow.y = Some(overflow);
                }
            } else {
                issues.push(unsupported(property, "overflow auto has no exact GPUI API"));
            }
        }
    }

    if let Some(value) = values.get("position") {
        used.insert("position");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "relative" => element.style().position = Some(Position::Relative),
                "absolute" => element.style().position = Some(Position::Absolute),
                "static" => {}
                _ => issues.push(unsupported(
                    "position",
                    "fixed and sticky positioning have no native GPUI API",
                )),
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported("position", "expected a keyword")),
        }
    }
    for (property, side) in [
        ("top", 0usize),
        ("right", 1usize),
        ("bottom", 2usize),
        ("left", 3usize),
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match as_length(value) {
                Some(length) => {
                    let gp = gpui_length(length);
                    match side {
                        0 => element.style().inset.top = Some(gp),
                        1 => element.style().inset.right = Some(gp),
                        2 => element.style().inset.bottom = Some(gp),
                        _ => element.style().inset.left = Some(gp),
                    }
                }
                None => issues.push(unsupported(property, "expected a length")),
            }
        }
    }
    if values.contains_key("zIndex") {
        used.insert("zIndex");
        issues.push(unsupported("zIndex", "GPUI 0.2 Style has no z-order field"));
    }

    if let Some(value) = values.get("boxSizing") {
        used.insert("boxSizing");
        match value {
            RValue::Keyword(keyword) if keyword == "content-box" || keyword == "border-box" => {}
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported(
                "boxSizing",
                "expected content-box or border-box",
            )),
        }
    }
    let content_box = uses_content_box(values);
    let width_extra = if content_box {
        box_extras(values, true)
    } else {
        0.0
    };
    let height_extra = if content_box {
        box_extras(values, false)
    } else {
        0.0
    };
    for property in [
        "width",
        "height",
        "minWidth",
        "maxWidth",
        "minHeight",
        "maxHeight",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let width = property.contains("Width") || property == "width";
            let extra = if width { width_extra } else { height_extra };
            if let Err(error) = set_size(element.style(), property, value, width, extra) {
                issues.push(error);
            }
        }
    }
    for property in [
        "gap",
        "rowGap",
        "columnGap",
        "paddingTop",
        "paddingBottom",
        "paddingStart",
        "paddingEnd",
        "marginTop",
        "marginBottom",
        "marginStart",
        "marginEnd",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match value {
                RValue::Keyword(keyword) if keyword == "auto" && property.starts_with("margin") => {
                    let gp = Length::Auto;
                    match property {
                        "marginTop" => element.style().margin.top = Some(gp),
                        "marginBottom" => element.style().margin.bottom = Some(gp),
                        "marginStart" => element.style().margin.left = Some(gp),
                        "marginEnd" => element.style().margin.right = Some(gp),
                        _ => {}
                    }
                }
                RValue::Length(_)
                | RValue::Number(_)
                | RValue::Color(_)
                | RValue::Keyword(_)
                | RValue::Tracks(_)
                | RValue::Transforms(_)
                | RValue::Position(_)
                | RValue::Image(_)
                | RValue::TextShadows(_)
                | RValue::FillLayers(_)
                | RValue::NineSlice(_) => match as_length(value) {
                    Some(length) => {
                        let definite = gpui_definite(length);
                        let gp = gpui_length(length);
                        match property {
                            "gap" => {
                                element.style().gap.width = Some(definite);
                                element.style().gap.height = Some(definite);
                            }
                            "rowGap" => element.style().gap.height = Some(definite),
                            "columnGap" => element.style().gap.width = Some(definite),
                            "paddingTop" => element.style().padding.top = Some(definite),
                            "paddingBottom" => element.style().padding.bottom = Some(definite),
                            "paddingStart" => element.style().padding.left = Some(definite),
                            "paddingEnd" => element.style().padding.right = Some(definite),
                            "marginTop" => element.style().margin.top = Some(gp),
                            "marginBottom" => element.style().margin.bottom = Some(gp),
                            "marginStart" => element.style().margin.left = Some(gp),
                            "marginEnd" => element.style().margin.right = Some(gp),
                            _ => {}
                        }
                    }
                    None => issues.push(unsupported(property, "expected a length")),
                },
            }
        }
    }

    for (property, target) in [("color", 0), ("background", 1), ("opacity", 2)] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match (target, value) {
                (0, RValue::Color(color)) => element = element.text_color(hsla(*color)),
                (1, RValue::Color(color)) => element = element.bg(hsla(*color)),
                (2, RValue::Number(number)) => element = element.opacity(*number as f32),
                _ => issues.push(unsupported(property, "unexpected value kind")),
            }
        }
    }

    if let Some(value) = values.get("fontFamily") {
        used.insert("fontFamily");
        if let RValue::Keyword(families) = value {
            let families = families
                .split(',')
                .map(|family| {
                    family
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_owned()
                })
                .filter(|family| !family.is_empty())
                .collect::<Vec<_>>();
            if let Some(first) = families.first() {
                let map_generic = |family: &str| match family {
                    "monospace" | "ui-monospace" | "sf-mono" => "Menlo".to_owned(),
                    "sans-serif" | "ui-sans-serif" | "system-ui" => ".SystemUIFont".to_owned(),
                    "serif" | "ui-serif" => "Times New Roman".to_owned(),
                    _ => family.to_owned(),
                };
                let mut font = gpui::font(SharedString::from(map_generic(first)));
                if families.len() > 1 {
                    font.fallbacks = Some(FontFallbacks::from_fonts(
                        families[1..]
                            .iter()
                            .map(|family| map_generic(family))
                            .collect(),
                    ));
                }
                element = element.font(font);
            }
        }
    }
    if let Some(value) = values.get("fontSize") {
        used.insert("fontSize");
        match as_length(value).and_then(gpui_absolute) {
            Some(length) => element = element.text_size(length),
            None => issues.push(unsupported(
                "fontSize",
                "percentage font sizes have no absolute GPUI text size",
            )),
        }
    }
    if let Some(RValue::Number(weight)) = values.get("fontWeight") {
        used.insert("fontWeight");
        element = element.font_weight(FontWeight(*weight as f32));
    }
    if let Some(value) = values.get("fontStyle") {
        used.insert("fontStyle");
        match value {
            RValue::Keyword(keyword) if keyword == "italic" => element = element.italic(),
            RValue::Keyword(keyword) if keyword == "normal" => element = element.not_italic(),
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => {
                issues.push(unsupported("fontStyle", "GPUI supports normal and italic"))
            }
        }
    }
    if let Some(value) = values.get("lineHeight") {
        used.insert("lineHeight");
        match value {
            RValue::Number(number) => element = element.line_height(relative(*number as f32)),
            RValue::Length(length) => element = element.line_height(gpui_definite(*length)),
            RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => {
                issues.push(unsupported("lineHeight", "expected a length or number"))
            }
        }
    }
    if let Some(value) = values.get("textAlign") {
        used.insert("textAlign");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "center" => element = element.text_align(TextAlign::Center),
                "right" | "end" => element = element.text_align(TextAlign::Right),
                "left" | "start" | "justify" => element = element.text_align(TextAlign::Left),
                _ => issues.push(unsupported("textAlign", "unknown text alignment")),
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported("textAlign", "expected a keyword")),
        }
    }
    if let Some(value) = values.get("textDecorationLine") {
        used.insert("textDecorationLine");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "underline" => element = element.underline(),
                "line-through" => element = element.line_through(),
                "none" => element = element.text_decoration_none(),
                _ => issues.push(unsupported(
                    "textDecorationLine",
                    "unsupported decoration line",
                )),
            },
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => {
                issues.push(unsupported("textDecorationLine", "expected a keyword"))
            }
        }
    }
    if let Some(value) = values.get("whiteSpace") {
        used.insert("whiteSpace");
        match value {
            RValue::Keyword(keyword) if keyword == "nowrap" => {
                element = element.whitespace_nowrap()
            }
            RValue::Keyword(keyword) if keyword == "normal" => {
                element = element.whitespace_normal()
            }
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported(
                "whiteSpace",
                "GPUI supports normal and nowrap only",
            )),
        }
    }

    // Borders: widths are natively per-edge; colors and styles are native only when uniform.
    issues.extend(apply_edge_lengths(
        element.style(),
        values,
        "borderWidth",
        [
            "borderTopWidth",
            "borderRightWidth",
            "borderBottomWidth",
            "borderLeftWidth",
        ],
        |style, index, length| match index {
            0 => style.border_widths.top = Some(length),
            1 => style.border_widths.right = Some(length),
            2 => style.border_widths.bottom = Some(length),
            _ => style.border_widths.left = Some(length),
        },
    ));
    for property in [
        "borderWidth",
        "borderTopWidth",
        "borderRightWidth",
        "borderBottomWidth",
        "borderLeftWidth",
    ] {
        if values.contains_key(property) {
            used.insert(property);
        }
    }
    match uniform_edge_value(
        values,
        "borderColor",
        [
            "borderTopColor",
            "borderRightColor",
            "borderBottomColor",
            "borderLeftColor",
        ],
    ) {
        Ok(Some(RValue::Color(color))) => element.style().border_color = Some(hsla(*color)),
        Ok(Some(_)) => issues.push(unsupported("borderColor", "expected a color")),
        Err(error) => issues.push(error),
        Ok(None) => {}
    }
    match uniform_edge_value(
        values,
        "borderStyle",
        [
            "borderTopStyle",
            "borderRightStyle",
            "borderBottomStyle",
            "borderLeftStyle",
        ],
    ) {
        Ok(Some(RValue::Keyword(keyword))) => match keyword.as_str() {
            "solid" => element.style().border_style = Some(BorderStyle::Solid),
            "dashed" => element.style().border_style = Some(BorderStyle::Dashed),
            "none" | "hidden" => {
                element.style().border_widths.top = Some(px(0.0).into());
                element.style().border_widths.right = Some(px(0.0).into());
                element.style().border_widths.bottom = Some(px(0.0).into());
                element.style().border_widths.left = Some(px(0.0).into());
            }
            _ => issues.push(unsupported(
                "borderStyle",
                "GPUI has only solid and dashed border styles",
            )),
        },
        Ok(Some(_)) => issues.push(unsupported("borderStyle", "expected a keyword")),
        Err(error) => issues.push(error),
        Ok(None) => {}
    }
    for property in [
        "borderColor",
        "borderTopColor",
        "borderRightColor",
        "borderBottomColor",
        "borderLeftColor",
        "borderStyle",
        "borderTopStyle",
        "borderRightStyle",
        "borderBottomStyle",
        "borderLeftStyle",
    ] {
        if values.contains_key(property) {
            used.insert(property);
        }
    }

    // Per-corner radii are native absolute lengths.
    let radius_props = [
        ("borderRadius", 4usize),
        ("borderTopLeftRadius", 0usize),
        ("borderTopRightRadius", 1usize),
        ("borderBottomRightRadius", 2usize),
        ("borderBottomLeftRadius", 3usize),
    ];
    let mut radii = [None, None, None, None];
    let mut any_radius = false;
    for (property, index) in radius_props {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match as_length(value).and_then(gpui_absolute) {
                Some(length) => {
                    any_radius = true;
                    if index == 4 {
                        radii = [Some(length), Some(length), Some(length), Some(length)];
                    } else {
                        radii[index] = Some(length);
                    }
                }
                None => issues.push(unsupported(
                    property,
                    "percentage radii have no native GPUI API",
                )),
            }
        }
    }
    if any_radius {
        element.style().corner_radii.top_left = radii[0];
        element.style().corner_radii.top_right = radii[1];
        element.style().corner_radii.bottom_right = radii[2];
        element.style().corner_radii.bottom_left = radii[3];
    }

    if let Some(value) = values.get("boxShadow") {
        used.insert("boxShadow");
        match value {
            RValue::Keyword(keyword) => {
                let (shadows, unsupported) = parse_box_shadow(keyword, 1., 1.);
                // GPUI blurs with the blur as the standard deviation, which CSS defines as
                // half the blur radius (CSS Backgrounds 3 §7.1).
                element.style().box_shadow = Some(
                    shadows
                        .into_iter()
                        .map(|shadow| gpui::BoxShadow {
                            blur_radius: shadow.blur_radius * 0.5,
                            ..shadow
                        })
                        .collect(),
                );
                issues.extend(unsupported);
            }
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => issues.push(unsupported(
                "boxShadow",
                "expected canonical serialized shadow keyword",
            )),
        }
    } else if [
        "shadowX",
        "shadowY",
        "shadowBlur",
        "shadowSpread",
        "shadowColor",
    ]
    .iter()
    .any(|property| values.contains_key(*property))
    {
        for property in [
            "shadowX",
            "shadowY",
            "shadowBlur",
            "shadowSpread",
            "shadowColor",
        ] {
            used.insert(property);
        }
        let length_or_zero = |name| {
            values
                .get(name)
                .and_then(as_length)
                .and_then(|length| match length {
                    LengthValue::Px(px) => Some(px),
                    LengthValue::Fraction(_) => None,
                })
        };
        if let (Some(x), Some(y)) = (
            length_or_zero("shadowX").or(Some(0.0)),
            length_or_zero("shadowY").or(Some(0.0)),
        ) {
            element.style().box_shadow = Some(vec![gpui::BoxShadow {
                color: values
                    .get("shadowColor")
                    .and_then(|value| match value {
                        RValue::Color(color) => Some(hsla(*color)),
                        RValue::Length(_)
                        | RValue::Number(_)
                        | RValue::Keyword(_)
                        | RValue::Tracks(_)
                        | RValue::Transforms(_)
                        | RValue::Position(_)
                        | RValue::Image(_)
                        | RValue::TextShadows(_)
                        | RValue::FillLayers(_)
                        | RValue::NineSlice(_) => None,
                    })
                    .unwrap_or_else(|| hsla(0x000000ff)),
                offset: point(px(x), px(y)),
                blur_radius: px(length_or_zero("shadowBlur").unwrap_or(0.0) * 0.5),
                spread_radius: px(length_or_zero("shadowSpread").unwrap_or(0.0)),
                inset: false,
            }]);
        }
    }

    if let Some(RValue::FillLayers(fill_layers)) = values.get("fillLayers") {
        used.insert("fillLayers");
        if let Some(issue) = fill_layers::validate(fill_layers, env) {
            issues.push(issue);
        }
    }

    match dot_pattern_spec(values) {
        Ok(_) => {
            for property in ["dotRadius", "dotColor", "tileWidth", "tileHeight"] {
                if values.contains_key(property) {
                    used.insert(property);
                }
            }
        }
        Err(error) => {
            for property in ["dotRadius", "dotColor", "tileWidth", "tileHeight"] {
                if values.contains_key(property) {
                    used.insert(property);
                }
            }
            issues.push(error);
        }
    }

    let decoration_line = match values.get("textDecorationLine") {
        Some(RValue::Keyword(keyword)) => Some(keyword.as_str()),
        _ => None,
    };
    for property in [
        "gridColumnMinimum",
        "letterSpacing",
        "wordSpacing",
        "textShadow",
        "borderCollapse",
        "verticalAlign",
        "textTransform",
        "backdropBlur",
        "writingDirection",
        "gridTemplateColumns",
        "gridTemplateRows",
        "gridColumnStart",
        "gridColumnSpan",
        "gridRowStart",
        "gridRowSpan",
        "transform",
        "transformOriginX",
        "transformOriginY",
        "isolation",
        "fontOpticalSize",
        "lineSpacing",
        "zoom",
        "textDecorationColor",
        "textDecorationStyle",
        "textDecorationThickness",
        "textUnderlineOffset",
        "textUnderlinePosition",
        "textDecorationSkipInk",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            if css_paint_noop(property, value) {
                continue;
            }
            let reason = match property {
                "gridColumnMinimum" => "automatic responsive grid tracks have no native GPUI API",
                "letterSpacing" => "GPUI text styles have no letter-spacing field",
                "wordSpacing" => "word spacing requires the shared text painter",
                "textShadow" => "glyph shadows require the shared text painter",
                "borderCollapse" | "verticalAlign" => "table/inline layout has no native GPUI API",
                "textTransform" => "GPUI text styles have no text-transform field",
                "backdropBlur" => "GPUI has no backdrop blur paint API",
                "writingDirection" => "GPUI layout is left-to-right only",
                "boxSizing" => "GPUI sizing is border-box and has no content-box mode",
                "gridTemplateColumns" | "gridTemplateRows" => {
                    "GPUI grid exposes counts, not arbitrary track lists"
                }
                "gridColumnStart" | "gridColumnSpan" | "gridRowStart" | "gridRowSpan" => {
                    "arbitrary grid placement is not solid in the GPUI fixture path"
                }
                "transform" | "transformOriginX" | "transformOriginY" => {
                    "element paint transforms have no public GPUI style API"
                }
                "isolation" => "GPUI has no explicit stacking-context isolation style",
                "fontOpticalSize" => "GPUI font features do not expose optical sizing",
                "lineSpacing" => "GPUI exposes line height, not independent line spacing",
                "zoom" => {
                    "shared-layout geometry is scaled, but zoom-aware paint lengths are not implemented"
                }
                "textDecorationColor" | "textDecorationStyle" | "textDecorationThickness" => {
                    "the modeled decoration detail mapping is not implemented in the GPUI text path"
                }
                "textUnderlineOffset" | "textUnderlinePosition" => {
                    "GPUI text styles have no underline offset or position control"
                }
                "textDecorationSkipInk" => "GPUI text styles have no skip-ink control",
                _ => "no native GPUI API",
            };
            if decoration_detail_relevant(property, decoration_line) {
                issues.push(unsupported(property, reason));
            }
        }
    }

    for (property, value) in values {
        if !used.contains(property.as_str()) {
            if css_paint_noop(property, value) || simple_style_shows_nothing(values, property) {
                continue;
            }
            let reason = text_limits::reason(property)
                .or_else(|| placement_limits::reason(property))
                .or_else(|| effect_limits::reason(property))
                .unwrap_or("no native GPUI API");
            issues.push(unsupported(property, reason));
        }
    }
    (element, issues)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DisplayKind {
    Block,
    Flex,
    Grid,
    None,
    Inline,
    InlineBlock,
    InlineAtomic,
    Unsupported,
}

fn ua_display(tag: &str) -> DisplayKind {
    let tag = tag.to_ascii_lowercase();
    match tag.as_str() {
        "address" | "article" | "aside" | "blockquote" | "body" | "dd" | "details" | "dialog"
        | "div" | "dl" | "dt" | "fieldset" | "figcaption" | "figure" | "footer" | "form" | "h1"
        | "h2" | "h3" | "h4" | "h5" | "h6" | "header" | "hgroup" | "hr" | "html" | "legend"
        | "li" | "main" | "nav" | "ol" | "p" | "pre" | "section" | "summary" | "ul" => {
            DisplayKind::Block
        }
        "input" | "select" | "textarea" | "button" | "img" | "video" | "canvas" | "iframe"
        | "object" | "embed" => DisplayKind::InlineBlock,
        _ => DisplayKind::Inline,
    }
}

fn display_kind(node: &Value, values: &BTreeMap<String, RValue>) -> DisplayKind {
    if let Some(RValue::Keyword(keyword)) = values.get("display") {
        return match keyword.as_str() {
            "block" => DisplayKind::Block,
            "flex" => DisplayKind::Flex,
            "grid" => DisplayKind::Grid,
            "none" => DisplayKind::None,
            "inline" => DisplayKind::Inline,
            "inline-block" => DisplayKind::InlineBlock,
            "inline-flex" | "inline-grid" => DisplayKind::InlineAtomic,
            _ => DisplayKind::Unsupported,
        };
    }
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    ua_display(tag)
}

fn zero_length(value: Option<&RValue>) -> bool {
    match value {
        None => true,
        Some(RValue::Length(LengthValue::Px(px))) => *px == 0.0,
        Some(RValue::Length(LengthValue::Fraction(fraction))) => *fraction == 0.0,
        Some(RValue::Number(number)) => *number == 0.0,
        _ => false,
    }
}

fn inline_box_exactly_flat(computed: &ComputedStyle) -> Result<(), String> {
    for property in &computed.declared {
        match property.as_str() {
            "display" | "color" | "fontFamily" | "fontSize" | "fontStyle" | "fontWeight"
            | "lineHeight" | "textDecorationLine" | "whiteSpace" | "width" | "height"
            | "minWidth" | "maxWidth" | "minHeight" | "maxHeight" | "grow" | "shrink"
            | "flexBasis" | "order" | "borderCollapse" | "writingDirection" => {}
            "background" => {
                if matches!(computed.values.get("background"), Some(RValue::Color(color)) if color & 0xff != 0)
                {
                    return Err(
                        "inline element backgrounds cannot be represented exactly by GPUI text-run backgrounds"
                            .to_owned(),
                    );
                }
            }
            "opacity" => {
                if !matches!(computed.values.get("opacity"), Some(RValue::Number(number)) if *number == 1.0)
                {
                    return Err("inline opacity has no text-run equivalent".to_owned());
                }
            }
            "position" => {
                let static_position = match computed.values.get("position") {
                    None => true,
                    Some(RValue::Keyword(keyword)) => keyword == "static",
                    _ => false,
                };
                if !static_position {
                    return Err("positioned inline layout has no native GPUI API".to_owned());
                }
            }
            "verticalAlign" => {
                let baseline = match computed.values.get("verticalAlign") {
                    None => true,
                    Some(RValue::Keyword(keyword)) => keyword == "baseline",
                    _ => false,
                };
                if !baseline {
                    return Err("non-baseline inline alignment has no native GPUI API".to_owned());
                }
            }
            "paddingTop" | "paddingBottom" | "paddingStart" | "paddingEnd" | "marginTop"
            | "marginBottom" | "marginStart" | "marginEnd" | "borderWidth" | "borderTopWidth"
            | "borderRightWidth" | "borderBottomWidth" | "borderLeftWidth" => {
                if !zero_length(computed.values.get(property)) {
                    return Err(format!(
                        "inline layout with nonzero {property} has no native GPUI text-run equivalent"
                    ));
                }
            }
            "borderColor" | "borderTopColor" | "borderRightColor" | "borderBottomColor"
            | "borderLeftColor" | "borderStyle" | "borderTopStyle" | "borderRightStyle"
            | "borderBottomStyle" | "borderLeftStyle" => {}
            "letterSpacing" | "wordSpacing" | "textShadow" | "textTransform" | "backgroundClip"
            | "captionSide" | "listStyleImage" => {
                let noop = computed
                    .values
                    .get(property)
                    .is_some_and(|value| css_paint_noop(property, value));
                if !noop {
                    return Err(format!(
                        "inline layout with {property} has no native GPUI text-run equivalent"
                    ));
                }
            }
            _ => {
                return Err(format!(
                    "inline layout with {property} has no native GPUI text-run equivalent"
                ));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct InlineLeaf {
    start: usize,
    end: usize,
    values: BTreeMap<String, RValue>,
}

#[derive(Clone, Debug)]
struct InlineRange {
    id: String,
    start: usize,
    end: usize,
    issues: Vec<RenderIssue>,
}

#[derive(Default, Debug)]
struct InlineAccumulator {
    text: String,
    leaves: Vec<InlineLeaf>,
    ranges: Vec<InlineRange>,
}

fn flatten_inline_node(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    accumulator: &mut InlineAccumulator,
    depth: usize,
) -> Result<(), String> {
    if depth > 32 {
        return Err("inline element nesting is deeper than the renderer bound".to_owned());
    }
    match node.get("kind").and_then(Value::as_str) {
        Some("text") => {
            let text = text_content(node).map_err(|error| error.to_owned())?;
            let start = accumulator.text.len();
            accumulator.text.push_str(&text);
            let end = accumulator.text.len();
            if end > start {
                accumulator.leaves.push(InlineLeaf {
                    start,
                    end,
                    values: parent_values.clone(),
                });
            }
            Ok(())
        }
        Some("element") => {
            let mut computed = compute_style(node, parent_values, tokens, env);
            apply_ua_defaults(node, &mut computed);
            if display_kind(node, &computed.values) != DisplayKind::Inline {
                return Err("element is not inline".to_owned());
            }
            inline_box_exactly_flat(&computed)?;
            let start = accumulator.text.len();
            let mut child_count = 0;
            for child in drawn_children(node) {
                child_count += 1;
                flatten_inline_node(child, &computed.values, tokens, env, accumulator, depth + 1)?;
            }
            if child_count == 0 {
                return Err("empty inline element has no inline text content".to_owned());
            }
            let end = accumulator.text.len();
            if let Some(id) = node.get("id").and_then(Value::as_str) {
                accumulator.ranges.push(InlineRange {
                    id: id.to_owned(),
                    start,
                    end,
                    issues: computed.issues,
                });
            }
            Ok(())
        }
        _ => Err("node is not inline text".to_owned()),
    }
}

fn whitespace_exactly_representable(text: &str) -> bool {
    !text.chars().any(|ch| matches!(ch, '\n' | '\r' | '\t'))
        && !text.contains("  ")
        && !text.starts_with(' ')
        && !text.ends_with(' ')
}

fn inline_metrics_equal(left: &BTreeMap<String, RValue>, right: &BTreeMap<String, RValue>) -> bool {
    ["fontSize", "lineHeight", "whiteSpace"]
        .iter()
        .all(|property| left.get(*property) == right.get(*property))
}

fn inline_candidate(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> bool {
    match node.get("kind").and_then(Value::as_str) {
        Some("text") => text_content(node).is_ok(),
        Some("element") => {
            let mut computed = compute_style(node, parent_values, tokens, env);
            apply_ua_defaults(node, &mut computed);
            display_kind(node, &computed.values) == DisplayKind::Inline
        }
        _ => false,
    }
}

fn inline_group(
    children: &[Value],
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> Result<InlineAccumulator, String> {
    let mut accumulator = InlineAccumulator::default();
    for child in children {
        match child.get("kind").and_then(Value::as_str) {
            Some("text") => {}
            Some("element") => {
                let mut computed = compute_style(child, parent_values, tokens, env);
                apply_ua_defaults(child, &mut computed);
                if display_kind(child, &computed.values) != DisplayKind::Inline {
                    return Err(
                        "inline sequence contains a non-inline or exactly unsupported node"
                            .to_owned(),
                    );
                }
            }
            _ => {
                return Err(
                    "inline sequence contains a non-inline or exactly unsupported node".to_owned(),
                );
            }
        }
    }
    for child in children {
        flatten_inline_node(child, parent_values, tokens, env, &mut accumulator, 0)?;
    }
    if accumulator.text.is_empty() {
        return Err("inline sequence has no text content".to_owned());
    }
    if !whitespace_exactly_representable(&accumulator.text) {
        return Err(
            "CSS whitespace collapsing across inline runs has no exact GPUI text-run implementation"
                .to_owned(),
        );
    }
    if accumulator
        .leaves
        .iter()
        .any(|leaf| !inline_metrics_equal(&leaf.values, parent_values))
    {
        return Err(
            "inline runs with different font sizes, line heights or whitespace modes have no exact GPUI text element"
                .to_owned(),
        );
    }
    Ok(accumulator)
}

fn inline_font(values: &BTreeMap<String, RValue>) -> Font {
    let family = values
        .get("fontFamily")
        .and_then(|value| match value {
            RValue::Keyword(families) => Some(families.clone()),
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        })
        .and_then(|families| {
            families
                .split(',')
                .map(|family| {
                    family
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_owned()
                })
                .find(|family| !family.is_empty())
        })
        .unwrap_or_else(|| ".SystemUIFont".to_owned());
    Font {
        family: family.into(),
        features: Default::default(),
        fallbacks: None,
        weight: values
            .get("fontWeight")
            .and_then(|value| match value {
                RValue::Number(weight) => Some(FontWeight(*weight as f32)),
                RValue::Length(_)
                | RValue::Color(_)
                | RValue::Keyword(_)
                | RValue::Tracks(_)
                | RValue::Transforms(_)
                | RValue::Position(_)
                | RValue::Image(_)
                | RValue::TextShadows(_)
                | RValue::FillLayers(_)
                | RValue::NineSlice(_) => None,
            })
            .unwrap_or_default(),
        style: match values.get("fontStyle") {
            Some(RValue::Keyword(keyword)) if keyword == "italic" => FontStyle::Italic,
            _ => FontStyle::Normal,
        },
    }
}

fn inline_text_run(values: &BTreeMap<String, RValue>, len: usize) -> TextRun {
    let color = values
        .get("color")
        .and_then(|value| match value {
            RValue::Color(color) => Some(hsla(*color)),
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        })
        .unwrap_or_else(|| hsla(0x000000ff));
    let decoration = values.get("textDecorationLine");
    TextRun {
        len,
        font: inline_font(values),
        color,
        background_color: None,
        underline: if matches!(decoration, Some(RValue::Keyword(keyword)) if keyword == "underline")
        {
            Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(color),
                wavy: false,
            })
        } else {
            None
        },
        strikethrough: if matches!(decoration, Some(RValue::Keyword(keyword)) if keyword == "line-through")
        {
            Some(StrikethroughStyle {
                thickness: px(1.0),
                color: Some(color),
            })
        } else {
            None
        },
    }
}

pub struct InlineRunsElement {
    child: Option<gpui::AnyElement>,
    layout: TextLayout,
    text: String,
    ranges: Vec<InlineRange>,
    recorder: Option<BoundsRecorder>,
}

impl InlineRunsElement {
    fn new(accumulator: InlineAccumulator, recorder: Option<&BoundsRecorder>) -> Self {
        let text = accumulator.text.clone();
        let mut runs = Vec::new();
        let mut covered = 0usize;
        for leaf in &accumulator.leaves {
            if leaf.start > covered {
                return Self::invalid_inline_runs();
            }
            if leaf.end > leaf.start {
                runs.push(inline_text_run(&leaf.values, leaf.end - leaf.start));
                covered = leaf.end;
            }
        }
        if covered != text.len() {
            return Self::invalid_inline_runs();
        }
        let styled = StyledText::new(text.clone()).with_runs(runs);
        let layout = styled.layout().clone();
        Self {
            child: Some(styled.into_any_element()),
            layout,
            text,
            ranges: accumulator.ranges,
            recorder: recorder.cloned(),
        }
    }

    fn invalid_inline_runs() -> Self {
        let styled = StyledText::new("unrenderable: inconsistent inline text runs");
        let layout = styled.layout().clone();
        Self {
            child: Some(styled.into_any_element()),
            layout,
            text: "unrenderable: inconsistent inline text runs".to_owned(),
            ranges: Vec::new(),
            recorder: None,
        }
    }

    fn visual_line_widths(
        &self,
        text_bounds: Bounds<Pixels>,
        line_height: f32,
    ) -> BTreeMap<i32, f32> {
        let mut widths: BTreeMap<i32, (f32, f32)> = BTreeMap::new();
        let mut indexes: Vec<usize> = self.text.char_indices().map(|(index, _)| index).collect();
        indexes.push(self.text.len());
        for index in indexes {
            let Some(position) = self.layout.position_for_index(index) else {
                continue;
            };
            let local_y = f32::from(position.y) - f32::from(text_bounds.origin.y);
            let line = (local_y / line_height).round() as i32;
            let x = f32::from(position.x);
            let entry = widths.entry(line).or_insert((x, x));
            entry.0 = entry.0.min(x);
            entry.1 = entry.1.max(x);
        }
        widths
            .into_iter()
            .map(|(line, (min_x, max_x))| (line, max_x - min_x))
            .collect()
    }

    fn inline_range_bounds(
        &self,
        range: &InlineRange,
        text_align: TextAlign,
    ) -> Option<Bounds<Pixels>> {
        if range.start >= range.end {
            return None;
        }
        let line_height = self.layout.line_height();
        let line_height_f32 = f32::from(line_height);
        if line_height_f32 <= 0.0 {
            return None;
        }
        let text_bounds = self.layout.bounds();
        let container_width = f32::from(text_bounds.size.width);
        let line_widths = self.visual_line_widths(text_bounds, line_height_f32);
        let mut indexes: Vec<usize> = self
            .text
            .char_indices()
            .map(|(index, _)| index)
            .filter(|index| *index > range.start && *index < range.end)
            .collect();
        indexes.push(range.start);
        indexes.push(range.end);
        indexes.sort_unstable();
        indexes.dedup();
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for index in indexes {
            let Some(position) = self.layout.position_for_index(index) else {
                continue;
            };
            let local_y = f32::from(position.y) - f32::from(text_bounds.origin.y);
            let line = (local_y / line_height_f32).round() as i32;
            let line_width = line_widths.get(&line).copied().unwrap_or(0.0);
            let available = (container_width - line_width).max(0.0);
            let offset = match text_align {
                TextAlign::Center => available / 2.0,
                TextAlign::Right => available,
                _ => 0.0,
            };
            let x = f32::from(position.x) + offset;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(f32::from(position.y));
            max_y = max_y.max(f32::from(position.y));
        }
        if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
            return None;
        }
        Some(Bounds {
            origin: point(px(min_x), px(min_y)),
            size: size(
                px((max_x - min_x).max(0.0)),
                px(max_y - min_y + line_height_f32),
            ),
        })
    }
}

impl Element for InlineRunsElement {
    type RequestLayoutState = gpui::AnyElement;
    type PrepaintState = Vec<(Bounds<Pixels>, LabelPrepaint)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("inline child requested twice");
        let layout_id = child.request_layout(window, cx);
        (layout_id, child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        child.prepaint(window, cx);
        let mut labels = Vec::new();
        if let Some(recorder) = &self.recorder {
            for range in &self.ranges {
                if let Some(bounds) =
                    self.inline_range_bounds(range, window.text_style().text_align)
                {
                    recorder.record(&range.id, bounds);
                    if !range.issues.is_empty()
                        && let Some(label) = prepare_label(range.issues.len(), bounds, window)
                    {
                        labels.push((bounds, label));
                    }
                }
            }
        } else {
            for range in &self.ranges {
                if !range.issues.is_empty()
                    && let Some(bounds) =
                        self.inline_range_bounds(range, window.text_style().text_align)
                    && let Some(label) = prepare_label(range.issues.len(), bounds, window)
                {
                    labels.push((bounds, label));
                }
            }
        }
        labels
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        labels: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
        for (bounds, label) in labels {
            window.paint_quad(outline(
                bounds.dilate(px(1.0)),
                hsla(0xd97706ff),
                BorderStyle::Dashed,
            ));
            paint_label(label, window, cx);
        }
    }
}

struct PlaceholderTooltip {
    reason: String,
    dark: bool,
}

impl Render for PlaceholderTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_2()
            .max_w(px(320.0))
            .bg(hsla(if self.dark { 0x171717ff } else { 0xffffffff }))
            .text_color(hsla(if self.dark { 0xd4d4d4ff } else { 0x404040ff }))
            .text_size(px(11.0))
            .border_1()
            .border_color(hsla(if self.dark { 0x707070ff } else { 0x737373ff }))
            .child(self.reason.clone())
    }
}

struct PlaceholderTextPrepaint {
    line: WrappedLine,
    line_height: Pixels,
    width: Pixels,
}

fn shaped_placeholder_text(
    text: &str,
    color: u32,
    font_size: Pixels,
    line_height: Pixels,
    max_width: Pixels,
    window: &mut Window,
) -> Option<PlaceholderTextPrepaint> {
    let run = |len: usize| TextRun {
        len,
        font: Font {
            family: "Menlo".into(),
            features: Default::default(),
            fallbacks: None,
            weight: FontWeight::default(),
            style: FontStyle::default(),
        },
        color: hsla(color),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shape = |candidate: String| {
        let len = candidate.len();
        window
            .text_system()
            .shape_text(
                SharedString::from(candidate),
                font_size,
                &[run(len)],
                None,
                Some(1),
            )
            .ok()
            .and_then(|mut lines| lines.pop())
    };
    let mut line = shape(text.to_owned())?;
    let mut width = line.size(line_height).width;
    if width <= max_width {
        return Some(PlaceholderTextPrepaint {
            line,
            line_height,
            width,
        });
    }
    let mut chars = text.chars().count();
    while chars > 0 {
        chars -= 1;
        let candidate = format!("{}…", text.chars().take(chars).collect::<String>());
        line = shape(candidate)?;
        width = line.size(line_height).width;
        if width <= max_width {
            break;
        }
    }
    Some(PlaceholderTextPrepaint {
        line,
        line_height,
        width,
    })
}

fn placeholder_content_overlay(subject: String, reason: String, ink: u32) -> gpui::AnyElement {
    let natural_reason = reason.clone();
    let mut canvas = gpui::canvas(
        move |bounds, window, _cx| {
            let font_size = px(11.0);
            let line_height = px(15.0);
            let horizontal_chrome = px(17.0);
            let available = (bounds.size.width - horizontal_chrome).max(px(0.0));
            let shaped =
                shaped_placeholder_text(&subject, ink, font_size, line_height, available, window)?;
            let natural_reason = shaped_placeholder_text(
                &natural_reason,
                ink,
                font_size,
                line_height,
                px(10000.0),
                window,
            )
            .map(|text| text.width)
            .unwrap_or(px(0.0));
            let stretched = bounds.size.width > natural_reason + px(18.0);
            let content_width = shaped.width + horizontal_chrome;
            let x = if stretched {
                bounds.origin.x + (bounds.size.width - content_width) / 2.0
            } else {
                bounds.origin.x + px(4.0)
            };
            Some((shaped, x, bounds))
        },
        move |bounds, prepared, window, cx| {
            let Some((shaped, x, measured_bounds)) = prepared else {
                return;
            };
            let _ = bounds;
            let line_height = shaped.line_height;
            let y = measured_bounds.origin.y + (measured_bounds.size.height - line_height) / 2.0;
            let glyph_size = px(12.0);
            let glyph_bounds = Bounds {
                origin: point(
                    x,
                    measured_bounds.origin.y + (measured_bounds.size.height - glyph_size) / 2.0,
                ),
                size: size(glyph_size, glyph_size),
            };
            let mut glyph = fill(glyph_bounds, hsla(0x00000000));
            glyph.border_color = hsla(ink);
            glyph.border_widths = gpui::Edges::all(px(1.0));
            glyph.border_style = BorderStyle::Dashed;
            glyph.corner_radii = gpui::Corners::all(px(6.0));
            window.paint_quad(glyph);
            if let Some(question) =
                shaped_placeholder_text("?", ink, px(9.0), px(12.0), px(12.0), window)
            {
                let question_x = glyph_bounds.origin.x + (glyph_size - question.width) / 2.0;
                let _ = question.line.paint(
                    point(question_x, glyph_bounds.origin.y),
                    px(12.0),
                    TextAlign::Left,
                    Some(glyph_bounds),
                    window,
                    cx,
                );
            }
            let text_x = x + px(15.0);
            let _ = shaped.line.paint(
                point(text_x, y),
                line_height,
                TextAlign::Left,
                Some(measured_bounds),
                window,
                cx,
            );
        },
    );
    canvas.style().position = Some(Position::Absolute);
    canvas.style().inset.top = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().inset.right = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().inset.bottom = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().inset.left = Some(gpui_length(LengthValue::Px(0.0)));
    canvas.style().overflow.x = Some(Overflow::Hidden);
    canvas.style().overflow.y = Some(Overflow::Hidden);
    canvas.into_any_element()
}

fn placeholder_element(reason: &str, subject: &str, env: &RenderEnv) -> gpui::Stateful<gpui::Div> {
    let dark = env.color_scheme == "dark";
    let ink = if dark { 0xd4d4d4ff } else { 0x525252ff };
    let border = if dark { 0x707070ff } else { 0x737373ff };
    let fill_color = if dark { 0x242424ff } else { 0xf5f5f5ff };
    let hidden_reason = div()
        .col_start(1)
        .row_start(1)
        .text_color(hsla(0x00000000))
        .child(reason.to_owned());
    let tooltip_reason = reason.to_owned();
    let mut element = div()
        .id(SharedString::from(format!(
            "placeholder-{subject}-{reason}"
        )))
        .grid()
        .grid_cols(1)
        .font(Font {
            family: "Menlo".into(),
            features: Default::default(),
            fallbacks: None,
            weight: FontWeight::default(),
            style: FontStyle::default(),
        })
        .line_height(relative(1.4))
        .bg(hsla(fill_color))
        .text_color(hsla(ink))
        .text_size(px(11.0))
        .border_1()
        .border_dashed()
        .border_color(hsla(border))
        .child(hidden_reason)
        .child(placeholder_content_overlay(
            subject.to_owned(),
            reason.to_owned(),
            ink,
        ))
        .tooltip(move |_, cx| {
            cx.new(|_| PlaceholderTooltip {
                reason: tooltip_reason.clone(),
                dark,
            })
            .into()
        });

    element.style().max_size.width = Some(gpui_length(LengthValue::Fraction(1.0)));
    element.style().padding.top = Some(px(1.0).into());
    element.style().padding.bottom = Some(px(1.0).into());
    element.style().padding.left = Some(px(4.0).into());
    element.style().padding.right = Some(px(4.0).into());
    element.style().corner_radii.top_left = Some(px(3.0).into());
    element.style().corner_radii.top_right = Some(px(3.0).into());
    element.style().corner_radii.bottom_right = Some(px(3.0).into());
    element.style().corner_radii.bottom_left = Some(px(3.0).into());
    element
}

fn text_content(node: &Value) -> Result<String, String> {
    let mut out = String::new();
    let mut unresolved = Vec::new();
    for part in node
        .get("parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match eval_expr(part) {
            Some(Value::String(text)) => out.push_str(&text),
            Some(Value::Number(number)) => out.push_str(&number.to_string()),
            Some(Value::Bool(value)) => out.push_str(if value { "true" } else { "false" }),
            _ => unresolved.push(
                part.get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_owned(),
            ),
        }
    }
    if unresolved.is_empty() {
        Ok(out)
    } else {
        Err(format!("opaque text ({})", unresolved.join(", ")))
    }
}

fn string_prop(node: &Value, name: &str) -> Option<String> {
    match literal_prop(node, name)? {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

fn proven_image_path(node: &Value, env: &RenderEnv) -> Option<PathBuf> {
    const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
    let valid_file = |path: PathBuf| {
        let metadata = std::fs::metadata(&path).ok()?;
        (metadata.is_file() && metadata.len() <= MAX_IMAGE_BYTES).then_some(path)
    };
    if let Some(asset) = string_prop(node, "assetSrc")
        && asset.starts_with("asset-")
        && !asset.contains('/')
        && !asset.contains('\\')
        && let Some(dir) = &env.asset_dir
    {
        return valid_file(dir.join(asset));
    }
    let src = string_prop(node, "src")?;
    if let Some(file) = src.strip_prefix("file://") {
        return valid_file(PathBuf::from(file));
    }
    let path = PathBuf::from(&src);
    if path.is_absolute() {
        return valid_file(path);
    }
    None
}

pub(crate) fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn svg_attr_name(name: &str) -> Option<String> {
    Some(match name {
        "xlinkHref" | "xlink:href" => "href".into(),
        "style" | "xmlns" | "xmlns:xlink" | "className" | "onClick" | "onPointerDown"
        | "onMouseDown" => return None,
        _ => dui_layout::svg_attribute_name(name),
    })
}

/// The typed vector style of one declaration on an inline SVG element.
fn svg_declaration(
    tag: &str,
    declaration: &Value,
    font_size: f64,
    env: &RenderEnv,
) -> Option<dui_layout::SvgStyle> {
    use serde::Deserialize;
    let property =
        dui_core::source_model::StyleProperty::deserialize(declaration.get("property")?).ok()?;
    let mut value = declaration.get("value")?;
    // A token carries the value it resolved to.
    while value["kind"] == "token" {
        value = value.get("resolved")?;
    }
    // The rasterizer inherits from the elements above, attributes included.
    if value["kind"] == "keyword" && value["value"] == "inherit" {
        return Some(dui_layout::SvgStyle::Inert);
    }
    let value = dui_core::source_model::StyleValue::deserialize(value).ok()?;
    dui_layout::svg_style(tag, property, &value, |length| {
        dui_layout::paint_length_px(
            length,
            dui_layout::Size2 {
                width: env.width.into(),
                height: env.height.into(),
            },
            env.root_font_size.into(),
            env.font_scale.into(),
            Some(font_size),
        )
    })
}

/// The SVG attribute a style becomes on this element.
fn svg_attribute_of(node: &Value, property: &str) -> Option<&'static str> {
    use dui_core::source_model::{StyleProperty, StyleValue};
    use serde::Deserialize;
    let property = StyleProperty::deserialize(serde::de::value::StrDeserializer::<
        serde::de::value::Error,
    >::new(property))
    .ok()?;
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    // A paint takes `none`, a length `auto` and the others a number.
    [
        StyleValue::Keyword {
            value: "none".into(),
        },
        StyleValue::Keyword {
            value: "auto".into(),
        },
        StyleValue::Number { value: 0.0 },
    ]
    .iter()
    .find_map(
        |value| match dui_layout::svg_style(tag, property, value, |_| None)? {
            dui_layout::SvgStyle::Attribute(name, _) => Some(name),
            dui_layout::SvgStyle::Inert | dui_layout::SvgStyle::Unsupported(_) => None,
        },
    )
}

/// Winning declarations of a vector element in this environment, with the font size its
/// own `em` lengths use.
fn svg_declarations<'a>(node: &'a Value, env: &RenderEnv) -> (Vec<&'a Value>, f64) {
    let declarations: Vec<&Value> = node["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|declaration| condition_applies(declaration.get("when"), env))
        .collect();
    let font_size = declarations
        .iter()
        .rev()
        .find(|declaration| {
            declaration["property"] == "fontSize" && declaration["value"]["unit"] == "px"
        })
        .and_then(|declaration| declaration["value"]["value"].as_f64())
        .unwrap_or(env.root_font_size.into());
    (declarations, font_size)
}

fn svg_dom_id(node: &Value) -> Option<String> {
    if let Some(id) = literal_prop(node, "id").and_then(|value| match value {
        Value::String(text) if !text.is_empty() => Some(text),
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)
        | Value::Object(_) => None,
    }) {
        return Some(id);
    }
    let id = node.get("id").and_then(Value::as_str)?;
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    Some(format!("dui-svg-{:x}", hasher.finish()))
}

/// The nodes an element draws inside itself, in order: its generated `before` box, its
/// children and its generated `after` box, then the `firstLetter` and `firstLine` style
/// boxes. Layout places the first letter inside the first line; the first line generates
/// no box. Both inherit from the element.
fn drawn_children(node: &Value) -> impl Iterator<Item = &Value> {
    // The content of these is a fallback that is never shown (HTML §4.10.13, §4.10.14).
    let fallback = node.get("tag").and_then(Value::as_str).is_some_and(|tag| {
        !matches!(tag, "select" | "textarea") && dui_core::source_model::shows_no_children(tag)
    });
    let generated = |side: &str| node.get("generatedBoxes").and_then(|boxes| boxes.get(side));
    generated("before")
        .into_iter()
        .chain(
            node.get("children")
                .and_then(Value::as_array)
                .into_iter()
                .filter(move |_| !fallback)
                .flatten(),
        )
        .chain(generated("after"))
        .chain(generated("firstLetter"))
        .chain(generated("firstLine"))
}

fn collect_svg_model_ids(node: &Value, out: &mut Vec<(String, String)>) {
    if let (Some(id), Some(dom_id)) = (node.get("id").and_then(Value::as_str), svg_dom_id(node)) {
        out.push((id.to_owned(), dom_id));
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect_svg_model_ids(child, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn serialize_svg_node(
    node: &Value,
    out: &mut String,
    depth: usize,
    env: &RenderEnv,
    text_parent: bool,
    color: Option<u32>,
    walk: &mut inline_svg::SvgWalk,
    scope: inline_svg::SvgScope,
) -> Result<(), String> {
    if depth > 32 {
        return Err("inline SVG nesting is deeper than the renderer bound".to_owned());
    }
    if node.get("kind").and_then(Value::as_str) == Some("text") {
        let text = text_content(node).map_err(|error| error.to_owned())?;
        if text_parent {
            out.push_str(&xml_escape(&text));
            return Ok(());
        }
        if text.trim().is_empty() {
            return Ok(());
        }
        return Err("inline SVG text is not supported by the exact serializer".to_owned());
    }
    if node.get("kind").and_then(Value::as_str) != Some("element") {
        return Err("inline SVG contains a non-element node".to_owned());
    }
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if inline_svg::inert_node(node, tag) {
        return Ok(());
    }
    if tag == "style" {
        return Err("an SVG style sheet the cascade has not read is not drawn".to_owned());
    }
    if !dui_layout::is_svg_content_tag(tag) {
        return Err(format!(
            "inline SVG element {tag} is not supported by the exact serializer"
        ));
    }
    // usvg would turn an unresolved custom property into a black stop. Leave
    // this paint server unavailable, preserving the reference and other shapes.
    if matches!(tag, "linearGradient" | "radialGradient")
        && node["children"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|child| {
                child["tag"] == "stop"
                    && !svg_declarations(child, env).0.iter().any(|declaration| {
                        declaration["property"] == "gradientStopColor"
                            && declaration["value"]["kind"] == "color"
                    })
                    && ["stop-color", "stopColor"].iter().any(|key| {
                        literal_prop(child, key).is_some_and(|v| {
                            v.as_str()
                                .is_some_and(|s| s.to_ascii_lowercase().contains("var("))
                        })
                    })
            })
    {
        return Ok(());
    }
    let (declarations, font_size) = svg_declarations(node, env);
    // Chrome treats a reference to a resource that is `display: none` as missing, while
    // the rasterizer would still use it, so the resource is left out.
    if depth > 0 && inline_svg::hidden_resource(tag, &declarations) {
        return Ok(());
    }
    let mut attrs = BTreeMap::new();
    if let Some(props) = node.get("props").and_then(Value::as_object) {
        for (name, expr) in props {
            let Some(attr) = svg_attr_name(name) else {
                continue;
            };
            if attr.starts_with("on") {
                continue;
            }
            let Some(value) = eval_expr(expr) else {
                return Err(format!("inline SVG attribute {name} is unproven"));
            };
            let text = match value {
                Value::String(text) => text,
                Value::Number(number) => number.to_string(),
                Value::Bool(value) => value.to_string(),
                Value::Null | Value::Array(_) | Value::Object(_) => {
                    return Err(format!("inline SVG attribute {name} is not scalar"));
                }
            };
            if !attr
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                || (attr == "href" && !text.starts_with('#'))
            {
                return Err(format!("unsupported inline SVG attribute {name}"));
            }
            // SVG 2 href takes precedence over its legacy xlink alias.
            if name == "href" || !attrs.contains_key(&attr) {
                attrs.insert(attr, text);
            }
        }
    }
    // The executed DOM can set a presentation reference through CSSOM. Keep
    // only literal, local SVG links. Never serialize an arbitrary style sheet
    // or use unresolved declaration text as paint. Typed winners apply below.
    if let Some(Value::Object(style)) = literal_prop(node, "style") {
        for name in [
            "fill",
            "stroke",
            "clip-path",
            "mask",
            "filter",
            "marker-start",
            "marker-mid",
            "marker-end",
        ] {
            let Some(value) = style.get(name).and_then(Value::as_str) else {
                continue;
            };
            let Some(url) = value.trim().strip_prefix("url(") else {
                continue;
            };
            let fragment = url.strip_suffix(')').map(str::trim).unwrap_or_default();
            let id = fragment
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| {
                    fragment
                        .strip_prefix('\'')
                        .and_then(|v| v.strip_suffix('\''))
                })
                .unwrap_or(fragment);
            if !id.starts_with('#')
                || id.len() == 1
                || id.contains(['(', ')', '"', '\''])
                || id.contains(char::is_whitespace)
            {
                return Err(format!("inline SVG {name} requires a local fragment"));
            }
            attrs.insert(name.into(), format!("url({id})"));
        }
    }
    let dom_id = svg_dom_id(node);
    inline_svg::apply_transform(
        inline_svg::SvgElement {
            tag,
            depth,
            declarations: &declarations,
            font_size,
            env,
            scope,
            dom_id: dom_id.as_deref(),
        },
        walk,
        &mut attrs,
    );
    for declaration in declarations.iter().copied() {
        // The box that holds the drawing already paints the root's opacity, and the
        // layout box places and sizes the outermost drawing.
        if depth == 0 && declaration["property"] == "opacity" {
            attrs.remove("opacity");
            continue;
        }
        if depth == 0
            && [
                "width",
                "height",
                "shapeX",
                "shapeY",
                "display",
                "visibility",
            ]
            .iter()
            .any(|property| declaration["property"] == *property)
        {
            continue;
        }
        if declaration["value"]["value"] == "inherit"
            && let Some(property) = declaration["property"].as_str()
            && let Some(name) = svg_attribute_of(node, property)
        {
            attrs.remove(name);
            continue;
        }
        if let Some(dui_layout::SvgStyle::Attribute(name, text)) =
            svg_declaration(tag, declaration, font_size, env)
        {
            attrs.insert(name.into(), text);
        }
    }
    if depth == 0
        && !attrs.contains_key("color")
        && let Some(c) = color
    {
        attrs.insert(
            "color".into(),
            if c & 255 == 255 {
                format!("#{:06x}", c >> 8)
            } else {
                format!("#{c:08x}")
            },
        );
    }
    if depth > 0 {
        inline_svg::overflow_attribute(tag, &declarations, &mut attrs);
    } else if let Some((width, height)) = walk.root_box {
        // The layout box sizes the outermost viewport; the drawing is fitted into it with
        // its `preserveAspectRatio`, as Chrome does (SVG 2 §8.2).
        attrs.insert("width".into(), width.to_string());
        attrs.insert("height".into(), height.to_string());
    }
    let anchor = inline_svg::text_anchor::resolve(tag, &mut attrs, scope.anchor);
    inline_svg::trim_attributes(&declarations, &mut attrs, dom_id.as_deref(), walk);
    let wrapper = if depth > 0 {
        inline_svg::instance_group(tag, &mut attrs, walk)
    } else {
        None
    };
    // After the wrapper took what it draws: the sibling shares the element's own attributes.
    let fixed_stroke = inline_svg::fixed_stroke::split(tag, &mut attrs, dom_id.as_deref(), walk);
    let linear_light = inline_svg::linear_light::inherit(&attrs, scope.linear_light);
    inline_svg::linear_light::record(tag, &attrs, walk);
    if let Some(moved) = &wrapper {
        out.push_str("<g");
        for (attr, text) in moved {
            out.push(' ');
            out.push_str(attr);
            out.push_str("=\"");
            out.push_str(&xml_escape(text));
            out.push('"');
        }
        out.push('>');
    }
    out.push('<');
    out.push_str(tag);
    if depth == 0 {
        out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
        // SVG text inherits the page's font family (SVG 2 §11.2).
        if let Some(family) = walk.root_font_family.as_deref()
            && !attrs.contains_key("font-family")
        {
            out.push_str(" font-family=\"");
            out.push_str(&xml_escape(family));
            out.push('"');
        }
    }
    for (attr, text) in attrs {
        if matches!(
            attr.as_str(),
            "fill"
                | "stroke"
                | "clip-path"
                | "mask"
                | "filter"
                | "marker-start"
                | "marker-mid"
                | "marker-end"
        ) && text.to_ascii_lowercase().contains("url(")
            && !text
                .trim()
                .strip_prefix("url(")
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|s| {
                    let id = s.trim().trim_matches(['\'', '"']);
                    id.starts_with('#') && !id.contains(['(', ')'])
                })
        {
            return Err(format!("inline SVG {attr} requires a local fragment"));
        }
        out.push(' ');
        out.push_str(&attr);
        out.push_str("=\"");
        out.push_str(&xml_escape(&text));
        out.push('"');
    }
    if literal_prop(node, "id").is_none()
        && let Some(dom_id) = svg_dom_id(node)
    {
        out.push_str(" id=\"");
        out.push_str(&xml_escape(&dom_id));
        out.push('"');
    }
    let children = node["children"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if children.is_empty() {
        out.push_str("/>");
        out.push_str(fixed_stroke.as_deref().unwrap_or_default());
        if wrapper.is_some() {
            out.push_str("</g>");
        }
        return Ok(());
    }
    out.push('>');
    let mut child_scope = scope.child(node, tag);
    child_scope.anchor = anchor;
    child_scope.linear_light = linear_light;
    let stops = inline_svg::linear_light::begin(tag, linear_light, walk, out);
    if depth == 0 && svg_viewbox(node).is_none() {
        child_scope.viewport = walk.root_box;
    }
    for child in children {
        let mut part = String::new();
        match serialize_svg_node(
            child,
            &mut part,
            depth + 1,
            env,
            matches!(tag, "text" | "tspan" | "textPath" | "title" | "desc"),
            color,
            walk,
            child_scope,
        ) {
            Ok(()) => out.push_str(&part),
            // Leaving the element out changes nothing else in the drawing.
            Err(error) if inline_svg::may_drop(child_scope, child) => {
                let name = child["tag"].as_str().unwrap_or("text");
                walk.dropped.push(format!("{name}: {error}"));
            }
            Err(error) => return Err(error),
        }
    }
    inline_svg::linear_light::finish(stops, out, walk);
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
    out.push_str(fixed_stroke.as_deref().unwrap_or_default());
    if wrapper.is_some() {
        out.push_str("</g>");
    }
    Ok(())
}

fn serialized_inline_svg(
    node: &Value,
    color: Option<u32>,
    env: &RenderEnv,
) -> Result<String, String> {
    serialized_inline_svg_in_box(node, color, env, (None, None))
}

/// The drawing serialized for a laid-out content box of `root_box` CSS pixels, inheriting
/// the installed font families `root_font_family` from the page.
fn serialized_inline_svg_in_box(
    node: &Value,
    color: Option<u32>,
    env: &RenderEnv,
    (root_box, root_font_family): (Option<(f64, f64)>, Option<String>),
) -> Result<String, String> {
    let mut out = String::new();
    serialize_svg_with(
        node,
        &mut out,
        env,
        color,
        &mut inline_svg::SvgWalk {
            root_box,
            root_font_family,
            ..inline_svg::SvgWalk::default()
        },
    )?;
    Ok(out)
}

/// Serialize a drawing, measuring trimmed outlines on a first pass when there are any.
fn serialize_svg_with(
    node: &Value,
    out: &mut String,
    env: &RenderEnv,
    color: Option<u32>,
    walk: &mut inline_svg::SvgWalk,
) -> Result<(), String> {
    let scope = inline_svg::SvgScope {
        droppable: true,
        viewport: None,
        nested: false,
        anchor: Default::default(),
        linear_light: false,
    };
    serialize_svg_node(node, out, 0, env, false, color, walk, scope)?;
    // A `use` came before the element it instantiates moved its transform.
    if walk.instances.needs_second_pass() {
        out.clear();
        walk.issues.clear();
        walk.dropped.clear();
        walk.trims.clear();
        walk.instances.restart();
        serialize_svg_node(node, out, 0, env, false, color, walk, scope)?;
    }
    if !walk.needs_measuring() {
        return Ok(());
    }
    // The second pass finds every issue of the first one again.
    walk.issues.clear();
    walk.dropped.clear();
    inline_svg::measure(out, walk);
    let measured = std::mem::take(&mut walk.issues);
    out.clear();
    serialize_svg_node(node, out, 0, env, false, color, walk, scope)?;
    walk.issues.extend(measured);
    walk.trims.clear();
    walk.box_requests.clear();
    walk.fixed_strokes.clear();
    Ok(())
}

fn svg_viewbox(node: &Value) -> Option<(f32, f32, f32, f32)> {
    let text = match literal_prop(node, "viewBox")? {
        Value::String(text) => text,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            return None;
        }
    };
    let numbers = text
        .split(|character: char| character.is_whitespace() || character == ',')
        .filter_map(|part| part.parse::<f32>().ok())
        .collect::<Vec<_>>();
    if numbers.len() == 4 && numbers[2] > 0.0 && numbers[3] > 0.0 {
        Some((numbers[0], numbers[1], numbers[2], numbers[3]))
    } else {
        None
    }
}

#[cfg(target_family = "wasm")]
static SVG_FALLBACK: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();

/// Reuse the viewer's downloaded fallback without embedding another copy in WASM.
#[cfg(target_family = "wasm")]
pub fn set_svg_fallback(bytes: &[u8]) {
    SVG_FALLBACK.get_or_init(|| bytes.to_vec());
}

fn svg_options(svg: &str) -> usvg::Options<'static> {
    let mut options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    if svg.contains("<text") {
        static FONTS: std::sync::OnceLock<std::sync::Arc<usvg::fontdb::Database>> =
            std::sync::OnceLock::new();
        options.fontdb = FONTS
            .get_or_init(|| {
                let mut db = usvg::fontdb::Database::new();
                db.load_font_data(damascene_fonts_roboto::ROBOTO_REGULAR.to_vec());
                #[cfg(target_family = "wasm")]
                if let Some(bytes) = SVG_FALLBACK.get() {
                    db.load_font_source(usvg::fontdb::Source::Binary(std::sync::Arc::new(
                        bytes.as_slice(),
                    )));
                }
                #[cfg(not(target_family = "wasm"))]
                db.load_font_source(usvg::fontdb::Source::Binary(std::sync::Arc::new(
                    &include_bytes!("../fonts/DroidSansFallback.ttf")[..],
                )));
                // The platform's own fonts, which the box painter's text uses too, give
                // the glyphs of scripts the bundled fonts lack.
                #[cfg(not(target_family = "wasm"))]
                db.load_system_fonts();
                // Generic families name the fonts the box painter's text uses for them.
                db.set_serif_family(shared::generic_family("serif"));
                db.set_sans_serif_family(shared::generic_family("sans-serif"));
                db.set_monospace_family(shared::generic_family("monospace"));
                std::sync::Arc::new(db)
            })
            .clone();
        options.font_family = shared::generic_family("");
    }
    options
}

fn record_svg_geometry(
    svg: &str,
    model: &Value,
    bounds: Bounds<Pixels>,
    recorder: &BoundsRecorder,
) {
    let Ok(tree) = usvg::Tree::from_str(svg, &svg_options(svg)) else {
        return;
    };
    let mut ids = Vec::new();
    collect_svg_model_ids(model, &mut ids);
    let inverse = tree.root().abs_transform().invert().unwrap_or_default();
    let viewport_width = f32::from(bounds.size.width);
    let viewport_height = f32::from(bounds.size.height);
    let (scale, tx, ty) = if let Some((min_x, min_y, width, height)) = svg_viewbox(model) {
        let scale_x = viewport_width / width;
        let scale_y = viewport_height / height;
        let preserve = literal_prop(model, "preserveAspectRatio")
            .and_then(|value| match value {
                Value::String(text) => Some(text),
                Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::Array(_)
                | Value::Object(_) => None,
            })
            .unwrap_or_else(|| "xMidYMid meet".to_owned());
        if preserve.starts_with("none") {
            (scale_x, -min_x * scale_x, -min_y * scale_y)
        } else {
            let scale = if preserve.contains("slice") {
                scale_x.max(scale_y)
            } else {
                scale_x.min(scale_y)
            };
            let align_x = if preserve.starts_with("xMin") {
                0.0
            } else if preserve.starts_with("xMax") {
                viewport_width - width * scale
            } else {
                (viewport_width - width * scale) / 2.0
            };
            let align_y = if preserve.contains("YMin") {
                0.0
            } else if preserve.contains("YMax") {
                viewport_height - height * scale
            } else {
                (viewport_height - height * scale) / 2.0
            };
            (scale, align_x - min_x * scale, align_y - min_y * scale)
        }
    } else {
        (1.0, 0.0, 0.0)
    };
    for (id, dom_id) in ids {
        if id == model.get("id").and_then(Value::as_str).unwrap_or_default() {
            continue;
        }
        let Some(svg_node) = tree.node_by_id(&dom_id) else {
            continue;
        };
        let canvas_box = svg_node.abs_stroke_bounding_box();
        let Some(raw_box) = canvas_box.transform(inverse) else {
            continue;
        };
        let x = raw_box.x() * scale + tx + f32::from(bounds.origin.x);
        let y = raw_box.y() * scale + ty + f32::from(bounds.origin.y);
        let width = raw_box.width() * scale;
        let height = raw_box.height() * scale;
        if width.is_finite() && height.is_finite() && width >= 0.0 && height >= 0.0 {
            recorder.record(
                &id,
                Bounds {
                    origin: point(px(x), px(y)),
                    size: size(px(width), px(height)),
                },
            );
        }
    }
}

pub struct SvgRecordedElement {
    child: Option<gpui::AnyElement>,
    id: String,
    svg: String,
    model: Value,
    recorder: BoundsRecorder,
}

impl SvgRecordedElement {
    pub fn new(
        child: gpui::AnyElement,
        id: String,
        svg: String,
        model: Value,
        recorder: BoundsRecorder,
    ) -> Self {
        Self {
            child: Some(child),
            id,
            svg,
            model,
            recorder,
        }
    }
}

impl Element for SvgRecordedElement {
    type RequestLayoutState = gpui::AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("SVG child requested twice");
        let layout_id = child.request_layout(window, cx);
        (layout_id, child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        child.prepaint(window, cx);
        self.recorder.record(&self.id, bounds);
        record_svg_geometry(&self.svg, &self.model, bounds, &self.recorder);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

fn inline_svg_file(svg: &str) -> Result<PathBuf, String> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    svg.hash(&mut hasher);
    let path = std::env::temp_dir().join(format!("dui-inline-svg-{:x}.svg", hasher.finish()));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(svg) {
        std::fs::write(&path, svg)
            .map_err(|error| format!("failed to materialize inline SVG: {error}"))?;
    }
    Ok(path)
}

fn render_image_or_svg_node(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    overlay_child: bool,
    recorder: Option<&BoundsRecorder>,
) -> gpui::AnyElement {
    let mut computed = compute_style(node, parent_values, tokens, env);
    apply_ua_defaults(node, &mut computed);
    let (mut styled, unrenderable) = apply_values(div(), &computed.values, env);
    let mut issues = computed.issues.clone();
    issues.extend(unrenderable);
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    let color = computed.values.get("color").and_then(|value| match value {
        RValue::Color(color) => Some(*color),
        RValue::Length(_)
        | RValue::Number(_)
        | RValue::Keyword(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::Position(_)
        | RValue::Image(_)
        | RValue::TextShadows(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_) => None,
    });
    let serialized_svg = if tag == "svg" {
        serialized_inline_svg(node, color, env).ok()
    } else {
        None
    };
    let (source, source_error) = if tag == "img" {
        (
            proven_image_path(node, env),
            "image source is not a proven bounded local asset",
        )
    } else {
        (
            serialized_svg
                .as_deref()
                .and_then(|svg| inline_svg_file(svg).ok()),
            "inline SVG is not exactly serializable from proven scalar facts",
        )
    };
    let rendered = if let Some(path) = source {
        let mut image = gpui::img(path).object_fit(gpui::ObjectFit::Fill);
        *image.style() = styled.style().clone();
        if overlay_child {
            image = image.col_start(1).row_start(1);
        }
        image.into_any_element()
    } else {
        issues.push(unsupported("src", source_error));
        let mut box_element = styled
            .text_color(hsla(0x404040ff))
            .text_size(px(10.0))
            .child(format!("unrenderable: {source_error}"));
        if overlay_child {
            box_element = box_element.col_start(1).row_start(1);
        }
        box_element.into_any_element()
    };
    let rendered = if issues.is_empty() || !env.unresolved_labels {
        rendered
    } else {
        AnnotatedElement::new(rendered, issues).into_any_element()
    };
    if let (Some(recorder), Some(id)) = (recorder, node.get("id").and_then(Value::as_str)) {
        if tag == "svg"
            && let Some(svg) = serialized_svg
        {
            SvgRecordedElement::new(rendered, id.to_owned(), svg, node.clone(), recorder.clone())
                .into_any_element()
        } else {
            RecordedElement::new(rendered, id.to_owned(), recorder.clone()).into_any_element()
        }
    } else {
        rendered
    }
}

fn literal_prop(node: &Value, name: &str) -> Option<Value> {
    eval_expr(node.get("props")?.get(name)?)
}

fn collect_select_options<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match child.get("tag").and_then(Value::as_str) {
            Some("option") => out.push(child),
            Some("optgroup") => collect_select_options(child, out),
            _ => {}
        }
    }
}

fn descendant_text(node: &Value) -> Result<String, String> {
    if node.get("kind").and_then(Value::as_str) == Some("text") {
        return text_content(node);
    }
    let mut out = String::new();
    let mut errors = Vec::new();
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match descendant_text(child) {
            Ok(text) => out.push_str(&text),
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors.join(", "))
    }
}

fn selected_option_text(select: &Value) -> Option<Result<String, String>> {
    let mut options = Vec::new();
    collect_select_options(select, &mut options);
    if options.is_empty() {
        return None;
    }
    let select_value = literal_prop(select, "value").and_then(|value| match value {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    });
    let option_value = |option: &Value| {
        literal_prop(option, "value").and_then(|value| match value {
            Value::String(text) => Some(text),
            Value::Number(number) => Some(number.to_string()),
            Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
        })
    };
    // An attribute without a value is the empty text.
    let set = |option: &Value, name: &str| {
        matches!(
            literal_prop(option, name),
            Some(Value::Bool(true) | Value::String(_))
        )
    };
    let selected = select_value
        .as_deref()
        .and_then(|wanted| {
            options.iter().copied().find(|option| {
                option_value(option).as_deref() == Some(wanted)
                    || descendant_text(option).ok().as_deref() == Some(wanted)
            })
        })
        // The last selected option wins, and without one the first that is not disabled
        // (HTML §4.10.7 "ask for a reset").
        .or_else(|| {
            options
                .iter()
                .copied()
                .rfind(|option| set(option, "selected"))
        })
        .or_else(|| {
            options
                .iter()
                .copied()
                .find(|option| !set(option, "disabled"))
        })
        .or_else(|| options.first().copied())?;
    if let Some(Value::String(label)) = literal_prop(selected, "label")
        && !label.is_empty()
    {
        return Some(Ok(label));
    }
    let text = descendant_text(selected);
    Some(text.map(|text| text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")))
}

fn render_node(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    overlay_child: bool,
    recorder: Option<&BoundsRecorder>,
) -> gpui::AnyElement {
    match node
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("missing")
    {
        "text" => match text_content(node) {
            Ok(text) => {
                let mut container = div().child(text);
                if overlay_child {
                    container = container.col_start(1).row_start(1);
                }
                container.into_any_element()
            }
            Err(reason) => {
                let mut container = placeholder_element(&reason, "text", env);
                if overlay_child {
                    container = container.col_start(1).row_start(1);
                }
                container.into_any_element()
            }
        },
        "placeholder" => placeholder_element(
            node.get("reason")
                .and_then(Value::as_str)
                .unwrap_or("placeholder"),
            node.get("subject")
                .and_then(Value::as_str)
                .filter(|subject| !subject.is_empty())
                .unwrap_or("placeholder"),
            env,
        )
        .into_any_element(),
        "element" | "layer" | "fragment" => {
            if matches!(node.get("kind").and_then(Value::as_str), Some("element"))
                && matches!(node.get("tag").and_then(Value::as_str), Some("img" | "svg"))
            {
                return render_image_or_svg_node(
                    node,
                    parent_values,
                    tokens,
                    env,
                    overlay_child,
                    recorder,
                );
            }
            let mut computed = compute_style(node, parent_values, tokens, env);
            apply_ua_defaults(node, &mut computed);
            let mut element =
                if matches!(node.get("kind").and_then(Value::as_str), Some("fragment")) {
                    div().flex().flex_col()
                } else {
                    div().block()
                };
            let (styled, unrenderable) = apply_values(element, &computed.values, env);
            element = styled;
            if overlay_child {
                element = element.col_start(1).row_start(1);
            }
            let mut issues = computed.issues.clone();
            issues.extend(unrenderable);
            if let Some(RValue::FillLayers(fill_layers)) = computed.values.get("fillLayers") {
                element = element.child(fill_layers_overlay(
                    fill_layers.clone(),
                    computed.values.clone(),
                    env.clone(),
                ));
            } else if let Ok(Some(dot_pattern)) = dot_pattern_spec(&computed.values) {
                element = element.child(dot_pattern_layer(dot_pattern));
            }
            if node.get("tag").and_then(Value::as_str) == Some("select") {
                if let Some(Ok(text)) = selected_option_text(node)
                    && !text.is_empty()
                {
                    element = element.child(text);
                }
            } else {
                let children: Vec<Value> = drawn_children(node).cloned().collect();
                let overlay = computed.values.get("direction").is_some_and(
                    |value| matches!(value, RValue::Keyword(keyword) if keyword == "overlay"),
                );
                let inline_context = display_kind(node, &computed.values) == DisplayKind::Block
                    && !computed.values.contains_key("direction")
                    && !overlay;
                let mut index = 0usize;
                while index < children.len() {
                    if inline_context
                        && inline_candidate(&children[index], &computed.values, tokens, env)
                    {
                        let mut end = index + 1;
                        while end < children.len()
                            && inline_candidate(&children[end], &computed.values, tokens, env)
                        {
                            end += 1;
                        }
                        match inline_group(&children[index..end], &computed.values, tokens, env) {
                            Ok(inline) => {
                                element = element.child(InlineRunsElement::new(inline, recorder));
                            }
                            Err(reason) => {
                                element = element.child(placeholder_element(
                                    &format!("unrenderable: {reason}"),
                                    "inline content",
                                    env,
                                ));
                            }
                        }
                        index = end;
                        continue;
                    }
                    let child_element = render_node(
                        &children[index],
                        &computed.values,
                        tokens,
                        env,
                        overlay,
                        recorder,
                    );
                    element = element.child(child_element);
                    index += 1;
                }
            }
            let rendered = if issues.is_empty() || !env.unresolved_labels {
                element.into_any_element()
            } else {
                AnnotatedElement::new(element.into_any_element(), issues).into_any_element()
            };
            if let (Some(recorder), Some(id)) = (recorder, node.get("id").and_then(Value::as_str))
                && !matches!(node.get("kind").and_then(Value::as_str), Some("fragment"))
            {
                RecordedElement::new(rendered, id.to_owned(), recorder.clone()).into_any_element()
            } else {
                rendered
            }
        }
        kind => placeholder_element(
            &format!("unsupported expanded node kind: {kind}"),
            "node kind",
            env,
        )
        .into_any_element(),
    }
}

fn collect_tokens(model: &Value) -> BTreeMap<String, Value> {
    model
        .get("tokens")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|token| {
            token
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_owned(), token.clone()))
        })
        .collect()
}

fn report_list_marker(
    node: &Value,
    values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    report: &mut RenderReport,
) {
    let Some(marker) = node.get("marker") else {
        return;
    };
    let content = marker.get("content").unwrap_or(&Value::Null);
    let content_kind = content.get("kind").and_then(Value::as_str).unwrap_or("");
    if content_kind == "unresolved" {
        report.push(issue(
            "listMarkerContent",
            "list marker content",
            content
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("list marker content is unresolved"),
            false,
        ));
        return;
    }
    if content_kind == "image" {
        // `dui-layout` places the image; the painter draws its paint as a fill layer's.
        let reason = match content.pointer("/image/paint") {
            Some(paint)
                if fill_layers::is_gradient(paint)
                    || paint.get("kind").and_then(Value::as_str) == Some("image") =>
            {
                fill_layers::paint_reason(paint, env)
            }
            Some(_) => Some("a list marker image is drawn from a gradient or a picture only"),
            None => Some("list marker image has no paint"),
        };
        if let Some(reason) = reason {
            report.push(issue(
                "listMarkerContent",
                "list marker image",
                reason,
                true,
            ));
        }
        return;
    }
    let visible_text = content_kind == "text"
        && content
            .get("text")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty());
    if !visible_text {
        return;
    }
    if let Some(position) = marker.get("position")
        && position.get("kind").and_then(Value::as_str) == Some("unresolved")
    {
        report.push(issue(
            "listMarkerPosition",
            "list marker position",
            position
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("list marker position is unresolved"),
            false,
        ));
    }
    if let Some(font) = marker.get("font") {
        match font.get("kind").and_then(Value::as_str) {
            Some("unresolved") => report.push(issue(
                "listMarkerFont",
                "list marker font",
                font.get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("list marker font is unresolved"),
                false,
            )),
            Some("resolved") => {
                if let Some(letter_spacing) = font.get("letterSpacing") {
                    match resolve_style_value(
                        letter_spacing,
                        "listMarkerLetterSpacing",
                        values,
                        tokens,
                        env,
                        env.root_font_size,
                        env.width,
                        0,
                    ) {
                        Ok(value) if css_paint_noop("letterSpacing", &value) => {}
                        Ok(_) => report.push(issue(
                            "listMarkerLetterSpacing",
                            "list marker letter-spacing",
                            "nonzero marker letter-spacing is unsupported by the GPUI renderer",
                            true,
                        )),
                        Err(error) => report.push(error),
                    }
                }
            }
            _ => report.push(issue(
                "listMarkerFont",
                "list marker font",
                "list marker font evidence is missing or unsupported",
                false,
            )),
        }
    }
    if let Some(color) = marker.get("color") {
        match resolve_style_value(
            color,
            "listMarkerColor",
            values,
            tokens,
            env,
            env.root_font_size,
            env.width,
            0,
        ) {
            Ok(RValue::Color(_)) => {}
            Ok(RValue::Keyword(keyword)) if keyword.eq_ignore_ascii_case("currentcolor") => {}
            Ok(_) => report.push(issue(
                "listMarkerColor",
                "list marker color",
                "list marker color is unsupported by the GPUI renderer",
                true,
            )),
            Err(error) => report.push(error),
        }
    }
}

/// Whether the painter already accounts for `property` on this element without a box
/// style: vector styles are drawn through the SVG rasterizer, and paint nothing on a box
/// outside a drawing.
fn vector_style_handled(node: &Value, property: &str, in_svg: bool, env: &RenderEnv) -> bool {
    use serde::Deserialize;
    let Ok(parsed) =
        dui_core::source_model::StyleProperty::deserialize(serde::de::value::StrDeserializer::<
            serde::de::value::Error,
        >::new(property))
    else {
        return false;
    };
    if !in_svg {
        return dui_layout::only_affects_vectors(parsed);
    }
    let tag = node["tag"].as_str().unwrap_or_default();
    let (declarations, font_size) = svg_declarations(node, env);
    let mut covered = false;
    for declaration in declarations {
        if declaration["property"] != property {
            continue;
        }
        match svg_declaration(tag, declaration, font_size, env) {
            Some(dui_layout::SvgStyle::Attribute(..) | dui_layout::SvgStyle::Inert) => {
                covered = true;
            }
            Some(dui_layout::SvgStyle::Unsupported(_)) | None => return false,
        }
    }
    covered
}

fn collect_report_node(
    shared: bool,
    in_svg: bool,
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    report: &mut RenderReport,
) {
    if matches!(
        node.get("kind").and_then(Value::as_str),
        Some("element" | "layer")
    ) {
        // Layout resolves the units of fonts and query containers for the shared painter.
        let units = if shared {
            ElementUnits::Nominal
        } else {
            ElementUnits::Unknown
        };
        let computed = compute_style_in(node, parent_values, tokens, env, units);
        // CSS Pseudo-Elements 4 §2.2: the first-line style changes only the first line.
        // The painter draws its colour there; everything else would change the line
        // layout, which dui-layout does not do for the first line.
        if node.get("tag").and_then(Value::as_str)
            == Some(dui_core::source_model::GENERATED_FIRST_LINE_TAG)
        {
            for property in &computed.declared {
                // The `background` shorthand resets the clip to its initial value.
                let initial_clip = property == "backgroundClip"
                    && matches!(computed.values.get("backgroundClip"),
                        Some(RValue::Keyword(clip)) if clip == "border-box");
                if property != "color" && !initial_clip {
                    report.push(unsupported(
                        property,
                        "dui-layout lays out the first line with the element's own style; only the first-line color is drawn",
                    ));
                }
            }
            // A value that did not resolve, the colour included, is not drawn.
            for item in computed.issues {
                report.push(item);
            }
            return;
        }
        if shared && let Some(item) = shared::content_limits::issue(node) {
            report.push(item);
        }
        for (name, reason) in shared::drawing::issues(node) {
            report.push(issue("drawing", &name, reason, true));
        }
        if shared && let Some(item) = symbol::issue(node, &computed.values, env) {
            report.push(item);
        }
        if shared && let Some(item) = group_opacity::issue(node, &computed.values) {
            report.push(item);
        }
        for item in &computed.issues {
            if shared
                && (shared::font_values::layout_resolves(node, &item.property)
                    || shared::marker_image::drawn_by_marker(&item.property))
            {
                continue;
            }
            report.push(item.clone());
        }
        report_list_marker(node, &computed.values, tokens, env, report);
        if shared && shared::animated_progress(node, &computed.values) {
            report.push(issue(
                "progressValue",
                "indeterminate progress",
                "an indeterminate progress bar is animated; only its track is painted",
                true,
            ));
        }
        // The shared painter draws some features directly, outside Div's style API.
        let (_, unrenderable) = apply_values(div(), &computed.values, env);
        let in_drawing = in_svg;
        let in_svg = in_svg || node["tag"] == "svg";
        if !in_drawing && node["tag"] == "svg" {
            inline_svg::report(node, env, report);
        }
        let vector = (shared && in_svg).then(|| {
            let style =
                shared::vector_values::style(node, &computed, tokens, env, units, !in_drawing);
            serde_json::json!({"tag": node["tag"], "style": style})
        });
        for item in unrenderable {
            // Inside a drawing, not its root: the SVG serializer draws the transform and
            // reports what it cannot draw.
            if in_drawing && inline_svg::transform_property(&item.property) {
                continue;
            }
            // Group effects the shared painter draws itself, or explains why it cannot.
            match shared
                .then(|| effects::support(node, &computed.values, &item.property, env))
                .flatten()
            {
                Some(Ok(())) => continue,
                Some(Err(reason)) => {
                    report.push(RenderIssue {
                        reason: reason.to_owned(),
                        ..item
                    });
                    continue;
                }
                None => {}
            }
            match shared
                .then(|| shared::support(&computed.values, &item.property, env))
                .flatten()
            {
                Some(Ok(())) => continue,
                Some(Err(reason)) => {
                    report.push(RenderIssue {
                        reason: reason.to_owned(),
                        ..item
                    });
                    continue;
                }
                None => {}
            }
            // The element that declares an inherited style reports it once. A vector style
            // from outside a drawing does nothing before it reaches the drawing.
            let vector_style = shared::vector_values::INHERITED.contains(&item.property.as_str());
            let repeated = (simple_inherited(&item.property) || vector_style)
                && !(vector_style && in_svg && !in_drawing)
                && !computed.declared.contains(item.property.as_str());
            if !(repeated
                || shared && shared::paints_property(&computed.values, &item.property)
                || vector_style_handled(
                    vector.as_ref().unwrap_or(node),
                    &item.property,
                    in_svg,
                    env,
                ))
            {
                report.push(item);
            }
        }
        if shared
            && shared::control_text::is_password(node)
            && computed.declared.contains("textMask")
            && matches!(computed.values.get("textMask"), Some(RValue::Keyword(mask)) if mask == "none")
        {
            report.push(unsupported("textMask", text_limits::PASSWORD));
        }
        // Paint transforms of ancestors reach this element's paint too.
        let outer = shared.then(|| shared::enter_transform(&computed.values, env, report));
        for child in drawn_children(node) {
            collect_report_node(shared, in_svg, child, &computed.values, tokens, env, report);
        }
        if let Some(outer) = outer {
            shared::leave_transform(outer);
        }
    } else {
        for child in node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            collect_report_node(shared, in_svg, child, parent_values, tokens, env, report);
        }
    }
}

fn expanded_root_font_size(model: &Value) -> Option<f32> {
    let length = model.get("documentStyle")?.get("rootFontSize")?;
    if length.get("unit").and_then(Value::as_str) != Some("px") {
        return None;
    }
    length
        .get("value")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value as f32)
}

pub fn proven_document_color_scheme(model: &Value) -> Option<&str> {
    match model.get("documentStyle")?.get("colorScheme")?.as_str()? {
        scheme @ ("light" | "dark") => Some(scheme),
        _ => None,
    }
}

pub fn resolve_document_color_scheme(model: &Value, explicit: Option<&str>) -> (String, bool) {
    if let Some(scheme) = explicit.filter(|scheme| matches!(*scheme, "light" | "dark")) {
        return (scheme.to_owned(), false);
    }
    if let Some(scheme) = proven_document_color_scheme(model) {
        return (scheme.to_owned(), false);
    }
    ("light".to_owned(), true)
}

pub fn render_env_for_model(model: &Value, env: &RenderEnv) -> RenderEnv {
    let mut effective = env.clone();
    effective.root_font_size = expanded_root_font_size(model).unwrap_or(16.0);
    effective
}

fn unproven_root_font_issue() -> RenderIssue {
    issue(
        "rootFontSize",
        "document root font size",
        "Document root font size is unproven; using the visible 16px fallback",
        false,
    )
}

fn unproven_color_scheme_issue() -> RenderIssue {
    issue(
        "colorScheme",
        "document color scheme",
        "Document color scheme is unproven; using the visible light fallback",
        false,
    )
}

fn mark_unproven_color_scheme(mut root: Value) -> Value {
    let Some(object) = root.as_object_mut() else {
        return root;
    };
    let style = object
        .entry("style")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(style) = style.as_array_mut() {
        style.push(json!({
            "property":"colorScheme",
            "value":{
                "kind":"unresolved",
                "text":"document color scheme",
                "reason":"Document color scheme is unproven; using the visible light fallback"
            }
        }));
    }
    root
}

fn mark_unproven_root_font(mut root: Value) -> Value {
    let Some(object) = root.as_object_mut() else {
        return root;
    };
    let style = object
        .entry("style")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(style) = style.as_array_mut() {
        style.push(json!({
            "property":"fontSize",
            "value":{
                "kind":"unresolved",
                "text":"document root font size",
                "reason":"Document root font size is unproven; using the visible 16px fallback"
            }
        }));
    }
    root
}

pub fn analyze_model(model: &Value, env: &RenderEnv) -> RenderReport {
    analyze_for_layout(model, env, true)
}

pub fn analyze_for_layout(model: &Value, env: &RenderEnv, shared: bool) -> RenderReport {
    let settled = settled::settled(model);
    let model = settled.as_ref().unwrap_or(model);
    let mut report = RenderReport::default();
    let effective_env = render_env_for_model(model, env);
    let tokens = collect_tokens(model);
    if expanded_root_font_size(model).is_none() {
        report.push(unproven_root_font_issue());
    }
    if effective_env.color_scheme_unproven {
        report.push(unproven_color_scheme_issue());
    }
    glyph_smoothing::enter_document(shared.then(|| model_root(model)).flatten());
    if let Some(root) = model_root(model) {
        let document_values = document_inherited_values(model, &tokens, &effective_env);
        collect_report_node(
            shared,
            false,
            root,
            &document_values,
            &tokens,
            &effective_env,
            &mut report,
        );
        inline_svg::report_foreign_references(root, &mut report);
        if shared {
            for issue in shared::page_fonts::unloaded(model, root) {
                report.push(issue);
            }
        }
    }
    glyph_smoothing::leave_document();
    report
}

fn model_root(model: &Value) -> Option<&Value> {
    model
        .get("components")
        .and_then(Value::as_array)
        .and_then(|components| components.first())
        .and_then(|component| component.get("root"))
        .or_else(|| model.get("tree"))
        .or_else(|| model.get("root"))
}

fn declaration_background(declarations: Option<&Vec<Value>>, env: &RenderEnv) -> Option<u32> {
    let mut background = None;
    for declaration in declarations.into_iter().flatten() {
        if declaration.get("property").and_then(Value::as_str) != Some("background")
            || !condition_applies(declaration.get("when"), env)
        {
            continue;
        }
        if let Ok(RValue::Color(color)) = resolve_style_value(
            declaration.get("value").unwrap_or(&Value::Null),
            "background",
            &BTreeMap::new(),
            &BTreeMap::new(),
            env,
            env.root_font_size,
            env.width,
            0,
        ) {
            background = Some(color);
        }
    }
    background
}

pub fn canvas_background(model: &Value, env: &RenderEnv) -> u32 {
    let effective_env = render_env_for_model(model, env);
    let env = &effective_env;
    let document = model.get("documentStyle");
    let html = document
        .and_then(|style| style.get("root"))
        .and_then(|root| root.get("style"))
        .and_then(Value::as_array);
    let body = document
        .and_then(|style| style.get("body"))
        .and_then(|root| root.get("style"))
        .and_then(Value::as_array);
    if let Some(color) =
        declaration_background(html, env).or_else(|| declaration_background(body, env))
        && color & 0xff != 0
    {
        return color;
    }
    if let Some(root) = model_root(model)
        && let Some(color) =
            declaration_background(root.get("style").and_then(Value::as_array), env)
        && color & 0xff != 0
    {
        return color;
    }
    if let Some(color) = model_root(model)
        .filter(|root| root.get("tag").and_then(Value::as_str) == Some("html"))
        .and_then(|root| root.get("children").and_then(Value::as_array))
        .and_then(|children| {
            children
                .iter()
                .find(|child| child.get("tag").and_then(Value::as_str) == Some("body"))
        })
        .and_then(|body| declaration_background(body.get("style").and_then(Value::as_array), env))
        .filter(|color| color & 0xff != 0)
    {
        return color;
    }
    if dark_page(model, env) {
        return DARK_CANVAS.0;
    }
    0xffffffff
}

fn dark_page(model: &Value, env: &RenderEnv) -> bool {
    model_root(model)
        .and_then(|root| root_color_scheme(root, env))
        .unwrap_or_else(|| proven_document_color_scheme(model) == Some("dark"))
}

/// Whether the root element itself asks for the dark scheme, which also colors the canvas
/// (CSS Color Adjust 1 §2.2). `None` when it says nothing.
fn root_color_scheme(root: &Value, env: &RenderEnv) -> Option<bool> {
    let words = root
        .get("style")?
        .as_array()?
        .iter()
        .rev()
        .find(|own| {
            own.get("property").and_then(Value::as_str) == Some("colorScheme")
                && condition_applies(own.get("when"), env)
        })?
        .pointer("/value/value")?
        .as_str()?;
    let has = |scheme: &str| words.split(' ').any(|word| word == scheme);
    match (has("light"), has("dark")) {
        (true, true) => Some(env.color_scheme == "dark"),
        (light, dark) => (light || dark).then_some(dark),
    }
}

/// `Canvas` and `CanvasText` of a dark page as Chrome draws them.
const DARK_CANVAS: (u32, u32) = (0x121212ff, 0xffffffff);

pub fn render_model(model: &Value, env: &RenderEnv) -> gpui::AnyElement {
    render_model_with_bounds(model, env, None)
}

pub fn render_model_with_bounds(
    model: &Value,
    env: &RenderEnv,
    recorder: Option<&BoundsRecorder>,
) -> gpui::AnyElement {
    let effective_env = render_env_for_model(model, env);
    let env = &effective_env;
    let tokens = collect_tokens(model);
    let document_values = document_inherited_values(model, &tokens, env);
    let mut root = model_root(model).cloned().unwrap_or(Value::Null);
    if expanded_root_font_size(model).is_none() {
        root = mark_unproven_root_font(root);
    }
    if env.color_scheme_unproven {
        root = mark_unproven_color_scheme(root);
    }
    div()
        .size_full()
        .bg(hsla(canvas_background(model, env)))
        .child(render_node(
            &root,
            &document_values,
            &tokens,
            env,
            false,
            recorder,
        ))
        .into_any_element()
}

pub struct RecordedElement {
    child: Option<gpui::AnyElement>,
    id: String,
    recorder: BoundsRecorder,
}

impl RecordedElement {
    pub fn new(child: gpui::AnyElement, id: String, recorder: BoundsRecorder) -> Self {
        Self {
            child: Some(child),
            id,
            recorder,
        }
    }
}

impl Element for RecordedElement {
    type RequestLayoutState = gpui::AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("recorded child requested twice");
        let layout_id = child.request_layout(window, cx);
        (layout_id, child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        child.prepaint(window, cx);
        self.recorder.record(&self.id, bounds);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

pub struct LabelPrepaint {
    line: WrappedLine,
    line_height: Pixels,
    size: Size<Pixels>,
    position: Point<Pixels>,
}

fn label_visible_area(position: Point<Pixels>, size: Size<Pixels>, viewport: Size<Pixels>) -> f32 {
    let left = f32::from(position.x).max(0.0);
    let top = f32::from(position.y).max(0.0);
    let right = (f32::from(position.x) + f32::from(size.width)).min(f32::from(viewport.width));
    let bottom = (f32::from(position.y) + f32::from(size.height)).min(f32::from(viewport.height));
    (right - left).max(0.0) * (bottom - top).max(0.0)
}

fn choose_outside_label_position(
    bounds: Bounds<Pixels>,
    label_size: Size<Pixels>,
    viewport: Size<Pixels>,
) -> Point<Pixels> {
    let gap = px(2.0);
    let candidates = [
        point(bounds.origin.x + bounds.size.width + gap, bounds.origin.y),
        point(bounds.origin.x, bounds.origin.y - label_size.height - gap),
        point(bounds.origin.x, bounds.origin.y + bounds.size.height + gap),
    ];
    for candidate in candidates {
        if candidate.x >= px(0.0)
            && candidate.y >= px(0.0)
            && candidate.x + label_size.width <= viewport.width
            && candidate.y + label_size.height <= viewport.height
        {
            return candidate;
        }
    }
    let mut best = candidates[0];
    let mut best_area = -1.0;
    for candidate in candidates {
        let area = label_visible_area(candidate, label_size, viewport);
        if area > best_area {
            best = candidate;
            best_area = area;
        }
    }
    best
}

fn prepare_label(
    issue_count: usize,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) -> Option<LabelPrepaint> {
    if issue_count == 0 {
        return None;
    }
    let text = format!("!{issue_count}");
    let font_size = px(9.0);
    let line_height = px(12.0);
    let run = TextRun {
        len: text.len(),
        font: Font {
            family: ".SystemUIFont".into(),
            features: Default::default(),
            fallbacks: None,
            weight: FontWeight::default(),
            style: FontStyle::default(),
        },
        color: hsla(0x9a3412ff),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let lines = window
        .text_system()
        .shape_text(SharedString::from(text), font_size, &[run], None, Some(1))
        .ok()?;
    let line = lines.into_iter().next()?;
    let text_size = line.size(line_height);
    let label_size = size(text_size.width + px(4.0), line_height + px(2.0));
    let position = choose_outside_label_position(bounds, label_size, window.viewport_size());
    Some(LabelPrepaint {
        line,
        line_height,
        size: label_size,
        position,
    })
}

fn paint_label(label: &LabelPrepaint, window: &mut Window, cx: &mut App) {
    let label_bounds = Bounds {
        origin: label.position,
        size: label.size,
    };
    let mut badge = fill(label_bounds, hsla(0xfff7edff));
    badge.border_color = hsla(0xd97706ff);
    badge.border_widths = gpui::Edges::all(px(1.0));
    badge.border_style = BorderStyle::Dashed;
    window.paint_quad(badge);
    let _ = label.line.paint(
        label.position + point(px(2.0), px(1.0)),
        label.line_height,
        TextAlign::Left,
        Some(label_bounds),
        window,
        cx,
    );
}

pub struct AnnotatedElement {
    child: Option<gpui::AnyElement>,
    issues: Vec<RenderIssue>,
}

impl AnnotatedElement {
    pub fn new(child: gpui::AnyElement, issues: Vec<RenderIssue>) -> Self {
        Self {
            child: Some(child),
            issues,
        }
    }
}

impl Element for AnnotatedElement {
    type RequestLayoutState = gpui::AnyElement;
    type PrepaintState = Option<LabelPrepaint>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("annotated child requested twice");
        let layout_id = child.request_layout(window, cx);
        (layout_id, child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        child.prepaint(window, cx);
        if self.issues.is_empty() {
            return None;
        }
        prepare_label(self.issues.len(), bounds, window)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        label: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
        if self.issues.is_empty() {
            return;
        }
        window.paint_quad(outline(
            bounds.dilate(px(1.0)),
            hsla(0xd97706ff),
            BorderStyle::Dashed,
        ));
        if let Some(label) = label {
            paint_label(label, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn env() -> RenderEnv {
        RenderEnv::default()
    }

    #[test]
    fn the_scheme_of_the_root_colors_the_page() {
        // CSS Color Adjust 1 §2.2: the canvas follows the root element. `light dark` is what
        // the reader prefers, and `normal` is no choice.
        let page = |scheme: &str| {
            json!({"components": [{"id": "c", "root": {"kind": "element", "id": "r", "tag": "div",
                "style": [{"property": "colorScheme",
                    "value": {"kind": "keyword", "value": scheme}}], "children": []}}]})
        };
        let mut dark = env();
        dark.color_scheme = "dark".to_owned();
        for (scheme, light_reader, dark_reader) in [
            ("dark", true, true),
            ("light", false, false),
            ("light dark", false, true),
            ("normal", false, false),
        ] {
            let page = page(scheme);
            assert_eq!(dark_page(&page, &env()), light_reader, "{scheme}");
            assert_eq!(dark_page(&page, &dark), dark_reader, "{scheme}");
        }
    }

    #[test]
    fn unresolved_values_are_reported_without_painting() {
        let unresolved = json!({"kind":"unresolved","text":"var(--x)","reason":"test unresolved"});
        let result = resolve_style_value(
            &unresolved,
            "width",
            &BTreeMap::new(),
            &BTreeMap::new(),
            &env(),
            16.0,
            390.0,
            0,
        );
        let Err(item) = result else {
            panic!("unresolved must not resolve")
        };
        assert!(!item.unrenderable);
        assert!(item.text.contains("var(--x)"));
    }

    fn marker_report_model(marker: Value) -> Value {
        json!({
            "documentStyle":{
                "rootFontSize":{"value":16,"unit":"px"},
                "colorScheme":"light"
            },
            "components":[{"root":{
                "kind":"element",
                "id":"item",
                "tag":"li",
                "style":[],
                "marker":marker,
                "children":[]
            }}]
        })
    }

    fn resolved_marker_font(letter_spacing: Value) -> Value {
        json!({
            "kind":"resolved",
            "family":{"kind":"keyword","value":"Arial"},
            "size":{"kind":"length","value":16,"unit":"px"},
            "weight":{"kind":"number","value":400},
            "style":{"kind":"keyword","value":"normal"},
            "letterSpacing":letter_spacing,
            "lineHeight":{"kind":"keyword","value":"normal"},
            "whiteSpace":{"kind":"keyword","value":"pre"},
            "textTransform":{"kind":"keyword","value":"none"},
            "variantNumeric":{"kind":"keyword","value":"tabular-nums"}
        })
    }

    #[test]
    fn an_unresolved_first_line_colour_is_reported() {
        // `p::first-line{color:var(--c)}` with an unproven `--c`: Chrome draws the line in
        // the declared colour, dui in the element's own, so the report must say so.
        let model = json!({
            "documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
            "components":[{"root":{"kind":"element","id":"p","tag":"p","style":[],"children":[],
                "generatedBoxes":{"firstLine":{"kind":"element","id":"p::first-line",
                    "tag":dui_core::source_model::GENERATED_FIRST_LINE_TAG,"children":[],
                    "style":[{"property":"color","value":{"kind":"unresolved","text":"var(--c)",
                        "reason":"custom property --c is not proven"}}]}}}}]
        });
        let report = analyze_model(&model, &env());
        assert!(
            report
                .unresolved
                .iter()
                .chain(report.unrenderable.iter())
                .any(|item| item.property == "color"),
            "{report:?}"
        );
    }

    #[test]
    fn resolved_text_list_marker_is_not_reported() {
        let model = marker_report_model(json!({
            "position":{"kind":"outside"},
            "content":{"kind":"text","text":"1. ","counterStyle":"decimal"},
            "font":resolved_marker_font(json!({"kind":"keyword","value":"normal"}))
        }));
        let report = analyze_model(&model, &env());
        assert!(
            report
                .unresolved
                .iter()
                .chain(report.unrenderable.iter())
                .all(|item| !item.property.starts_with("listMarker")),
            "unexpected marker issues: {report:?}"
        );
    }

    #[test]
    fn a_gradient_list_marker_image_is_drawn_and_not_reported() {
        let model = marker_report_model(json!({
            "position":{"kind":"outside"},
            "content":{"kind":"image","image":{"kind":"image","paint":{
                "kind":"linearGradient","angle":90,
                "stops":[{"color":"#ff0000"},{"color":"#0000ff"}]
            }}},
            "font":resolved_marker_font(json!({"kind":"keyword","value":"normal"}))
        }));
        let report = analyze_model(&model, &env());
        assert!(
            report
                .unresolved
                .iter()
                .chain(report.unrenderable.iter())
                .all(|item| !item.property.starts_with("listMarker")),
            "unexpected marker issues: {report:?}"
        );
    }

    #[test]
    fn image_and_nonzero_letter_spacing_list_markers_are_reported_unrenderable() {
        let image_model = marker_report_model(json!({
            "position":{"kind":"outside"},
            "content":{"kind":"image","image":{"kind":"image","paint":{"kind":"solid"}}},
            "font":resolved_marker_font(json!({"kind":"keyword","value":"normal"}))
        }));
        let report = analyze_model(&image_model, &env());
        assert!(
            report
                .unrenderable
                .iter()
                .any(|item| item.property == "listMarkerContent"),
            "image marker must be unrenderable: {report:?}"
        );

        let spaced_model = marker_report_model(json!({
            "position":{"kind":"outside"},
            "content":{"kind":"text","text":"1. ","counterStyle":"decimal"},
            "font":resolved_marker_font(json!({"kind":"length","value":1,"unit":"px"}))
        }));
        let report = analyze_model(&spaced_model, &env());
        assert!(
            report
                .unrenderable
                .iter()
                .any(|item| item.property == "listMarkerLetterSpacing"),
            "nonzero marker letter-spacing must be unrenderable: {report:?}"
        );
    }

    #[test]
    fn unresolved_list_marker_facets_are_reported_unresolved() {
        let model = marker_report_model(json!({
            "position":{"kind":"unresolved","reason":"position test"},
            "content":{"kind":"text","text":"1. "},
            "font":{"kind":"unresolved","reason":"font test"},
            "color":{"kind":"unresolved","text":"var(--marker)","reason":"color test"}
        }));
        let report = analyze_model(&model, &env());
        for (property, reason) in [
            ("listMarkerPosition", "position test"),
            ("listMarkerFont", "font test"),
            ("listMarkerColor", "color test"),
        ] {
            assert!(
                report
                    .unresolved
                    .iter()
                    .any(|item| { item.property == property && item.reason.contains(reason) }),
                "missing {property} issue: {report:?}"
            );
        }
    }

    #[test]
    fn rem_viewport_and_font_scaled_lengths_resolve_exactly() {
        assert_eq!(
            length_px(&json!({"value":2,"unit":"rem"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(32.0))
        );
        assert_eq!(
            length_px(&json!({"value":2,"unit":"em"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(20.0))
        );
        assert_eq!(
            length_px(&json!({"value":50,"unit":"vw"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(195.0))
        );
        assert_eq!(
            length_px(&json!({"value":24,"unit":"pt"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(32.0))
        );
        assert_eq!(
            length_px(&json!({"value":2,"unit":"sp"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(2.0))
        );
    }

    #[test]
    fn per_edge_border_widths_and_uniform_colors_are_native() {
        let mut values = BTreeMap::new();
        for (name, width) in [
            ("borderTopWidth", 1.0),
            ("borderRightWidth", 2.0),
            ("borderBottomWidth", 3.0),
            ("borderLeftWidth", 4.0),
        ] {
            values.insert(name.to_owned(), RValue::Length(LengthValue::Px(width)));
        }
        for name in [
            "borderTopColor",
            "borderRightColor",
            "borderBottomColor",
            "borderLeftColor",
        ] {
            values.insert(name.to_owned(), RValue::Color(0xff0000ff));
        }
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
    }

    #[test]
    fn heterogeneous_border_colors_are_unrenderable_not_faked() {
        let mut values = BTreeMap::new();
        values.insert("borderTopColor".to_owned(), RValue::Color(0xff0000ff));
        values.insert("borderRightColor".to_owned(), RValue::Color(0x00ff00ff));
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(
            issues
                .iter()
                .any(|item| item.unrenderable && item.reason.contains("heterogeneous"))
        );
    }

    #[test]
    fn flex_basis_position_overflow_radii_and_typography_apply() {
        let mut values = BTreeMap::new();
        values.insert(
            "flexBasis".to_owned(),
            RValue::Length(LengthValue::Fraction(0.5)),
        );
        values.insert(
            "position".to_owned(),
            RValue::Keyword("absolute".to_owned()),
        );
        values.insert("top".to_owned(), RValue::Length(LengthValue::Px(7.0)));
        values.insert("overflowY".to_owned(), RValue::Keyword("hidden".to_owned()));
        values.insert(
            "borderTopLeftRadius".to_owned(),
            RValue::Length(LengthValue::Px(4.0)),
        );
        values.insert("fontStyle".to_owned(), RValue::Keyword("italic".to_owned()));
        values.insert(
            "whiteSpace".to_owned(),
            RValue::Keyword("nowrap".to_owned()),
        );
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
    }

    #[test]
    fn decoration_details_report_only_when_relevant_to_active_lines() {
        fn values_for_line(line: &str) -> BTreeMap<String, RValue> {
            let mut values = BTreeMap::new();
            values.insert(
                "textDecorationLine".to_owned(),
                RValue::Keyword(line.to_owned()),
            );
            values.insert("textDecorationColor".to_owned(), RValue::Color(0xff0000ff));
            values.insert(
                "textDecorationStyle".to_owned(),
                RValue::Keyword("wavy".to_owned()),
            );
            values.insert(
                "textDecorationThickness".to_owned(),
                RValue::Length(LengthValue::Px(2.0)),
            );
            values.insert(
                "textUnderlineOffset".to_owned(),
                RValue::Length(LengthValue::Px(1.0)),
            );
            values.insert(
                "textUnderlinePosition".to_owned(),
                RValue::Keyword("under right".to_owned()),
            );
            values.insert(
                "textDecorationSkipInk".to_owned(),
                RValue::Keyword("all".to_owned()),
            );
            values
        }
        fn detail_issues(line: &str) -> BTreeSet<String> {
            let values = values_for_line(line);
            let (_div, issues) = apply_values(div(), &values, &env());
            issues
                .into_iter()
                .filter(|item| item.unrenderable && item.property.starts_with("text"))
                .map(|item| item.property)
                .collect()
        }

        let underline = detail_issues("underline overline");
        for property in [
            "textDecorationColor",
            "textDecorationStyle",
            "textDecorationThickness",
            "textUnderlineOffset",
            "textUnderlinePosition",
            "textDecorationSkipInk",
        ] {
            assert!(
                underline.contains(property),
                "missing {property}: {underline:?}"
            );
        }

        let line_through = detail_issues("line-through");
        for property in [
            "textDecorationColor",
            "textDecorationStyle",
            "textDecorationThickness",
        ] {
            assert!(line_through.contains(property), "missing {property}");
        }
        for property in [
            "textUnderlineOffset",
            "textUnderlinePosition",
            "textDecorationSkipInk",
        ] {
            assert!(
                !line_through.contains(property),
                "inert {property} reported"
            );
        }
        assert!(detail_issues("none").is_empty());
    }

    #[test]
    fn dot_paint_requires_a_complete_proven_tile() {
        let mut values = BTreeMap::new();
        values.insert("dotRadius".to_owned(), RValue::Length(LengthValue::Px(1.0)));
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(
            issues
                .iter()
                .any(|item| item.unrenderable && item.reason.contains("proven px radius"))
        );
    }

    #[test]
    fn complete_dot_pattern_is_native_canvas_paint() {
        let mut values = BTreeMap::new();
        values.insert("dotRadius".to_owned(), RValue::Length(LengthValue::Px(0.8)));
        values.insert("dotColor".to_owned(), RValue::Color(0xcececeff));
        values.insert(
            "tileWidth".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        values.insert(
            "tileHeight".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        assert_eq!(
            dot_pattern_spec(&values).expect("dot spec"),
            Some(DotPatternSpec {
                radius: 0.8,
                color: 0xcececeff,
                tile_width: 20.0,
                tile_height: 20.0,
            })
        );
    }

    #[test]
    fn padded_dot_pattern_is_explicitly_unrenderable() {
        let mut values = BTreeMap::new();
        values.insert("dotRadius".to_owned(), RValue::Length(LengthValue::Px(0.8)));
        values.insert("dotColor".to_owned(), RValue::Color(0xcececeff));
        values.insert(
            "tileWidth".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        values.insert(
            "tileHeight".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        values.insert(
            "paddingStart".to_owned(),
            RValue::Length(LengthValue::Px(4.0)),
        );
        assert!(
            dot_pattern_spec(&values)
                .expect_err("padded dot paint must not be faked")
                .reason
                .contains("tiling origin")
        );
    }

    #[test]
    fn implicit_grid_uses_a_single_native_track() {
        let mut values = BTreeMap::new();
        values.insert("display".to_owned(), RValue::Keyword("grid".to_owned()));
        let (mut element, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        assert_eq!(
            element.style().grid_cols,
            Some(gpui::GridTemplate {
                repeat: 1,
                min_size: gpui::GridTemplateMinSize::Zero,
            })
        );
    }

    #[test]
    fn content_box_max_width_includes_padding_and_border() {
        let mut values = BTreeMap::new();
        values.insert(
            "maxWidth".to_owned(),
            RValue::Length(LengthValue::Px(200.0)),
        );
        values.insert(
            "paddingStart".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        values.insert(
            "paddingEnd".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        values.insert(
            "borderLeftWidth".to_owned(),
            RValue::Length(LengthValue::Px(1.0)),
        );
        values.insert(
            "borderRightWidth".to_owned(),
            RValue::Length(LengthValue::Px(1.0)),
        );
        let (mut element, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        let Some(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(width)))) =
            element.style().max_size.width
        else {
            panic!("maxWidth was not encoded as an absolute length")
        };
        assert_eq!(f32::from(width), 242.0);
    }

    #[test]
    fn explicit_border_box_max_width_is_not_expanded() {
        let mut values = BTreeMap::new();
        values.insert(
            "boxSizing".to_owned(),
            RValue::Keyword("border-box".to_owned()),
        );
        values.insert(
            "maxWidth".to_owned(),
            RValue::Length(LengthValue::Px(200.0)),
        );
        values.insert(
            "paddingStart".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        let (mut element, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        let Some(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(width)))) =
            element.style().max_size.width
        else {
            panic!("maxWidth was not encoded as an absolute length")
        };
        assert_eq!(f32::from(width), 200.0);
    }

    #[test]
    fn only_an_anchor_with_an_href_gets_link_defaults() {
        let link = |props: Value| {
            let node = json!({"kind": "element", "tag": "a", "props": props, "style": []});
            let mut computed = compute_style(&node, &BTreeMap::new(), &BTreeMap::new(), &env());
            apply_ua_defaults(&node, &mut computed);
            computed.values.contains_key("textDecorationLine")
        };
        assert!(link(json!({"href": {"kind": "literal", "value": "/docs"}})));
        assert!(!link(json!({})));
    }

    #[test]
    fn unresolved_link_color_falls_back_to_ua_link_color() {
        let node = json!({
            "kind":"element",
            "tag":"a",
            "role":"link",
            "style":[{
                "property":"color",
                "value":{"kind":"unresolved","text":"var(--missing)","reason":"test unresolved"}
            }]
        });
        let mut computed = compute_style(&node, &BTreeMap::new(), &BTreeMap::new(), &env());
        apply_ua_defaults(&node, &mut computed);
        assert_eq!(
            computed.values.get("color"),
            Some(&RValue::Color(0x0000eeff))
        );
    }

    #[test]
    fn resolved_inherit_wins_over_link_ua_color() {
        let node = json!({
            "kind":"element",
            "tag":"a",
            "role":"link",
            "style":[{
                "property":"color",
                "value":{"kind":"keyword","value":"inherit"}
            }]
        });
        let mut parent = BTreeMap::new();
        parent.insert("color".to_owned(), RValue::Color(0xff0000ff));
        let mut computed = compute_style(&node, &parent, &BTreeMap::new(), &env());
        apply_ua_defaults(&node, &mut computed);
        assert_eq!(
            computed.values.get("color"),
            Some(&RValue::Color(0xff0000ff))
        );
    }

    #[test]
    fn expanded_structural_nodes_are_not_required() {
        let model = json!({"kind":"placeholder","reason":"unproven branch"});
        let element = render_node(
            &model,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &env(),
            false,
            None,
        );
        drop(element);
    }

    #[test]
    fn annotation_wrapper_delegates_the_same_layout_node() {
        // The wrapper's request_layout returns the child's layout id and adds no Taffy node.
        // This pure structural invariant is why marker paint cannot change element geometry.
        let issues = vec![issue("width", "x", "x", false)];
        let annotated =
            AnnotatedElement::new(div().w(px(20.0)).h(px(10.0)).into_any_element(), issues);
        assert!(annotated.child.is_some());
    }
    #[test]
    fn text_shadows_freeze_declaring_em_before_inheritance_and_handle_clears() {
        let env = RenderEnv::default();
        let tokens = BTreeMap::new();
        let shadow = json!({"property":"textShadow", "value":{"kind":"textShadows","layers":[{
            "x":{"unit":"em","value":-0.25},"y":{"unit":"vh","value":1},
            "blur":{"unit":"rem","value":0.5},"color":"#11223380"
        }]}});
        let parent = compute_style(
            &json!({"style":[shadow,
                {"property":"fontSize","value":{"kind":"length","unit":"px","value":20}}
            ]}),
            &BTreeMap::new(),
            &tokens,
            &env,
        );
        let child = compute_style(
            &json!({"style":[
                {"property":"fontSize","value":{"kind":"length","unit":"px","value":32}}
            ]}),
            &parent.values,
            &tokens,
            &env,
        );
        assert!(parent.issues.is_empty() && child.issues.is_empty());
        for style in [&parent, &child] {
            let Some(RValue::TextShadows(layers)) = style.values.get("textShadow") else {
                panic!("missing inherited shadow");
            };
            assert_eq!(layers.len(), 1);
            assert_eq!(layers[0].x, -5.);
            assert!((layers[0].y - 8.44).abs() < 0.001);
            assert_eq!(layers[0].blur, 8.);
            assert_eq!(layers[0].color, Some(0x11223380));
        }
        let cleared = compute_style(
            &json!({"style":[
                {"property":"textShadow","value":{"kind":"textShadows","layers":[]}}
            ]}),
            &parent.values,
            &tokens,
            &env,
        );
        assert!(
            matches!(cleared.values.get("textShadow"),Some(RValue::TextShadows(layers)) if layers.is_empty())
        );
        for (key, bad) in [
            ("x", json!({"unit":"percent","value":10})),
            ("y", json!({"unit":"ch","value":1})),
            ("blur", json!({"unit":"px","value":-1})),
            ("color", json!("unknown")),
        ] {
            let mut invalid = shadow.clone();
            invalid["value"]["layers"][0][key] = bad;
            let child = compute_style(&json!({"style":[invalid]}), &parent.values, &tokens, &env);
            assert!(!child.values.contains_key("textShadow"));
            assert!(
                child
                    .issues
                    .iter()
                    .any(|i| i.property == "textShadow" && i.unrenderable)
            );
        }
    }

    #[test]
    fn expanded_root_font_size_drives_rem_lengths() {
        let model = json!({
            "documentStyle":{"rootFontSize":{"value":13,"unit":"px"}}
        });
        let effective = render_env_for_model(&model, &env());
        assert_eq!(
            length_px(&json!({"value":2,"unit":"rem"}), &effective, 10.0, 100.0),
            Some(LengthValue::Px(26.0))
        );
    }

    #[test]
    fn unproven_root_font_size_is_reported_and_visibly_marked() {
        let model = json!({
            "components":[{"root":{"kind":"element","id":"root","tag":"main","style":[]}}]
        });
        let report = analyze_model(&model, &env());
        assert!(
            report
                .unresolved
                .iter()
                .any(|item| item.property == "rootFontSize")
        );
        let root = mark_unproven_root_font(model["components"][0]["root"].clone());
        let computed = compute_style(&root, &BTreeMap::new(), &BTreeMap::new(), &env());
        assert!(
            computed
                .issues
                .iter()
                .any(|item| item.reason.contains("root font size is unproven"))
        );
    }
    #[test]
    fn model_color_scheme_wins_over_implicit_fallback_and_marks_only_unproven_light() {
        let model = json!({
            "documentStyle":{"colorScheme":"dark"},
            "components":[{"root":{"kind":"element","id":"root","tag":"main","style":[]}}]
        });
        assert_eq!(
            resolve_document_color_scheme(&model, None),
            ("dark".into(), false)
        );
        assert_eq!(
            resolve_document_color_scheme(&model, Some("light")),
            ("light".into(), false)
        );
        let bare =
            json!({"components":[{"root":{"kind":"element","id":"root","tag":"main","style":[]}}]});
        assert_eq!(
            resolve_document_color_scheme(&bare, None),
            ("light".into(), true)
        );
        let env = RenderEnv {
            color_scheme_unproven: true,
            ..env()
        };
        let report = analyze_model(&bare, &env);
        assert!(
            report
                .unresolved
                .iter()
                .any(|item| item.property == "colorScheme")
        );
    }

    #[test]
    fn inline_text_and_inline_elements_flatten_into_one_run_sequence() {
        let children = vec![
            json!({"kind":"element","id":"a","tag":"a","children":[{"kind":"text","parts":[{"kind":"literal","value":"Terms"}]}]}),
            json!({"kind":"element","id":"sep","tag":"span","children":[{"kind":"text","parts":[{"kind":"literal","value":" · "}]}]}),
            json!({"kind":"element","id":"b","tag":"a","children":[{"kind":"text","parts":[{"kind":"literal","value":"Privacy"}]}]}),
        ];
        let inline = inline_group(&children, &BTreeMap::new(), &BTreeMap::new(), &env())
            .expect("plain inline children should flatten");
        assert_eq!(inline.text, "Terms · Privacy");
        assert_eq!(inline.leaves.len(), 3);
        assert_eq!(
            inline
                .ranges
                .iter()
                .map(|range| range.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "sep", "b"]
        );
    }

    #[test]
    fn inline_box_properties_are_not_flattened_or_faked() {
        let children = vec![json!({
            "kind":"element",
            "id":"padded",
            "tag":"span",
            "style":[{"property":"paddingStart","value":{"kind":"length","value":2,"unit":"px"}}],
            "children":[{"kind":"text","parts":[{"kind":"literal","value":"Terms"}]}]
        })];
        assert!(inline_group(&children, &BTreeMap::new(), &BTreeMap::new(), &env()).is_err());
    }

    #[test]
    fn select_uses_selected_option_text_not_the_option_list() {
        let select = json!({
            "kind":"element",
            "tag":"select",
            "children":[
                {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"ko"}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"한국어"}]}]},
                {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"en"},"selected":{"kind":"literal","value":true}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"English"}]}]}
            ]
        });
        assert_eq!(
            selected_option_text(&select),
            Some(Ok("English".to_owned()))
        );
    }

    #[test]
    fn select_value_selects_the_matching_option() {
        let select = json!({
            "kind":"element",
            "tag":"select",
            "props":{"value":{"kind":"literal","value":"en"}},
            "children":[
                {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"ko"}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"한국어"}]}]},
                {"kind":"element","tag":"option","props":{"value":{"kind":"literal","value":"en"}},"children":[{"kind":"text","parts":[{"kind":"literal","value":"English"}]}]}
            ]
        });
        assert_eq!(
            selected_option_text(&select),
            Some(Ok("English".to_owned()))
        );
    }

    #[test]
    fn unresolved_label_fallback_stays_outside_the_target_box() {
        let bounds = Bounds {
            origin: point(px(360.0), px(10.0)),
            size: size(px(25.0), px(10.0)),
        };
        let label_size = size(px(24.0), px(14.0));
        let viewport = size(px(390.0), px(30.0));
        let position = choose_outside_label_position(bounds, label_size, viewport);
        let horizontal_overlap = f32::from(position.x)
            < f32::from(bounds.origin.x + bounds.size.width)
            && f32::from(position.x + label_size.width) > f32::from(bounds.origin.x);
        let vertical_overlap = f32::from(position.y)
            < f32::from(bounds.origin.y + bounds.size.height)
            && f32::from(position.y + label_size.height) > f32::from(bounds.origin.y);
        assert!(
            !(horizontal_overlap && vertical_overlap),
            "label overlaps target at {position:?}"
        );
    }

    #[test]
    fn proven_asset_src_resolves_only_inside_the_asset_directory() {
        let dir = std::env::temp_dir().join(format!("dui-gpui-asset-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("asset test dir");
        std::fs::write(dir.join("asset-test.png"), b"png").expect("asset bytes");
        let node = json!({
            "kind":"element",
            "tag":"img",
            "props":{"assetSrc":{"kind":"literal","value":"asset-test.png"}}
        });
        let mut render_env = env();
        render_env.asset_dir = Some(dir.clone());
        assert_eq!(
            proven_image_path(&node, &render_env),
            Some(dir.join("asset-test.png"))
        );
        render_env.asset_dir = None;
        assert_eq!(proven_image_path(&node, &render_env), None);
    }

    #[test]
    fn remote_image_sources_are_not_proven_local_assets() {
        let node = json!({
            "kind":"element",
            "tag":"img",
            "props":{"src":{"kind":"literal","value":"https://example.invalid/image.png"}}
        });
        assert_eq!(proven_image_path(&node, &env()), None);
    }

    #[test]
    fn inline_svg_serializes_proven_scalar_geometry_and_current_color() {
        let svg = json!({
            "kind":"element",
            "tag":"svg",
            "props":{"viewBox":{"kind":"literal","value":"0 0 24 24"}},
            "children":[{
                "kind":"element",
                "tag":"circle",
                "props":{
                    "cx":{"kind":"literal","value":"12"},
                    "cy":{"kind":"literal","value":"12"},
                    "r":{"kind":"literal","value":"8.75"},
                    "fill":{"kind":"literal","value":"none"},
                    "stroke":{"kind":"literal","value":"currentColor"},
                    "strokeWidth":{"kind":"literal","value":"2.5"}
                }
            }]
        });
        let serialized =
            serialized_inline_svg(&svg, Some(0xff0000ff), &env()).expect("serializable svg");
        assert!(serialized.contains("xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(serialized.contains("stroke-width=\"2.5\""));
        assert!(serialized.contains("color=\"#ff0000\""));
        assert!(serialized.contains("stroke=\"currentColor\""));
    }

    #[test]
    fn inline_svg_rasterizes_clipped_gradient_local_use_and_mixed_text() {
        let el = |tag: &str, attrs: &[(&str, &str)], children: Vec<Value>| {
            let props = attrs
                .iter()
                .map(|(k, v)| (k.to_string(), json!({"kind":"literal","value":v})))
                .collect::<serde_json::Map<_, _>>();
            json!({"kind":"element","tag":tag,"props":props,"children":children})
        };
        let text = |s: &str| json!({"kind":"text","parts":[{"kind":"literal","value":s}]});
        let defs = el(
            "defs",
            &[],
            vec![
                el(
                    "linearGradient",
                    &[("id", "shade")],
                    vec![
                        el("stop", &[("offset", "0"), ("stopColor", "#ff0000")], vec![]),
                        el(
                            "stop",
                            &[("offset", "1"), ("stop-color", "#0000ff")],
                            vec![],
                        ),
                    ],
                ),
                el(
                    "clipPath",
                    &[("id", "limit")],
                    vec![el("rect", &[("width", "48"), ("height", "12")], vec![])],
                ),
                el(
                    "path",
                    &[
                        ("id", "curve"),
                        ("d", "M0 0H64V12H0Z"),
                        ("fill", "url(#shade)"),
                    ],
                    vec![],
                ),
            ],
        );
        let mut label = el(
            "text",
            &[
                ("x", "1"),
                ("y", "30"),
                ("fill", "red"),
                ("style", "fill: blue"),
            ],
            vec![text("A&"), el("tspan", &[], vec![text("B")]), text("C")],
        );
        label["style"] = json!([{"property":"fillPaint","value":{"kind":"color","value":"#00ff00"}},{"property":"fillPaint","when":{"interaction":"hover"},"value":{"kind":"color","value":"#ff0000"}}]);
        let node = el(
            "svg",
            &[("viewBox", "0 0 64 32")],
            vec![
                defs,
                el(
                    "use",
                    &[("xlink:href", "#curve"), ("clipPath", "url(#limit)")],
                    vec![],
                ),
                label,
            ],
        );
        let svg = serialized_inline_svg(&node, None, &env()).expect("serialize");
        assert!(svg.contains("A&amp;<tspan>B</tspan>C"));
        assert!(!svg.contains("fill: blue"));
        let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("valid svg");
        let mut pixels = resvg::tiny_skia::Pixmap::new(64, 32).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut pixels.as_mut(),
        );
        let data = pixels.pixels();
        assert!(data[4].red() > data[4].blue());
        assert!(data[44].blue() > data[44].red());
        assert_eq!(data[54].alpha(), 0);
        assert!(
            data[64 * 14..]
                .iter()
                .any(|p| p.green() > 0 && p.red() == 0 && p.blue() == 0)
        );
    }

    #[test]
    fn inline_svg_unresolved_stop_does_not_become_a_black_gradient() {
        let node = json!({"kind":"element","tag":"svg","props":{"viewBox":{"kind":"literal","value":"0 0 8 8"}},"children":[
            {"kind":"element","tag":"linearGradient","props":{"id":{"kind":"literal","value":"paint"}},"children":[
                {"kind":"element","tag":"stop","props":{"stop-color":{"kind":"literal","value":"var(--unknown)"}}}
            ]},
            {"kind":"element","tag":"path","props":{"d":{"kind":"literal","value":"M0 0H8V8H0Z"},"fill":{"kind":"literal","value":"url(#paint)"}}}
        ]});
        let svg = serialized_inline_svg(&node, None, &env()).expect("local reference");
        assert!(svg.contains("url(#paint)"));
        assert!(!svg.contains("linearGradient"));
        let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("valid svg");
        let mut pixels = resvg::tiny_skia::Pixmap::new(8, 8).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut pixels.as_mut(),
        );
        assert!(pixels.pixels().iter().all(|p| p.alpha() == 0));
    }

    #[test]
    fn inline_svg_local_paints_and_color_matrix_obey_references() {
        let mut node = json!({"kind":"element","tag":"svg","props":{"width":{"kind":"literal","value":16},"height":{"kind":"literal","value":8}},"children":[
            {"kind":"element","tag":"defs","children":[
                {"kind":"element","tag":"filter","props":{"id":{"kind":"literal","value":"gray"}},"children":[
                    {"kind":"element","tag":"feColorMatrix","props":{"in":{"kind":"literal","value":"SourceGraphic"},"type":{"kind":"literal","value":"saturate"},"values":{"kind":"literal","value":"0"}}}
                ]},
                {"kind":"element","tag":"clipPath","props":{"id":{"kind":"literal","value":"left"}},"children":[
                    {"kind":"element","tag":"rect","props":{"width":{"kind":"literal","value":"8"},"height":{"kind":"literal","value":"8"}}}
                ]},
                {"kind":"element","tag":"linearGradient","props":{"id":{"kind":"literal","value":"red"}},"children":[
                    {"kind":"element","tag":"stop","props":{"offset":{"kind":"literal","value":"0"},"stop-color":{"kind":"literal","value":"#ff0000"}}}
                ]}
            ]},
            {"kind":"element","tag":"rect","props":{"width":{"kind":"literal","value":"16"},"height":{"kind":"literal","value":"8"},"style":{"kind":"literal","value":{"fill":"url(\"#red\")","clip-path":"url('#left')"}}},"style":[{"property":"opacity","value":{"kind":"number","value":0.6}}]}
        ]});
        let render = |node: &Value| {
            let svg = serialized_inline_svg(node, None, &env()).expect("serialize");
            let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("parse");
            let mut pixels = resvg::tiny_skia::Pixmap::new(16, 8).expect("pixmap");
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::identity(),
                &mut pixels.as_mut(),
            );
            assert_eq!(pixels.pixels()[76].alpha(), 0);
            pixels.pixels()[68]
        };
        let red = render(&node);
        assert!(red.red() > 140 && red.green() == 0 && red.alpha() < 160);
        node["children"][1]["props"]["style"]["value"]["filter"] = json!("url(#gray)");
        let gray = render(&node);
        assert!(gray.red() > 0 && gray.red().abs_diff(gray.green()) <= 1);
        node["children"][0]["children"][0]["children"][0]["tag"] = json!("feUnsupported");
        assert!(serialized_inline_svg(&node, None, &env()).is_err());
        node["children"][0]["children"][0]["children"][0]["tag"] = json!("feColorMatrix");
        node["children"][1]["props"]["style"]["value"]["filter"] =
            json!("url(https://example.org/other.svg#gray)");
        // The rectangle with the external filter is left out; the definitions remain.
        let serialized = serialized_inline_svg(&node, None, &env()).expect("drawing");
        assert!(!serialized.contains("<rect width=\"16\""), "{serialized}");
    }

    /// Rasterize `children` in a 32 x 16 drawing at one pixel per unit.
    fn svg_pixels(children: Value) -> resvg::tiny_skia::Pixmap {
        let node = json!({"kind":"element","tag":"svg",
            "props":{"width":{"kind":"literal","value":32},"height":{"kind":"literal","value":16}},
            "children":children});
        let svg = serialized_inline_svg(&node, None, &env()).expect("serialize");
        let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("parse");
        let mut pixels = resvg::tiny_skia::Pixmap::new(32, 16).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut pixels.as_mut(),
        );
        pixels
    }

    fn svg_el(tag: &str, attrs: Value, style: Value, children: Value) -> Value {
        let props = attrs
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, value)| (name.clone(), json!({"kind":"literal","value":value})))
            .collect::<serde_json::Map<_, _>>();
        let style = style
            .as_object()
            .into_iter()
            .flatten()
            .map(|(property, value)| json!({"property":property,"value":value}))
            .collect::<Vec<_>>();
        json!({"kind":"element","tag":tag,"props":props,"style":style,"children":children})
    }

    #[test]
    fn typed_vector_styles_change_the_drawn_svg() {
        let alpha = |pixels: &resvg::tiny_skia::Pixmap, x: u32, y: u32| {
            pixels.pixel(x, y).map_or(0, |pixel| pixel.alpha())
        };
        let keyword = |value: &str| json!({"kind":"keyword","value":value});
        let px = |value: f64| json!({"kind":"length","value":value,"unit":"px"});

        // fillRule: the inner square of a same-direction path is filled or a hole.
        let ring = json!({"d":"M0 0H16V16H0Z M4 4H12V12H4Z"});
        let filled = svg_pixels(json!([svg_el("path", ring.clone(), json!({}), json!([]))]));
        let hole = svg_pixels(json!([svg_el(
            "path",
            ring,
            json!({"fillRule":keyword("evenodd")}),
            json!([])
        )]));
        assert_eq!((alpha(&filled, 8, 8), alpha(&hole, 8, 8)), (255, 0));

        // Gradient stop color and opacity come from typed winners.
        let gradient = svg_pixels(json!([
            svg_el(
                "linearGradient",
                json!({"id":"g"}),
                json!({}),
                json!([svg_el(
                    "stop",
                    json!({"offset":"0"}),
                    json!({
                        "gradientStopColor":{"kind":"color","value":"#ff0000"},
                        "gradientStopOpacity":{"kind":"number","value":0.5}
                    }),
                    json!([])
                )])
            ),
            svg_el(
                "rect",
                json!({"width":"32","height":"16","fill":"url(#g)"}),
                json!({}),
                json!([])
            )
        ]));
        let red = gradient.pixel(5, 5).expect("pixel");
        assert!(red.red() > 100 && red.green() == 0 && red.alpha().abs_diff(128) <= 1);

        // Stroke caps, dashes and geometry replace the authored attributes.
        let line = |style: Value| {
            svg_pixels(json!([svg_el(
                "path",
                json!({"d":"M8 8H24","stroke":"#000","strokeWidth":"8"}),
                style,
                json!([])
            )]))
        };
        assert_eq!(alpha(&line(json!({})), 6, 8), 0);
        assert_eq!(
            alpha(&line(json!({"strokeLineCap":keyword("square")})), 6, 8),
            255
        );
        let dashed = line(json!({"strokeDashArray":{"kind":"dashPattern","dashes":[
            {"value":4,"unit":"px"},{"value":4,"unit":"px"}]}}));
        assert_eq!((alpha(&dashed, 9, 8), alpha(&dashed, 14, 8)), (255, 0));
        let circle = svg_pixels(json!([svg_el(
            "circle",
            json!({"r":"1"}),
            json!({"shapeCenterX":px(16.0),"shapeCenterY":px(8.0),"shapeRadius":px(6.0)}),
            json!([])
        )]));
        assert_eq!((alpha(&circle, 16, 4), alpha(&circle, 1, 1)), (255, 0));

        // edgeRendering: a crisp diagonal has no partly covered pixels.
        let diagonal = |style: Value| {
            svg_pixels(json!([svg_el(
                "path",
                json!({"d":"M0 0L32 16V0Z"}),
                style,
                json!([])
            )]))
        };
        let partial = |pixels: &resvg::tiny_skia::Pixmap| {
            pixels
                .pixels()
                .iter()
                .filter(|pixel| !matches!(pixel.alpha(), 0 | 255))
                .count()
        };
        assert!(partial(&diagonal(json!({}))) > 0);
        assert_eq!(
            partial(&diagonal(json!({"edgeRendering":keyword("crisp")}))),
            0
        );

        // paintOrder: with the stroke below, the fill covers its inner half.
        let bordered = |style: Value| {
            svg_pixels(json!([svg_el(
                "rect",
                json!({"x":"4","y":"4","width":"24","height":"8","fill":"#00f",
                    "stroke":"#f00","strokeWidth":"4"}),
                style,
                json!([])
            )]))
        };
        assert_eq!(bordered(json!({})).pixel(5, 8).expect("pixel").red(), 255);
        assert_eq!(
            bordered(json!({"paintOrder":keyword("stroke fill markers")}))
                .pixel(5, 8)
                .expect("pixel")
                .blue(),
            255
        );

        // maskChannel: an opaque black mask shows nothing by luminance, all by alpha.
        let masked = |style: Value| {
            svg_pixels(json!([
                svg_el(
                    "mask",
                    json!({"id":"m","x":"0","y":"0","width":"32","height":"16",
                    "maskUnits":"userSpaceOnUse"}),
                    style,
                    json!([svg_el(
                        "rect",
                        json!({"width":"32","height":"16"}),
                        json!({}),
                        json!([])
                    )])
                ),
                svg_el(
                    "rect",
                    json!({"width":"32","height":"16","mask":"url(#m)"}),
                    json!({}),
                    json!([])
                )
            ]))
        };
        assert_eq!(alpha(&masked(json!({})), 8, 8), 0);
        assert_eq!(
            alpha(&masked(json!({"maskChannel":keyword("alpha")})), 8, 8),
            255
        );
    }

    #[test]
    fn markers_and_flood_filters_no_longer_drop_the_drawing() {
        let pixels = svg_pixels(json!([
            svg_el(
                "marker",
                json!({"id":"dot","markerWidth":"4","markerHeight":"4","refX":"2",
                "refY":"2","markerUnits":"userSpaceOnUse"}),
                json!({}),
                json!([svg_el(
                    "rect",
                    json!({"width":"4","height":"4","fill":"#0f0"}),
                    json!({}),
                    json!([])
                )])
            ),
            svg_el(
                "path",
                json!({"d":"M8 8H24","stroke":"#000","markerStart":"url(#dot)"}),
                json!({}),
                json!([])
            )
        ]));
        assert_eq!(pixels.pixel(7, 7).expect("pixel").green(), 255);
        let flood = svg_pixels(json!([
            svg_el(
                "filter",
                json!({"id":"f","x":"0","y":"0","width":"1","height":"1"}),
                json!({"filterColorSpace":{"kind":"keyword","value":"srgb"}}),
                json!([svg_el(
                    "feFlood",
                    json!({}),
                    json!({
                        "filterFloodColor":{"kind":"color","value":"#0000ff"},
                        "filterFloodOpacity":{"kind":"number","value":0.5}
                    }),
                    json!([])
                )])
            ),
            svg_el(
                "rect",
                json!({"width":"32","height":"16","filter":"url(#f)"}),
                json!({}),
                json!([])
            )
        ]));
        let blue = flood.pixel(8, 8).expect("pixel");
        assert!(blue.alpha().abs_diff(128) <= 1 && blue.blue() > 100 && blue.red() == 0);
    }

    #[test]
    fn em_lengths_use_the_own_font_size_and_simple_styles_inherit() {
        let style = |list: Value| json!({"kind":"element","tag":"div","style":list});
        let length = |property: &str, value: f64, unit: &str| json!({"property":property,"value":{"kind":"length","value":value,"unit":unit}});
        let none = BTreeMap::new();
        let parent = compute_style(
            &style(json!([
                length("borderRadius", 0.5, "em"),
                length("fontSize", 2.0, "em"),
                {"property":"textFillColor","value":{"kind":"color","value":"#ff0000"}},
            ])),
            &none,
            &BTreeMap::new(),
            &env(),
        );
        // The font size counts from the parent, and the radius from the result.
        assert_eq!(
            parent.values["borderRadius"],
            RValue::Length(LengthValue::Px(16.0))
        );
        let child = compute_style(
            &style(json!([
                length("fontSize", 0.5, "em"),
                length("width", 1.0, "em")
            ])),
            &parent.values,
            &BTreeMap::new(),
            &env(),
        );
        assert_eq!(
            child.values["fontSize"],
            RValue::Length(LengthValue::Px(16.0))
        );
        assert_eq!(child.values["width"], RValue::Length(LengthValue::Px(16.0)));
        assert_eq!(child.values["textFillColor"], RValue::Color(0xff0000ff));
        assert!(!child.values.contains_key("borderRadius"));
    }

    #[test]
    fn vector_styles_are_reported_only_where_the_rasterizer_cannot_draw_them() {
        let report = |scaling: &str| {
            let model = json!({"documentStyle":{"rootFontSize":{"value":16,"unit":"px"},"colorScheme":"light"},
                "components":[{"id":"C","root":svg_el("div", json!({}), json!({
                    "fillRule":{"kind":"keyword","value":"evenodd"}
                }), json!([svg_el("svg", json!({}), json!({
                    "fillPaint":{"kind":"keyword","value":"none"}
                }), json!([svg_el("path", json!({"d":"M0 0H4"}), json!({
                    "strokeLineCap":{"kind":"keyword","value":"round"},
                    "strokeScaling":{"kind":"keyword","value":scaling}
                }), json!([]))]))]))}]});
            let mut report = RenderReport::default();
            let root = &model["components"][0]["root"];
            collect_report_node(
                true,
                false,
                root,
                &BTreeMap::new(),
                &BTreeMap::new(),
                &env(),
                &mut report,
            );
            serde_json::to_string(&report).expect("report")
        };
        let clean = report("scaled");
        for property in ["fillRule", "fillPaint", "strokeLineCap", "strokeScaling"] {
            assert!(!clean.contains(property), "{clean}");
        }
        // A fixed stroke is drawn apart from its fill (SVG 2 §13.1).
        let fixed = report("fixed");
        assert!(!fixed.contains("strokeScaling"), "{fixed}");
    }

    #[test]
    fn inline_svg_rejects_external_references() {
        let path = json!({"kind":"element","tag":"path","props":{"fill":{"kind":"literal","value":"url(https://example.org/a.svg#shade)"}}});
        assert!(serialized_inline_svg(&path, None, &env()).is_err());
        for key in ["href", "xlink:href", "xlinkHref"] {
            let n = json!({"kind":"element","tag":"use","props":{(key):{"kind":"literal","value":"file:///tmp/icon.svg#path"}}});
            assert!(serialized_inline_svg(&n, None, &env()).is_err());
        }
    }

    #[test]
    fn inline_svg_with_an_unproven_attribute_is_not_serialized() {
        let svg = json!({
            "kind":"element",
            "tag":"svg",
            "children":[{
                "kind":"element",
                "tag":"circle",
                "props":{"r":{"kind":"opaque","text":"radius"}}
            }]
        });
        // The circle alone is left out and reported; the rest of the drawing stays.
        let serialized = serialized_inline_svg(&svg, None, &env()).expect("drawing");
        assert!(!serialized.contains("circle"), "{serialized}");
        let mut report = RenderReport::default();
        inline_svg::report(&svg, &env(), &mut report);
        assert!(
            report.unrenderable[0]
                .reason
                .contains("attribute r is unproven"),
            "{report:?}"
        );
        // At the root nothing is left to draw.
        let root = json!({"kind":"element","tag":"svg",
            "props":{"width":{"kind":"opaque","text":"size"}}});
        assert!(serialized_inline_svg(&root, None, &env()).is_err());
    }

    #[test]
    fn form_controls_use_ua_border_box_sizing() {
        let node = json!({"kind":"element","tag":"input"});
        let mut computed = compute_style(&node, &BTreeMap::new(), &BTreeMap::new(), &env());
        apply_ua_defaults(&node, &mut computed);
        assert_eq!(
            computed.values.get("boxSizing"),
            Some(&RValue::Keyword("border-box".to_owned()))
        );
    }

    #[test]
    fn whitespace_collapsing_inline_sequences_are_explicitly_unsupported() {
        let children = vec![json!({"kind":"text","parts":[{"kind":"literal","value":" leading"}]})];
        let error = inline_group(&children, &BTreeMap::new(), &BTreeMap::new(), &env())
            .expect_err("leading collapsible whitespace must not be faked");
        assert!(error.contains("whitespace collapsing"));
    }

    #[test]
    fn fill_layers_decode_without_rejecting_newer_models() {
        let value = json!({
            "kind":"fillLayers",
            "layers":[
                {"paint":{"kind":"solid","color":"#ff0000"}},
                {"paint":{"kind":"linearGradient","angle":90,"stops":[
                    {"color":"#0000ff80"},
                    {"color":"#0000ff00"}
                ]},"repeat":{"x":"noRepeat","y":"noRepeat"}}
            ]
        });
        let resolved = resolve_style_value(
            &value,
            "fillLayers",
            &BTreeMap::new(),
            &BTreeMap::new(),
            &env(),
            16.0,
            390.0,
            0,
        )
        .expect("fillLayers decode");
        assert!(matches!(resolved, RValue::FillLayers(_)));
        assert!(fill_layers::validate(&value, &env()).is_none());
    }

    fn decl(property: &str, value: Value) -> Value {
        json!({"property": property, "value": value})
    }

    fn keyword_value(value: &str) -> Value {
        json!({"kind": "keyword", "value": value})
    }

    fn proven_model(style: Value) -> Value {
        json!({
            "documentStyle": {
                "rootFontSize": {"value": 16, "unit": "px"},
                "colorScheme": "light"
            },
            "components": [{
                "id": "screen",
                "root": {
                    "kind": "element",
                    "id": "root",
                    "tag": "div",
                    "style": style,
                    "children": [{
                        "kind": "text",
                        "id": "root/text",
                        "parts": [{"kind": "literal", "value": "aa bb"}]
                    }]
                }
            }]
        })
    }

    fn initial_style() -> Value {
        json!([
            decl("lineHeight", keyword_value("normal")),
            decl("letterSpacing", keyword_value("normal")),
            decl("textTransform", keyword_value("none")),
            decl("backgroundClip", keyword_value("border-box")),
            decl("captionSide", keyword_value("top")),
            decl("listStyleImage", keyword_value("none"))
        ])
    }

    fn unrenderable_properties(report: &RenderReport) -> Vec<String> {
        report
            .unrenderable
            .iter()
            .map(|item| item.property.clone())
            .collect()
    }

    #[test]
    fn css_initial_values_produce_no_unrenderable_issues() {
        let report = analyze_model(&proven_model(initial_style()), &env());
        assert!(
            report.unrenderable.is_empty(),
            "initial values must not warn on the shared inspector: {report:?}"
        );

        let mut zero_spacing = initial_style();
        zero_spacing.as_array_mut().expect("style")[1]["value"] =
            json!({"kind": "length", "value": 0, "unit": "px"});
        let report = analyze_model(&proven_model(zero_spacing), &env());
        assert!(
            report.unrenderable.is_empty(),
            "0px letter-spacing must not warn: {report:?}"
        );

        // GPUI's own text-style default is phi, not CSS normal, so the legacy
        // div path still reports line-height. The other initials match both paths.
        let legacy = analyze_for_layout(&proven_model(initial_style()), &env(), false);
        assert_eq!(
            unrenderable_properties(&legacy),
            vec!["lineHeight".to_owned()],
            "legacy report: {legacy:?}"
        );
    }

    #[test]
    fn group_effects_report_what_the_shared_painter_draws() {
        let reasons = |style: Value, children: bool| {
            let mut model = proven_model(style);
            if !children {
                model["components"][0]["root"]["children"] = json!([]);
            }
            analyze_model(&model, &env())
                .unrenderable
                .into_iter()
                .map(|item| (item.property, item.reason))
                .collect::<Vec<_>>()
        };
        let blur = json!({"kind":"filters","operations":[{"kind":"blur","radius":{"value":2,"unit":"px"}}]});
        let grey = json!({"kind":"filters","operations":[{"kind":"grayscale","amount":1}]});
        let mask =
            json!({"kind":"fillLayers","layers":[{"paint":{"kind":"solid","color":"#000000ff"}}]});
        // A box whose only paint is its background is drawn whole on the CPU.
        assert!(
            reasons(
                json!([
                    decl("filter", blur.clone()),
                    decl("maskLayers", mask.clone())
                ]),
                false
            )
            .is_empty()
        );
        // Exact colour filters need no group.
        assert!(reasons(json!([decl("filter", grey)]), true).is_empty());
        // Content the CPU group raster draws is filtered and masked as one group.
        let with_text = reasons(
            json!([
                decl("filter", blur.clone()),
                decl("maskLayers", mask.clone())
            ]),
            true,
        );
        assert!(with_text.is_empty(), "{with_text:?}");
        let mut with_control =
            proven_model(json!([decl("filter", blur), decl("maskLayers", mask)]));
        with_control["components"][0]["root"]["children"] =
            json!([{"kind":"element","tag":"input","children":[]}]);
        let with_control = analyze_model(&with_control, &env())
            .unrenderable
            .into_iter()
            .map(|item| (item.property, item.reason))
            .collect::<Vec<_>>();
        assert_eq!(with_control.len(), 2, "{with_control:?}");
        assert!(
            with_control
                .iter()
                .all(|(_, reason)| reason.contains("offscreen group"))
        );
        assert!(
            reasons(
                json!([
                    decl("backgroundClip", keyword_value("text")),
                    decl(
                        "textStrokeWidth",
                        json!({"kind":"length","value":1,"unit":"px"})
                    ),
                    decl("isolation", keyword_value("isolate"))
                ]),
                true
            )
            .is_empty()
        );
        // Blend modes are drawn by the isolated ancestor's CPU group; the painter reports
        // an ancestor it cannot draw.
        let blended = reasons(json!([decl("blendMode", keyword_value("multiply"))]), true);
        assert!(blended.is_empty(), "{blended:?}");
    }

    #[test]
    fn non_default_unsupported_values_stay_unrenderable() {
        let cases = [
            (
                "lineHeight",
                keyword_value("large"),
                "expected a length or number",
            ),
            (
                "backgroundClip",
                keyword_value("padding-box"),
                "no native GPUI API",
            ),
            (
                "backgroundClip",
                keyword_value("content-box"),
                "no native GPUI API",
            ),
            (
                "textTransform",
                keyword_value("full-width"),
                "text-transform",
            ),
        ];
        for (property, value, reason) in cases {
            let report = analyze_model(&proven_model(json!([decl(property, value)])), &env());
            assert!(
                report.unrenderable.iter().any(|item| {
                    item.property == property && item.unrenderable && item.reason.contains(reason)
                }),
                "{property} must stay unrenderable: {report:?}"
            );
        }
        // The legacy Div path draws no list-marker image. The shared layout draws it through
        // the item's model marker, which reports its own content (`listMarkerContent`).
        let image = proven_model(json!([decl(
            "listStyleImage",
            json!({"kind": "image", "paint": {"kind": "image",
                "reference": {"kind": "project", "path": "x.png"}}})
        )]));
        let legacy = analyze_for_layout(&image, &env(), false);
        assert!(
            legacy
                .unrenderable
                .iter()
                .any(|item| item.property == "listStyleImage" && item.unrenderable),
            "{legacy:?}"
        );
        let shared = analyze_model(&image, &env());
        assert!(
            shared
                .unrenderable
                .iter()
                .all(|item| item.property != "listStyleImage"),
            "{shared:?}"
        );
        // The shared painter tracks shaped glyphs; only the legacy Div path lacks the field.
        let spaced = proven_model(json!([decl(
            "letterSpacing",
            json!({"kind": "length", "value": 2, "unit": "px"})
        )]));
        let shared = analyze_model(&spaced, &env());
        assert!(
            !shared
                .unrenderable
                .iter()
                .any(|item| item.property == "letterSpacing"),
            "{shared:?}"
        );
        let legacy = analyze_for_layout(&spaced, &env(), false);
        assert!(
            legacy
                .unrenderable
                .iter()
                .any(|item| item.property == "letterSpacing"
                    && item.reason.contains("letter-spacing")),
            "{legacy:?}"
        );

        let mut style = initial_style();
        style.as_array_mut().expect("style").push(decl(
            "letterSpacing",
            json!({"kind": "length", "value": 2, "unit": "px"}),
        ));
        let report = analyze_for_layout(&proven_model(style), &env(), false);
        assert!(
            unrenderable_properties(&report).contains(&"letterSpacing".to_owned()),
            "a real spacing must survive beside initials: {report:?}"
        );
    }

    #[test]
    fn text_styles_the_layout_applies_are_not_false_unrenderable() {
        let px = |value: i32| json!({"kind": "length", "value": value, "unit": "px"});
        let model = proven_model(json!([
            decl("bidiMode", keyword_value("isolate")),
            decl("firstBaselineOffset", px(30)),
            decl("lastBaselineOffset", px(20)),
            decl("tabSize", px(20)),
            decl("textIndent", px(20)),
            decl("truncationPosition", keyword_value("middle")),
            decl("whiteSpace", keyword_value("pre")),
            decl("writingDirection", keyword_value("rtl")),
        ]));
        let shared = analyze_model(&model, &env());
        assert!(unrenderable_properties(&shared).is_empty(), "{shared:?}");

        let model = proven_model(json!([decl("bidiMode", keyword_value("isolate-override"))]));
        let shared = analyze_model(&model, &env());
        assert_eq!(unrenderable_properties(&shared), ["bidiMode"]);
        assert!(shared.unrenderable[0].reason.contains("natural order"));
    }

    #[test]
    fn a_line_thickness_from_the_font_is_resolved_by_the_painter() {
        let thickness = |keyword: &str| {
            json!({
                "kind": "unresolved", "text": keyword, "reason": "requires font metrics",
                "refinement": {"kind": "keyword", "value": keyword}
            })
        };
        for keyword in ["auto", "from-font"] {
            let model = proven_model(json!([
                decl("textDecorationLine", keyword_value("underline")),
                decl("textDecorationThickness", thickness(keyword)),
            ]));
            let shared = analyze_model(&model, &env());
            assert!(
                shared.unresolved.is_empty() && shared.unrenderable.is_empty(),
                "{shared:?}"
            );
        }
        // Another unresolved thickness stays one.
        let model = proven_model(json!([
            decl("textDecorationLine", keyword_value("underline")),
            decl(
                "textDecorationThickness",
                json!({
                    "kind": "unresolved", "text": "var(--x)", "reason": "unknown variable"
                })
            ),
        ]));
        assert_eq!(analyze_model(&model, &env()).unresolved.len(), 1);
    }

    #[test]
    fn a_password_that_should_show_in_clear_is_reported() {
        let mask = json!([decl("textMask", keyword_value("none"))]);
        let mut model = proven_model(mask);
        let shared = analyze_model(&model, &env());
        assert!(unrenderable_properties(&shared).is_empty(), "{shared:?}");
        let root = &mut model["components"][0]["root"];
        root["tag"] = json!("input");
        root["props"] = json!({"type": {"kind": "literal", "value": "password"}});
        root["children"] = json!([]);
        let shared = analyze_model(&model, &env());
        assert!(
            shared
                .unrenderable
                .iter()
                .any(|item| item.property == "textMask"
                    && item.reason.ends_with(text_limits::PASSWORD)),
            "{shared:?}"
        );
    }

    #[test]
    fn shared_text_transform_keywords_are_not_false_unrenderable() {
        for value in ["uppercase", "lowercase", "capitalize", "none"] {
            let model = proven_model(json!([decl("textTransform", keyword_value(value))]));
            let shared = analyze_model(&model, &env());
            assert!(
                shared
                    .unrenderable
                    .iter()
                    .all(|item| item.property != "textTransform"),
                "{value} is already in laid-out text: {shared:?}"
            );
            if value == "none" {
                continue;
            }
            let legacy = analyze_for_layout(&model, &env(), false);
            assert!(
                legacy
                    .unrenderable
                    .iter()
                    .any(|item| item.property == "textTransform"),
                "legacy divs do not transform text ({value}): {legacy:?}"
            );
        }
    }

    #[test]
    fn css_text_transform_matches_layout_mapping() {
        assert_eq!(apply_css_text_transform("aa bb", "uppercase"), "AA BB");
        assert_eq!(apply_css_text_transform("AA Bb", "lowercase"), "aa bb");
        assert_eq!(apply_css_text_transform("aa bb", "capitalize"), "Aa Bb");
        assert_eq!(apply_css_text_transform("aa bb", "none"), "aa bb");
        assert_eq!(apply_css_text_transform("ß", "uppercase"), "SS");
        assert_eq!(apply_css_text_transform("aa bb", "full-width"), "aa bb");
    }

    #[test]
    fn initial_inline_text_properties_still_flatten() {
        let mut style = initial_style();
        style
            .as_array_mut()
            .expect("style")
            .retain(|entry| entry["property"] != "lineHeight");
        let flat = json!({
            "kind": "element",
            "id": "label",
            "tag": "span",
            "style": style,
            "children": [{"kind": "text", "parts": [{"kind": "literal", "value": "Orders"}]}]
        });
        let inline = inline_group(&[flat], &BTreeMap::new(), &BTreeMap::new(), &env())
            .expect("initial values stay flat");
        assert_eq!(inline.text, "Orders");

        let spaced = json!({
            "kind": "element",
            "id": "label",
            "tag": "span",
            "style": [decl("letterSpacing", json!({"kind": "length", "value": 2, "unit": "px"}))],
            "children": [{"kind": "text", "parts": [{"kind": "literal", "value": "Orders"}]}]
        });
        let error = inline_group(&[spaced], &BTreeMap::new(), &BTreeMap::new(), &env())
            .expect_err("nonzero letter-spacing must not flatten");
        assert!(error.contains("letterSpacing"), "{error}");
    }

    fn workspace_orders_model() -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/showcase/workspace/source-model.json");
        let mut model: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("workspace source model"))
                .expect("workspace source model json");
        let orders = model["components"]
            .as_array()
            .and_then(|components| {
                components
                    .iter()
                    .find(|component| component["id"] == "App.tsx#Orders")
                    .cloned()
            })
            .expect("Orders component");
        model["components"] = json!([orders]);
        model
    }

    fn stamp_missing_initials(node: &mut Value) {
        let initials = [
            ("lineHeight", keyword_value("normal")),
            ("letterSpacing", keyword_value("normal")),
            ("textTransform", keyword_value("none")),
            ("backgroundClip", keyword_value("border-box")),
            ("captionSide", keyword_value("top")),
            ("listStyleImage", keyword_value("none")),
        ];
        if node.get("kind").and_then(Value::as_str) == Some("element") {
            let style = node
                .as_object_mut()
                .expect("element")
                .entry("style")
                .or_insert_with(|| json!([]));
            let entries = style.as_array_mut().expect("style array");
            for (property, value) in initials {
                let present = entries
                    .iter()
                    .any(|entry| entry.get("property").and_then(Value::as_str) == Some(property));
                if !present {
                    entries.push(decl(property, value));
                }
            }
        }
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                stamp_missing_initials(child);
            }
        }
    }

    #[test]
    fn orders_root_drops_initial_style_false_warnings() {
        let mut model = workspace_orders_model();
        assert_eq!(model["components"][0]["root"]["id"], "App.tsx#Orders@0");
        assert_eq!(model["components"][0]["root"]["tag"], "main");
        let before = analyze_model(&model, &env());
        let root = model["components"][0].get_mut("root").expect("Orders root");
        stamp_missing_initials(root);
        let style = model["components"][0]["root"]["style"]
            .as_array()
            .expect("Orders root style");
        for property in [
            "lineHeight",
            "letterSpacing",
            "textTransform",
            "backgroundClip",
            "captionSide",
            "listStyleImage",
        ] {
            assert!(
                style.iter().any(|entry| entry["property"] == property),
                "Orders root is missing stamped {property}"
            );
        }
        let after = analyze_model(&model, &env());
        for property in [
            "lineHeight",
            "letterSpacing",
            "textTransform",
            "backgroundClip",
            "captionSide",
            "listStyleImage",
        ] {
            let before_count = before
                .unrenderable
                .iter()
                .filter(|item| item.property == property)
                .count();
            let after_count = after
                .unrenderable
                .iter()
                .filter(|item| item.property == property)
                .count();
            assert_eq!(
                before_count, 0,
                "{property} already warned on the Orders tree: {before:?}"
            );
            assert_eq!(
                after_count, 0,
                "{property} stayed a false positive after stamping CSS initials: {after:?}"
            );
        }
    }

    fn justify_model(container_value: Value, child_value: Option<Value>) -> Value {
        let mut child_style = vec![
            decl(
                "width",
                json!({"kind": "length", "value": 40, "unit": "px"}),
            ),
            decl(
                "height",
                json!({"kind": "length", "value": 20, "unit": "px"}),
            ),
        ];
        if let Some(value) = child_value {
            child_style.push(decl("justifySelf", value));
        }
        json!({
            "schemaVersion": 1,
            "documentStyle": {
                "rootFontSize": {"value": 16, "unit": "px"}
            },
            "components": [{
                "id": "comp:justify",
                "name": "Justify",
                "root": {
                    "kind": "element",
                    "id": "node:root",
                    "tag": "div",
                    "style": [
                        decl("display", keyword_value("grid")),
                        decl("width", json!({"kind": "length", "value": 240, "unit": "px"})),
                        decl("height", json!({"kind": "length", "value": 100, "unit": "px"})),
                        decl("justifyItems", container_value)
                    ],
                    "children": [{
                        "kind": "element",
                        "id": "node:child",
                        "tag": "div",
                        "style": child_style,
                        "children": []
                    }]
                }
            }]
        })
    }

    #[test]
    fn shared_mode_accepts_proven_justify_items_and_self_while_legacy_reports_fallback() {
        for container_keyword in ["start", "center", "end", "stretch"] {
            for child_keyword in ["auto", "start", "center", "end", "stretch"] {
                let model = justify_model(
                    keyword_value(container_keyword),
                    Some(keyword_value(child_keyword)),
                );
                let shared_report = analyze_model(&model, &env());
                assert!(
                    shared_report.unrenderable.is_empty(),
                    "shared mode unexpectedly rejected justifyItems:{container_keyword} justifySelf:{child_keyword}: {shared_report:?}"
                );
                assert!(
                    shared_report.unresolved.is_empty(),
                    "shared mode unexpectedly reported unresolved for justifyItems:{container_keyword} justifySelf:{child_keyword}: {shared_report:?}"
                );

                let legacy_report = analyze_for_layout(&model, &env(), false);
                let justify_items = legacy_report
                    .unrenderable
                    .iter()
                    .find(|item| item.property == "justifyItems")
                    .expect("legacy mode must report justifyItems fallback marker");
                assert!(
                    justify_items.reason.contains("justify_items"),
                    "{justify_items:?}"
                );
                let justify_self = legacy_report
                    .unrenderable
                    .iter()
                    .find(|item| item.property == "justifySelf")
                    .expect("legacy mode must report justifySelf fallback marker");
                assert!(
                    justify_self.reason.contains("justify_self"),
                    "{justify_self:?}"
                );
            }
        }
    }

    #[test]
    fn justify_items_and_self_baseline_unknown_and_unresolved_stay_explicitly_reported() {
        let baseline_model =
            justify_model(keyword_value("baseline"), Some(keyword_value("baseline")));
        for shared in [true, false] {
            let report = analyze_for_layout(&baseline_model, &env(), shared);
            for property in ["justifyItems", "justifySelf"] {
                let issue = report
                    .unrenderable
                    .iter()
                    .find(|item| item.property == property)
                    .unwrap_or_else(|| {
                        panic!("shared={shared} must report {property}:baseline as unrenderable")
                    });
                assert!(
                    issue.reason.contains("baseline"),
                    "shared={shared} {property}: {issue:?}"
                );
            }
        }

        let unknown_model = justify_model(keyword_value("left"), Some(keyword_value("self-end")));
        let unknown_report = analyze_model(&unknown_model, &env());
        for property in ["justifyItems", "justifySelf"] {
            assert!(
                unknown_report
                    .unrenderable
                    .iter()
                    .any(|item| item.property == property),
                "shared mode must report unknown {property} keyword: {unknown_report:?}"
            );
        }

        let unresolved_model = justify_model(
            json!({"kind": "unresolved", "raw": "safe center"}),
            Some(json!({"kind": "unresolved", "raw": "legacy right"})),
        );
        let unresolved_report = analyze_model(&unresolved_model, &env());
        for property in ["justifyItems", "justifySelf"] {
            assert!(
                unresolved_report
                    .unresolved
                    .iter()
                    .any(|item| item.property == property),
                "shared mode must preserve unresolved {property}: {unresolved_report:?}"
            );
        }
    }
}
